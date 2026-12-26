//! The guided setup's optional reading-sync step: a self-hosted BookOrbit server becomes the
//! reader's OPDS catalog and its KOReader sync (KOSync) server, through the web API in
//! [`crate::web`]. CrossInk and CrossPoint 2.1 share these endpoints.
//!
//! The logins go from the form to the reader and nowhere else: no type here is serialized, and
//! [`Login`]'s `Debug` hides the password. The reader never sends a password back, so the
//! read-back checks that an OPDS password is saved but cannot check the sync password.

use std::fmt;

use serde_json::{Map, Value};

use crate::web::{OpdsServer, Reader, Setting};
use crate::{Error, Result};

/// The OPDS entry's name on the reader.
pub const CATALOG_NAME: &str = "BookOrbit";

/// BookOrbit's API paths below the server address.
const OPDS_PATH: &str = "/api/v1/opds";
const KOSYNC_PATH: &str = "/api/v1/koreader";

/// The document matching that BookOrbit uses: KOReader's partial MD5 of the file.
const BINARY: &str = "Binary";

/// The sync protocol BookOrbit speaks. The "CrossPoint" server type uses CrossPoint's own API.
const KOSYNC: &str = "KOSync";

/// BookOrbit's two endpoints for one server address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Server {
    pub opds_url: String,
    pub kosync_url: String,
}

/// Reads the server address the user typed or pasted: a host name such as `books.example.com`,
/// a full address with a path prefix, or BookOrbit's OPDS or KOReader sync URL. Without a scheme
/// it takes `https://`. A plain `http://` address works too, for a server on the local network.
pub fn server(input: &str) -> Result<Server> {
    // The error never quotes the input: a pasted address can hold a password.
    let refuse = |why: &str| Error::Refused(format!("The BookOrbit address {why}"));
    let input = input.trim();
    let (scheme, rest) = match input.split_once("://") {
        Some((scheme, rest)) => (scheme.to_ascii_lowercase(), rest),
        None => ("https".to_string(), input),
    };
    if scheme != "https" && scheme != "http" {
        return Err(refuse("is not a web address. Use https://."));
    }
    if rest.contains(|c: char| c.is_whitespace() || "?#@\\".contains(c)) {
        return Err(refuse(
            "has a query, a login or a space in it. Type only the server address.",
        ));
    }
    let mut base = rest.trim_end_matches('/');
    for suffix in [OPDS_PATH, KOSYNC_PATH] {
        base = base.strip_suffix(suffix).unwrap_or(base);
    }
    let base = base.trim_end_matches('/');
    let (host, path) = base.split_at(base.find('/').unwrap_or(base.len()));
    if host.is_empty()
        || host.contains(':')
            && host
                .rsplit_once(':')
                .is_none_or(|(_, port)| port.parse::<u16>().is_err())
    {
        return Err(refuse("has no valid host name."));
    }
    let base = format!("{scheme}://{}{path}", host.to_ascii_lowercase());
    Ok(Server {
        opds_url: format!("{base}{OPDS_PATH}"),
        kosync_url: format!("{base}{KOSYNC_PATH}"),
    })
}

/// A user name and password. BookOrbit keeps OPDS users apart from the KOReader sync login.
#[derive(Clone)]
pub struct Login {
    pub username: String,
    pub password: String,
}

impl fmt::Debug for Login {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Login")
            .field("username", &self.username)
            .field("password", &"…")
            .finish()
    }
}

impl Login {
    /// Refuses an empty field: BookOrbit needs both parts of both logins.
    pub fn new(what: &str, username: &str, password: &str) -> Result<Self> {
        let username = username.trim();
        if username.is_empty() || password.is_empty() {
            return Err(Error::Refused(format!(
                "Type the {what} user name and password."
            )));
        }
        Ok(Login {
            username: username.to_string(),
            password: password.to_string(),
        })
    }

    /// A user name with no password: an update then keeps the password the reader has saved.
    /// [`plan`] accepts it only for an OPDS entry that already has one.
    pub fn keep_saved(what: &str, username: &str) -> Result<Self> {
        let username = username.trim();
        if username.is_empty() {
            return Err(Error::Refused(format!("Type the {what} user name.")));
        }
        Ok(Login {
            username: username.to_string(),
            password: String::new(),
        })
    }
}

/// What the step writes, compared with the reader now. The confirmation sheet shows it.
#[derive(Debug, Clone)]
pub struct Plan {
    pub server: Server,
    pub opds: Login,
    pub sync: Login,
    /// The saved OPDS entry to update, or `None` to add one.
    pub opds_entry: Option<OpdsServer>,
    /// The sync server that BookOrbit replaces, when the reader syncs with another one.
    pub replaces_sync: Option<String>,
    /// `koMatchMethod`'s index for Binary in this reader's option list.
    binary: usize,
    /// `koServerType`'s index for KOSync, on firmware that has the setting.
    server_type: Option<usize>,
}

