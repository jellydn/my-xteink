//! CrossInk's web API, reached over Wi-Fi while the reader shows File Transfer: saved Wi-Fi
//! networks, OPDS catalogs, and a backup and restore of the reader's settings. The endpoints are documented in
//! CrossInk's `docs/webserver-endpoints.md`; the behavior below follows its 2.1.0 web server.
//!
//! Two limits come from the API, not from this module:
//! - The reader never sends Wi-Fi, OPDS or KOReader passwords. A backup holds network names only,
//!   leaves out the KOReader user name too, and a restore never writes a password.
//! - An enum setting travels as an index into the option list the reader sends now. The font
//!   family list grows with the SD-card fonts, so an index from a backup can name another font.
//!   A backup keeps each option's label, and a restore looks the label up again.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{Error, Result};

/// The name CrossInk announces over mDNS.
pub const DEFAULT_HOST: &str = "crosspoint.local";

/// Settings the reader sends blank on purpose. Restoring the blank would erase the real value.
const WRITE_ONLY: &[&str] = &["koPassword"];

/// Settings that are part of a login. A backup is a file people share, so it leaves them out.
const LOGIN: &[&str] = &["koUsername", "koPassword"];

/// The reader's web server, at a host name or IP address.
pub struct Reader {
    base: String,
    agent: ureq::Agent,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Status {
    pub version: String,
    /// `"STA"` when the reader joined a network, `"AP"` when it runs its own hotspot.
    pub mode: String,
    /// `"X3"` or `"X4"`, from CrossInk's hardware detection.
    pub device: String,
    /// Shown in the app, but never written to a backup file: a backup is a file people share.
    #[serde(default, skip_serializing)]
    pub ip: String,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct Setting {
    pub key: String,
    pub name: String,
    #[serde(default)]
    pub category: String,
    /// `toggle`, `enum`, `value` or `string`.
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub value: Value,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<i64>,
}

impl Setting {
    /// The label of the chosen option of an enum setting.
    fn label(&self) -> Option<&str> {
        let index = usize::try_from(self.value.as_u64()?).ok()?;
        self.options.get(index).map(String::as_str)
    }
}

#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Network {
    pub index: u32,
    pub ssid: String,
    #[serde(default)]
    pub has_password: bool,
    #[serde(default)]
    pub is_last_connected: bool,
}

/// A saved OPDS catalog, as `GET /api/opds` lists it. The reader never sends the password.
#[derive(Debug, Clone, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OpdsServer {
    pub index: u32,
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub has_password: bool,
}