/// Plans the writes from what the reader reports. It updates the entry that has BookOrbit's
/// OPDS URL, or else one named [`CATALOG_NAME`], so a second run does not add a duplicate.
pub fn plan(
    server: Server,
    opds: Login,
    sync: Login,
    catalogs: &[OpdsServer],
    settings: &[Setting],
) -> Result<Plan> {
    let find = |key: &str| settings.iter().find(|s| s.key == key);
    let (Some(url), Some(matching)) = (find("koServerUrl"), find("koMatchMethod")) else {
        return Err(Error::Refused(
            "This reader's web API has no KOReader sync settings. Update to CrossInk or CrossPoint 2.1 or later."
                .into(),
        ));
    };
    let binary = matching
        .options
        .iter()
        .position(|o| o.eq_ignore_ascii_case(BINARY))
        .ok_or_else(|| {
            Error::Refused(format!(
                "This reader offers no {BINARY} document matching ({}), which BookOrbit needs.",
                matching.options.join(", ")
            ))
        })?;
    let opds_entry = catalogs
        .iter()
        .find(|c| same_url(&c.url, &server.opds_url))
        .or_else(|| catalogs.iter().find(|c| c.name == CATALOG_NAME))
        .cloned();
    if opds.password.is_empty() && !opds_entry.as_ref().is_some_and(|c| c.has_password) {
        return Err(Error::Refused(
            "Type the OPDS password: the reader has no saved one for this catalog.".into(),
        ));
    }
    let server_type = match find("koServerType") {
        None => None,
        Some(kind) => Some(
            kind.options
                .iter()
                .position(|o| o.eq_ignore_ascii_case(KOSYNC))
                .ok_or_else(|| {
                    Error::Refused(format!(
                        "This reader offers no {KOSYNC} server type ({}), which BookOrbit needs.",
                        kind.options.join(", ")
                    ))
                })?,
        ),
    };
    let current = url.value.as_str().unwrap_or_default().trim();
    let user = find("koUsername")
        .and_then(|s| s.value.as_str())
        .unwrap_or_default();
    // An empty URL with a user name is CrossPoint's own hosted sync server.
    let replaces_sync = if current.is_empty() {
        (!user.is_empty()).then(|| "the firmware's default sync server".to_string())
    } else {
        (!same_url(current, &server.kosync_url)).then(|| current.to_string())
    };
    Ok(Plan {
        server,
        opds,
        sync,
        opds_entry,
        replaces_sync,
        binary,
        server_type,
    })
}

fn same_url(a: &str, b: &str) -> bool {
    a.trim().trim_end_matches('/') == b.trim_end_matches('/')
}

impl Plan {
    /// The catalog's name on the reader: an existing entry keeps its own.
    pub fn catalog_name(&self) -> &str {
        self.opds_entry.as_ref().map_or(CATALOG_NAME, |c| &c.name)
    }

    /// The `POST /api/settings` body.
    fn sync_settings(&self) -> Map<String, Value> {
        let mut changes = Map::new();
        changes.insert("koServerUrl".into(), self.server.kosync_url.clone().into());
        changes.insert("koUsername".into(), self.sync.username.clone().into());
        changes.insert("koPassword".into(), self.sync.password.clone().into());
        changes.insert("koMatchMethod".into(), self.binary.into());
        if let Some(kind) = self.server_type {
            changes.insert("koServerType".into(), kind.into());
        }
        changes
    }
}

/// Writes the confirmed plan, then reads the catalogs and settings back and returns what the
/// reader still shows differently. An empty list means every readable value matched.
pub fn apply(reader: &Reader, plan: &Plan) -> Result<Vec<String>> {
    let password = &plan.opds.password;
    reader.save_opds(
        plan.catalog_name(),
        &plan.server.opds_url,
        &plan.opds.username,
        (!password.is_empty()).then_some(password.as_str()),
        plan.opds_entry.as_ref().map(|c| c.index),
    )?;
    reader.apply(&plan.sync_settings())?;
    Ok(differences(
        plan,
        &reader.opds_servers()?,
        &reader.settings()?,
    ))
}

/// What the read-back shows that the plan did not write.
pub fn differences(plan: &Plan, catalogs: &[OpdsServer], settings: &[Setting]) -> Vec<String> {
    let mut differ = Vec::new();
    match catalogs
        .iter()
        .find(|c| same_url(&c.url, &plan.server.opds_url))
    {
        None => differ.push(format!("no OPDS catalog at {}", plan.server.opds_url)),
        Some(c) => {
            if c.username != plan.opds.username {
                differ.push(format!("OPDS user is \"{}\"", c.username));
            }
            if !c.has_password {
                differ.push("OPDS password is not saved".into());
            }
        }
    }
    let value = |key: &str| settings.iter().find(|s| s.key == key).map(|s| &s.value);
    let expected = plan.sync_settings();
    for key in ["koServerType", "koServerUrl", "koUsername", "koMatchMethod"] {
        if !expected.contains_key(key) {
            continue;
        }
        let now = value(key);
        if now != expected.get(key) {
            let shown = now.map_or_else(|| "missing".to_string(), Value::to_string);
            differ.push(format!("{key} is {shown}"));
        }
    }
    differ
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn settings(url: &str, user: &str, options: Value) -> Vec<Setting> {
        serde_json::from_value(json!([
            {"key":"koUsername","name":"Username","type":"string","value":user},
            {"key":"koPassword","name":"Password","type":"string","value":""},
            {"key":"koServerUrl","name":"Sync Server URL","type":"string","value":url},
            {"key":"koMatchMethod","name":"Document Matching","type":"enum","value":0,"options":options},
        ]))
        .unwrap()
    }

    fn catalog(index: u32, name: &str, url: &str) -> OpdsServer {
        OpdsServer {
            index,
            name: name.into(),
            url: url.into(),
            username: "old".into(),
            has_password: true,
        }
    }

    fn login(name: &str) -> Login {
        Login::new("test", name, "secret").unwrap()
    }

    fn books() -> Server {
        server("books.example.com").unwrap()
    }

    #[test]
    fn reads_the_address_in_each_form_people_paste() {
        let expect = |input: &str, base: &str| {
            assert_eq!(
                server(input).unwrap(),
                Server {
                    opds_url: format!("{base}/api/v1/opds"),
                    kosync_url: format!("{base}/api/v1/koreader"),
                },
                "for {input}"
            );
        };
        expect("books.example.com", "https://books.example.com");
        expect(" https://books.example.com/ ", "https://books.example.com");
        expect(
            "HTTPS://books.example.com/api/v1/opds",
            "https://books.example.com",
        );
        expect(
            "https://books.example.com/api/v1/koreader/",
            "https://books.example.com",
        );
        // A server behind a path prefix, and one on the local network over plain HTTP.
        expect(
            "https://example.com/bookorbit",
            "https://example.com/bookorbit",
        );
        expect("http://192.168.1.20:8765", "http://192.168.1.20:8765");
        // The host is lowercased so it matches the entry already saved; the path keeps its case.
        expect(
            "Books.Example.com/Library//api/v1/opds",
            "https://books.example.com/Library",
        );
        for bad in [
            "",
            "ftp://books.example.com",
            "https://user:pw@books.example.com",
            "https://books.example.com/opds?x=1",
            "https:///api/v1/opds",
            "https:/books.example.com",
            "books.example.com\tx",
            "books.example.com\\x",
            "books.example.com:port",
        ] {
            assert!(
                matches!(server(bad), Err(Error::Refused(_))),
                "accepted {bad:?}"
            );
        }
    }

    #[test]
    fn never_shows_a_pasted_password() {
        let Err(e) = server("https://me:hunter2@books.example.com") else {
            panic!("accepted a login in the address");
        };
        assert!(!e.to_string().contains("hunter2"), "{e}");
    }

    #[test]
    fn refuses_an_empty_login_part_and_hides_the_password_in_debug() {
        assert!(Login::new("OPDS", "  ", "pw").is_err());
        assert!(Login::new("OPDS", "me", "").is_err());
        let shown = format!("{:?}", login("me"));
        assert!(shown.contains("me") && !shown.contains("secret"), "{shown}");
    }

    #[test]
    fn sets_kosync_by_label_and_keeps_a_saved_opds_password() {
        // CrossInk 2.1.0 RC-2 as the X4 Classic reported it on 2026-12-26.
        let mut now = settings("", "", json!(["Filename", "Binary"]));
        now.push(
            serde_json::from_value(json!({"key":"koServerType","name":"Server Type","type":"enum","value":0,"options":["CrossPoint","KOSync","Other"]}))
                .unwrap(),
        );
        let saved = [catalog(0, "books", "https://books.example.com/api/v1/opds")];
        let keep = Login::keep_saved("OPDS", "X4c").unwrap();
        let plan = plan(books(), keep.clone(), login("s"), &saved, &now).unwrap();
        assert_eq!(plan.sync_settings()["koServerType"], json!(1));
        assert_eq!(plan.catalog_name(), "books");
        // Without a saved password there is nothing to keep.
        let unsaved = [OpdsServer {
            has_password: false,
            ..saved[0].clone()
        }];
        assert!(super::plan(books(), keep.clone(), login("s"), &unsaved, &now).is_err());
        assert!(super::plan(books(), keep, login("s"), &[], &now).is_err());
        // After apply the reader kept every value except the server type, which is still
        // CrossPoint: the read-back must name that one key.
        let mut applied = now.clone();
        for (key, value) in [
            (
                "koServerUrl",
                json!("https://books.example.com/api/v1/koreader"),
            ),
            ("koUsername", json!("s")),
            ("koMatchMethod", json!(1)),
        ] {
            applied.iter_mut().find(|s| s.key == key).unwrap().value = value;
        }
        let written = [OpdsServer {
            username: "X4c".into(),
            ..saved[0].clone()
        }];
        assert_eq!(
            differences(&plan, &written, &applied),
            vec!["koServerType is 0".to_string()]
        );
        applied
            .iter_mut()
            .find(|s| s.key == "koServerType")
            .unwrap()
            .value = json!(1);
        assert!(differences(&plan, &written, &applied).is_empty());
    }

    #[test]
    fn plans_binary_by_its_label_and_updates_the_existing_catalog() {
        // Binary is the second option on CrossInk; look it up, do not assume index 1.
        let now = settings("", "", json!(["Binary", "Filename"]));
        let catalogs = [
            catalog(0, "Calibre", "http://calibre.local/opds"),
            catalog(1, "Library", "https://books.example.com/api/v1/opds/"),
        ];
        let plan = plan(books(), login("reader"), login("sync"), &catalogs, &now).unwrap();
        assert_eq!(plan.sync_settings()["koMatchMethod"], json!(0));
        assert_eq!(plan.opds_entry.as_ref().map(|c| c.index), Some(1));
        assert_eq!(plan.replaces_sync, None);
        // Without one at the same URL, the entry named BookOrbit is updated.
        let named = [catalog(3, CATALOG_NAME, "https://old.example.com/opds")];
        let crossink = settings("", "", json!(["Filename", "Binary"]));
        let again = super::plan(books(), login("r"), login("s"), &named, &crossink).unwrap();
        assert_eq!(again.opds_entry.as_ref().map(|c| c.index), Some(3));
        assert_eq!(again.sync_settings()["koMatchMethod"], json!(1));
    }

    #[test]
    fn names_the_sync_server_it_replaces() {
        let replaces = |url: &str, user: &str| {
            let now = settings(url, user, json!(["Filename", "Binary"]));
            plan(books(), login("r"), login("s"), &[], &now)
                .unwrap()
                .replaces_sync
        };
        assert_eq!(replaces("", ""), None);
        assert_eq!(
            replaces("", "me").as_deref(),
            Some("the firmware's default sync server")
        );
        assert_eq!(
            replaces("https://sync.example.org", "me").as_deref(),
            Some("https://sync.example.org")
        );
        assert_eq!(
            replaces("https://books.example.com/api/v1/koreader/", "me"),
            None
        );
    }

    #[test]
    fn refuses_a_reader_without_sync_settings_or_binary_matching() {
        let no_sync: Vec<Setting> = Vec::new();
        assert!(plan(books(), login("r"), login("s"), &[], &no_sync).is_err());
        let filename_only = settings("", "", json!(["Filename"]));
        assert!(plan(books(), login("r"), login("s"), &[], &filename_only).is_err());
    }

    #[test]
    fn the_read_back_reports_each_value_the_reader_did_not_keep() {
        let now = settings("", "", json!(["Filename", "Binary"]));
        let plan = plan(books(), login("reader"), login("sync"), &[], &now).unwrap();
        let saved = OpdsServer {
            index: 0,
            name: CATALOG_NAME.into(),
            url: plan.server.opds_url.clone(),
            username: "reader".into(),
            has_password: true,
        };
        let applied = settings(
            "https://books.example.com/api/v1/koreader",
            "sync",
            json!(["Filename", "Binary"]),
        )
        .into_iter()
        .map(|mut s| {
            if s.key == "koMatchMethod" {
                s.value = json!(1);
            }
            s
        })
        .collect::<Vec<_>>();
        assert!(differences(&plan, std::slice::from_ref(&saved), &applied).is_empty());

        // The reader kept the old user name, lost the password and the matching.
        let kept = OpdsServer {
            has_password: false,
            ..saved
        };
        let differ = differences(
            &plan,
            &[kept],
            &settings("", "old", json!(["Filename", "Binary"])),
        );
        let all = differ.join("; ");
        for part in [
            "OPDS password",
            "koServerUrl",
            "koUsername",
            "koMatchMethod",
        ] {
            assert!(all.contains(part), "{part} missing in: {all}");
        }
        assert_eq!(
            differences(&plan, &[], &applied),
            vec![format!("no OPDS catalog at {}", plan.server.opds_url)]
        );
    }
}