impl Reader {
    /// `host` is a name such as `crosspoint.local` or the IP address the reader shows.
    pub fn new(host: &str) -> Result<Self> {
        let host = host
            .trim()
            .trim_start_matches("http://")
            .trim_end_matches('/');
        if host.is_empty() || host.contains(['/', '?', '#', '@', ' ']) {
            return Err(Error::Refused(format!(
                "\"{host}\" is not a host name or IP address. Use the address the reader shows in File Transfer."
            )));
        }
        // The reader is on the local network; a short limit reports a wrong address quickly.
        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(20)))
            .build()
            .new_agent();
        Ok(Reader {
            base: format!("http://{host}"),
            agent,
        })
    }

    pub fn status(&self) -> Result<Status> {
        serde_json::from_slice(&self.get("/api/status")?).map_err(|e| self.bad_reply(e))
    }

    pub fn settings(&self) -> Result<Vec<Setting>> {
        serde_json::from_slice(&self.get("/api/settings")?).map_err(|e| self.bad_reply(e))
    }

    pub fn networks(&self) -> Result<Vec<Network>> {
        serde_json::from_slice(&self.get("/api/wifi")?).map_err(|e| self.bad_reply(e))
    }

    /// Writes a partial settings update. The reader skips keys it does not know and values out
    /// of range, and answers how many it applied.
    pub fn apply(&self, changes: &Map<String, Value>) -> Result<String> {
        self.post("/api/settings", &Value::Object(changes.clone()))
    }

    /// Adds a network, or updates the one at `index`. A `None` password on an update keeps the
    /// saved one; an empty password is an open network.
    pub fn save_network(
        &self,
        ssid: &str,
        password: Option<&str>,
        index: Option<u32>,
    ) -> Result<()> {
        let mut body = Map::new();
        body.insert("ssid".into(), ssid.into());
        if let Some(password) = password {
            body.insert("password".into(), password.into());
        }
        if let Some(index) = index {
            body.insert("index".into(), index.into());
        }
        self.post("/api/wifi", &Value::Object(body)).map(drop)
    }

    pub fn delete_network(&self, index: u32) -> Result<()> {
        self.post("/api/wifi/delete", &serde_json::json!({ "index": index }))
            .map(drop)
    }

    pub fn opds_servers(&self) -> Result<Vec<OpdsServer>> {
        serde_json::from_slice(&self.get("/api/opds")?).map_err(|e| self.bad_reply(e))
    }

    /// Adds an OPDS server, or updates the one at `index`. A `None` password on an update keeps
    /// the saved one. The reader answers 400 when its list is full.
    pub fn save_opds(
        &self,
        name: &str,
        url: &str,
        username: &str,
        password: Option<&str>,
        index: Option<u32>,
    ) -> Result<()> {
        let mut body = serde_json::json!({
            "name": name,
            "url": url,
            "username": username,
        });
        if let Some(password) = password {
            body["password"] = password.into();
        }
        if let Some(index) = index {
            body["index"] = index.into();
        }
        self.post("/api/opds", &body).map(drop)
    }

    fn get(&self, path: &str) -> Result<Vec<u8>> {
        self.agent
            .get(&format!("{}{path}", self.base))
            .call()
            .and_then(|mut r| r.body_mut().with_config().limit(1 << 20).read_to_vec())
            .map_err(|e| self.unreachable(e))
    }

    fn post(&self, path: &str, body: &Value) -> Result<String> {
        self.agent
            .post(&format!("{}{path}", self.base))
            .header("Content-Type", "application/json")
            .send(body.to_string())
            .and_then(|mut r| r.body_mut().read_to_string())
            .map_err(|e| self.unreachable(e))
    }

    fn unreachable(&self, e: ureq::Error) -> Error {
        Error::Network(format!(
            "Cannot reach the reader at {}: {e}. Open File Transfer on the reader, and check that this computer is on the same network.",
            self.base
        ))
    }

    fn bad_reply(&self, e: serde_json::Error) -> Error {
        Error::Network(format!(
            "The reader at {} sent a reply this app does not understand: {e}.",
            self.base
        ))
    }
}

/// The reader's settings and saved network names at one time.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
pub struct SettingsBackup {
    /// Unix seconds.
    pub taken_at: u64,
    pub status: Status,
    pub settings: Vec<Setting>,
    /// Network names only: the reader never sends passwords.
    pub networks: Vec<String>,
}

impl SettingsBackup {
    pub fn take(reader: &Reader) -> Result<Self> {
        let taken_at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        Ok(SettingsBackup {
            taken_at,
            status: reader.status()?,
            settings: reader
                .settings()?
                .into_iter()
                .filter(|s| !LOGIN.contains(&s.key.as_str()))
                .collect(),
            networks: reader.networks()?.into_iter().map(|n| n.ssid).collect(),
        })
    }

    /// Saves to `<library>/settings/crossink-settings-<taken_at>.json` and returns the path.
    pub fn save(&self, library: &Path) -> Result<PathBuf> {
        let dir = library.join("settings");
        std::fs::create_dir_all(&dir)?;
        let path = dir.join(format!("crossink-settings-{}.json", self.taken_at));
        let json = serde_json::to_vec_pretty(self).map_err(Error::Manifest)?;
        std::fs::write(&path, json)?;
        Ok(path)
    }

    pub fn load(path: &Path) -> Result<Self> {
        serde_json::from_slice(&std::fs::read(path)?).map_err(Error::Manifest)
    }
}

/// What a restore writes, and what it leaves alone and why.
#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    pub changes: Map<String, Value>,
    pub skipped: Vec<String>,
}

/// Compares a backup with the reader's settings now. Only settings that differ are written; an
/// enum is matched by its option label, so a reordered or longer option list still restores the
/// same choice.
pub fn plan_restore(backup: &[Setting], current: &[Setting]) -> Plan {
    let mut plan = Plan::default();
    for saved in backup {
        if WRITE_ONLY.contains(&saved.key.as_str()) {
            plan.skipped.push(format!(
                "{}: the reader never sends it, so the backup does not hold it",
                saved.name
            ));
            continue;
        }
        let Some(now) = current
            .iter()
            .find(|s| s.key == saved.key && s.kind == saved.kind)
        else {
            plan.skipped
                .push(format!("{}: this reader has no such setting", saved.name));
            continue;
        };
        let target = match saved.kind.as_str() {
            "enum" => match saved
                .label()
                .and_then(|label| now.options.iter().position(|o| o == label))
            {
                Some(index) => Value::from(index),
                None => {
                    let label = saved.label().unwrap_or("?");
                    plan.skipped.push(format!(
                        "{}: the option \"{label}\" is not on this reader",
                        saved.name
                    ));
                    continue;
                }
            },
            "value" if !in_range(&saved.value, now) => {
                plan.skipped.push(format!(
                    "{}: {} is out of this reader's range",
                    saved.name, saved.value
                ));
                continue;
            }
            _ => saved.value.clone(),
        };
        if target != now.value {
            plan.changes.insert(saved.key.clone(), target);
        }
    }
    plan
}

fn in_range(value: &Value, setting: &Setting) -> bool {
    value.as_i64().is_some_and(|v| {
        setting.min.is_none_or(|min| v >= min) && setting.max.is_none_or(|max| v <= max)
    })
}

/// The result of [`restore`].
#[derive(Debug)]
pub struct Restored {
    pub written: usize,
    pub skipped: Vec<String>,
    /// Settings the reader still shows differently after the restore.
    pub differ: Vec<String>,
    /// Backed-up networks the reader does not have. They need their password typed again.
    pub missing_networks: Vec<String>,
}

/// Refuses a backup from another kind of reader: X3 and X4 settings share keys whose values mean
/// different things.
pub fn check_restore_target(backup: &SettingsBackup, reader: &Status) -> Result<()> {
    if backup.status.device != reader.device {
        return Err(Error::Refused(format!(
            "The backup is from a CrossInk {} reader, and this one is {}. Restore only to the same kind of reader.",
            backup.status.device, reader.device
        )));
    }
    Ok(())
}

/// Writes the changes in `confirmed`, the plan the user saw, then reads them back. A second
/// round catches a setting whose options depend on another one, such as the font size on the
/// chosen font; it writes only keys that `confirmed` holds, so nothing unseen is written.
pub fn restore(reader: &Reader, backup: &SettingsBackup, confirmed: &Plan) -> Result<Restored> {
    check_restore_target(backup, &reader.status()?)?;
    let mut pending = confirmed.changes.clone();
    let mut written = 0;
    for _ in 0..2 {
        if pending.is_empty() {
            break;
        }
        reader.apply(&pending)?;
        written += pending.len();
        pending = plan_restore(&backup.settings, &reader.settings()?).changes;
        pending.retain(|key, _| confirmed.changes.contains_key(key));
    }
    let names = reader.networks()?;
    Ok(Restored {
        written,
        differ: pending.keys().cloned().collect(),
        skipped: confirmed.skipped.clone(),
        missing_networks: backup
            .networks
            .iter()
            .filter(|ssid| !names.iter().any(|n| &&n.ssid == ssid))
            .cloned()
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn setting(value: Value) -> Setting {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn parses_the_documented_settings_reply() {
        let items: Vec<Setting> = serde_json::from_str(
            r#"[{"key":"fontSize","name":"Font Size","category":"Reader","type":"enum","value":1,"options":["10 pt","12 pt"]},
                {"key":"sleepTimeout","name":"Sleep","category":"System","type":"value","value":10,"min":1,"max":60,"step":1}]"#,
        )
        .unwrap();
        assert_eq!(items[0].label(), Some("12 pt"));
        assert_eq!(items[1].max, Some(60));
    }

    #[test]
    fn a_saved_backup_does_not_hold_the_readers_address() {
        let status: Status = serde_json::from_value(
            json!({"version":"2.1.0","mode":"STA","device":"X4","ip":"192.168.7.42"}),
        )
        .unwrap();
        let backup = SettingsBackup {
            taken_at: 1,
            status,
            settings: Vec::new(),
            networks: vec!["Home".into()],
        };
        let dir = tempfile::tempdir().unwrap();
        let path = backup.save(dir.path()).unwrap();
        assert!(
            !std::fs::read_to_string(&path)
                .unwrap()
                .contains("192.168.7.42")
        );
        assert_eq!(SettingsBackup::load(&path).unwrap().status.device, "X4");
    }

    #[test]
    fn refuses_a_backup_from_another_kind_of_reader() {
        let status = |device: &str| -> Status {
            serde_json::from_value(json!({"version":"2.1.0","mode":"STA","device":device})).unwrap()
        };
        let backup = SettingsBackup {
            taken_at: 1,
            status: status("X3"),
            settings: Vec::new(),
            networks: Vec::new(),
        };
        assert!(matches!(
            check_restore_target(&backup, &status("X4")),
            Err(Error::Refused(_))
        ));
        assert!(check_restore_target(&backup, &status("X3")).is_ok());
    }

    #[test]
    fn restores_an_enum_by_its_label_when_the_options_moved() {
        // An SD font installed later shifts "Bookerly" from index 2 to index 3.
        let saved = setting(
            json!({"key":"fontFamily","name":"Font","type":"enum","value":2,"options":["Lexend","Bitter","Bookerly"]}),
        );
        let now = setting(
            json!({"key":"fontFamily","name":"Font","type":"enum","value":0,"options":["Lexend","Bitter","Atkinson","Bookerly"]}),
        );
        let plan = plan_restore(&[saved], &[now]);
        assert_eq!(plan.changes.get("fontFamily"), Some(&json!(3)));
        assert!(plan.skipped.is_empty());
    }

    #[test]
    fn skips_what_it_cannot_restore_and_writes_only_differences() {
        let backup = [
            setting(
                json!({"key":"fontFamily","name":"Font","type":"enum","value":2,"options":["Lexend","Bitter","Bookerly"]}),
            ),
            setting(
                json!({"key":"koPassword","name":"KOReader password","type":"string","value":""}),
            ),
            setting(json!({"key":"gone","name":"Old setting","type":"toggle","value":1})),
            setting(json!({"key":"sleep","name":"Sleep","type":"value","value":90})),
            setting(json!({"key":"deviceName","name":"Name","type":"string","value":"reader"})),
            setting(json!({"key":"darkMode","name":"Dark","type":"toggle","value":1})),
        ];
        let current = [
            setting(
                json!({"key":"fontFamily","name":"Font","type":"enum","value":0,"options":["Lexend","Bitter"]}),
            ),
            setting(
                json!({"key":"koPassword","name":"KOReader password","type":"string","value":""}),
            ),
            setting(
                json!({"key":"sleep","name":"Sleep","type":"value","value":10,"min":1,"max":60}),
            ),
            setting(json!({"key":"deviceName","name":"Name","type":"string","value":"reader"})),
            setting(json!({"key":"darkMode","name":"Dark","type":"toggle","value":0})),
        ];
        let plan = plan_restore(&backup, &current);
        assert_eq!(
            plan.changes,
            json!({"darkMode": 1}).as_object().unwrap().clone()
        );
        let why = plan.skipped.join("\n");
        for name in ["Font", "KOReader password", "Old setting", "Sleep"] {
            assert!(why.contains(name), "{name} not reported in:\n{why}");
        }
    }
}
