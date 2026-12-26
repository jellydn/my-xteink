//! The guided setup: the user picks the firmware, and the app walks through its steps in order.
//!
//! The flow only decides the order and which step may start. Each step runs an action the app
//! already has, with that action's own checks and confirmation sheet, so the flow adds no way
//! to write to the reader.
//!
//! The flow also downloads CrossInk and CrossPoint from their official GitHub releases, from the
//! stable or the beta channel. Stock firmware comes from XTEINK's server through [`crate::stock`].

use serde::Deserialize;

use crate::device::Model;
use crate::firmware::Firmware;
use crate::sdcard::Target;
use crate::{Error, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    CrossInk,
    CrossPoint,
    Stock,
}

impl Choice {
    pub const ALL: [Choice; 3] = [Choice::CrossInk, Choice::CrossPoint, Choice::Stock];

    pub fn name(self) -> &'static str {
        match self {
            Choice::CrossInk => "CrossInk",
            Choice::CrossPoint => "CrossPoint",
            Choice::Stock => "XTEINK stock",
        }
    }

    /// CrossPoint and CrossInk share one SD-card layout.
    pub fn sd_target(self) -> Target {
        if self == Choice::Stock {
            Target::Stock
        } else {
            Target::CrossInk
        }
    }

    /// Only CrossInk has the web API for Wi-Fi networks and settings. On the others, the Wi-Fi
    /// step is done on the reader, and settings have no backup to restore. Reading sync uses the
    /// OPDS and settings endpoints that CrossInk and CrossPoint share. It comes last, so a
    /// settings restore cannot put an old sync server back over it.
    pub fn steps(self) -> &'static [Step] {
        use Step::*;
        match self {
            Choice::CrossInk => &[
                Backup,
                Firmware,
                Fonts,
                Dictionary,
                SleepImage,
                Wifi,
                Settings,
                ReadingSync,
            ],
            Choice::CrossPoint => &[
                Backup,
                Firmware,
                Fonts,
                Dictionary,
                SleepImage,
                Wifi,
                ReadingSync,
            ],
            Choice::Stock => &[Backup, Firmware, Fonts, Dictionary, SleepImage, Wifi],
        }
    }
}

/// Which GitHub releases to take from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    /// The project's latest release. GitHub leaves out pre-releases here.
    Stable,
    /// The newest release, pre-releases (RC, beta) included. When the newest one is stable,
    /// this is the same as [`Channel::Stable`].
    Beta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Backup,
    Firmware,
    Fonts,
    Dictionary,
    SleepImage,
    Wifi,
    Settings,
    /// Optional: a BookOrbit server as the OPDS catalog and the KOReader sync server.
    ReadingSync,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Done,
    Skipped,
    /// The step to do now.
    Ready,
    /// An earlier step is not finished.
    Waiting,
}

/// Where the user is in one firmware's steps. Steps run strictly in order: a step is ready only
/// when every step before it is done or skipped. The backup cannot be skipped, so nothing that
/// writes firmware comes before a verified backup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Flow {
    pub choice: Choice,
    finished: Vec<(Step, State)>,
}

impl Flow {
    pub fn new(choice: Choice) -> Self {
        Flow {
            choice,
            finished: Vec::new(),
        }
    }

    pub fn current(&self) -> Option<Step> {
        self.choice.steps().get(self.finished.len()).copied()
    }

    pub fn state(&self, step: Step) -> State {
        match self.finished.iter().find(|(s, _)| *s == step) {
            Some((_, state)) => state.clone(),
            None if self.current() == Some(step) => State::Ready,
            None => State::Waiting,
        }
    }

    /// Marks the current step done. A finished action for any other step, such as a font copied
    /// from the SD card's own buttons, does not move the flow.
    pub fn finish(&mut self, step: Step) {
        if self.current() == Some(step) {
            self.finished.push((step, State::Done));
        }
    }

    pub fn skip(&mut self, step: Step) -> Result<()> {
        if step == Step::Backup {
            return Err(Error::Refused(
                "The backup cannot be skipped: it is the way back if a later step fails.".into(),
            ));
        }
        if self.current() == Some(step) {
            self.finished.push((step, State::Skipped));
        }
        Ok(())
    }
}

/// An official GitHub release, and its firmware file for one model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Release {
    pub version: String,
    /// `YYYY-MM-DD`, from GitHub's publish time.
    pub date: String,
    pub prerelease: bool,
    /// `None` when the release was read without a model: the version and date do not depend
    /// on it, but the file does.
    pub file: Option<Asset>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asset {
    pub name: String,
    pub url: String,
}

const MODELS: [Model; 3] = [Model::X4, Model::X4Classic, Model::X4Pro];

fn repo(choice: Choice) -> Option<&'static str> {
    match choice {
        Choice::CrossInk => Some("uxjulia/CrossInk"),
        Choice::CrossPoint => Some("crosspoint-reader/crosspoint-reader"),
        Choice::Stock => None,
    }
}

/// Picks the model's file from a release's file names, by each project's naming:
/// CrossInk `firmware-x4-classic-v2.0.0.bin` (an RC has no `v`: `firmware-x4-classic-2.1.0-4eefdc6-RC.bin`),
/// CrossPoint `crosspoint-2.1.0-x4c.bin` or `crosspoint-2.1.0rc06-x4c.bin`. The X4 shares its build
/// with the X3 in both.
pub fn pick_asset(choice: Choice, model: Model, names: &[String]) -> Option<String> {
    let found = |hit: &dyn Fn(&str) -> bool| names.iter().find(|n| hit(n)).cloned();
    match choice {
        Choice::CrossInk => {
            let tag = match model {
                Model::X4 => "x3-x4",
                Model::X4Classic => "x4-classic",
                Model::X4Pro => "x4-pro",
            };
            found(&|n| n.starts_with(&format!("firmware-{tag}-")) && n.ends_with(".bin"))
        }
        Choice::CrossPoint => {
            let tag = match model {
                Model::X4 => "x3-x4",
                Model::X4Classic => "x4c",
                Model::X4Pro => "x4pro",
            };
            found(&|n| n.starts_with("crosspoint-") && n.ends_with(&format!("-{tag}.bin")))
        }
        Choice::Stock => None,
    }
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    prerelease: bool,
    assets: Vec<GitHubAsset>,
}

#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
}

/// The release in GitHub's answer for the latest release, with the file for `model` if given.
pub fn parse_release(choice: Choice, model: Option<Model>, body: &[u8]) -> Result<Release> {
    release_for(choice, model, serde_json::from_slice(body)?)
}

/// The newest release in GitHub's list (newest first) that has a file for `model`, or for any
/// X4-family model when `model` is `None`, for the beta channel. A release without one, such
/// as a build for other readers only, is passed over.
pub fn parse_newest(choice: Choice, model: Option<Model>, body: &[u8]) -> Result<Release> {
    let releases: Vec<GitHubRelease> = serde_json::from_slice(body)?;
    let wanted: &[Model] = match &model {
        Some(model) => std::slice::from_ref(model),
        None => &MODELS,
    };
    let names = |r: &GitHubRelease| r.assets.iter().map(|a| a.name.clone()).collect::<Vec<_>>();
    let release = releases
        .into_iter()
        .find(|r| {
            wanted
                .iter()
                .any(|&m| pick_asset(choice, m, &names(r)).is_some())
        })
        .ok_or_else(|| {
            let what = model.map_or("an X4-family reader", Model::name);
            Error::Refused(format!(
                "No recent {} release has a firmware file for {what}.",
                choice.name()
            ))
        })?;
    release_for(choice, model, release)
}

fn release_for(choice: Choice, model: Option<Model>, release: GitHubRelease) -> Result<Release> {
    let date = release
        .published_at
        .clone()
        .unwrap_or_default()
        .chars()
        .take(10)
        .collect();
    let file = match model {
        Some(model) => Some(asset_for(choice, model, &release)?),
        None => None,
    };
    Ok(Release {
        version: release.tag_name,
        date,
        prerelease: release.prerelease,
        file,
    })
}

fn asset_for(choice: Choice, model: Model, release: &GitHubRelease) -> Result<Asset> {
    let names: Vec<String> = release.assets.iter().map(|a| a.name.clone()).collect();
    let name = pick_asset(choice, model, &names).ok_or_else(|| {
        Error::Refused(format!(
            "{} {} has no firmware file for the {}.",
            choice.name(),
            release.tag_name,
            model.name()
        ))
    })?;
    let url = release
        .assets
        .iter()
        .find(|a| a.name == name)
        .map(|a| a.browser_download_url.clone())
        .unwrap_or_default();
    if !url.starts_with("https://github.com/") {
        return Err(Error::Refused(format!(
            "The download link for {name} is not on github.com: {url}"
        )));
    }
    Ok(Asset { name, url })
}

/// The release on `channel`, with its file for `model`. Without a model, only the version and
/// date are read; reading only releases needs no reader.
pub fn latest(choice: Choice, model: Option<Model>, channel: Channel) -> Result<Release> {
    let repo = repo(choice).ok_or_else(|| {
        Error::Refused("Stock firmware comes from XTEINK's server, not GitHub.".into())
    })?;
    let path = match channel {
        Channel::Stable => "releases/latest",
        Channel::Beta => "releases?per_page=10",
    };
    let body = ureq::get(&format!("https://api.github.com/repos/{repo}/{path}"))
        .call()
        .and_then(|mut r| r.body_mut().with_config().limit(4 << 20).read_to_vec())
        .map_err(|e| {
            Error::Network(format!(
                "Cannot ask GitHub for {}'s releases: {e}",
                choice.name()
            ))
        })?;
    match channel {
        Channel::Stable => parse_release(choice, model, &body),
        Channel::Beta => parse_newest(choice, model, &body),
    }
}

/// Downloads the release's file and checks it like a chosen file. `release` must have been
/// read for `model`.
pub fn download(release: &Release, model: Model) -> Result<Firmware> {
    let file = release.file.as_ref().ok_or_else(|| {
        Error::Refused(format!(
            "Release {} was read without a model, so it has no file to download.",
            release.version
        ))
    })?;
    let image = ureq::get(&file.url)
        .call()
        .and_then(|mut r| r.body_mut().with_config().limit(16 << 20).read_to_vec())
        .map_err(|e| Error::Network(format!("Cannot download {}: {e}. Try again.", file.name)))?;
    with_release_model(Firmware::from_bytes(file.name.clone(), image)?, model)
}

/// CrossPoint images do not name their model, and the X4 Classic and X4 Pro share a chip. The
/// project published this file for `model`, so the file name stands in for the missing name, as
/// XTEINK's server does for stock. An image that names another model is still refused.
pub fn with_release_model(mut firmware: Firmware, model: Model) -> Result<Firmware> {
    match firmware.model {
        Some(named) if named != model => Err(Error::Refused(format!(
            "{} is published for the {}, but its image names the {}.",
            firmware.name,
            model.name(),
            named.name()
        ))),
        _ => {
            firmware.model = Some(model);
            Ok(firmware)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_run_in_order_and_the_backup_cannot_be_skipped() {
        let mut flow = Flow::new(Choice::Stock);
        assert_eq!(flow.state(Step::Backup), State::Ready);
        assert_eq!(flow.state(Step::Firmware), State::Waiting);
        assert!(flow.skip(Step::Backup).is_err());
        // A font copied from the SD card's own buttons does not move the flow.
        flow.finish(Step::Fonts);
        assert_eq!(flow.current(), Some(Step::Backup));
        flow.finish(Step::Backup);
        flow.skip(Step::Firmware).unwrap();
        assert_eq!(flow.state(Step::Firmware), State::Skipped);
        assert_eq!(flow.current(), Some(Step::Fonts));
        for step in [Step::Fonts, Step::Dictionary, Step::SleepImage, Step::Wifi] {
            flow.finish(step);
        }
        assert_eq!(flow.current(), None);
    }

    #[test]
    fn picks_each_projects_file_for_the_model() {
        let crossink: Vec<String> = [
            "firmware-x3-x4-v2.0.0.bin",
            "firmware-x4-classic-v2.0.0.bin",
            "firmware-x4-pro-v2.0.0.bin",
            "crossink-languages-2.0.0.zip",
        ]
        .map(String::from)
        .into();
        assert_eq!(
            pick_asset(Choice::CrossInk, Model::X4Classic, &crossink).as_deref(),
            Some("firmware-x4-classic-v2.0.0.bin")
        );
        assert_eq!(
            pick_asset(Choice::CrossInk, Model::X4, &crossink).as_deref(),
            Some("firmware-x3-x4-v2.0.0.bin")
        );
        let rc: Vec<String> = [
            "firmware-x3-x4-2.1.0-4eefdc6-RC.bin",
            "firmware-x4-classic-2.1.0-4eefdc6-RC.bin",
        ]
        .map(String::from)
        .into();
        assert_eq!(
            pick_asset(Choice::CrossInk, Model::X4Classic, &rc).as_deref(),
            Some("firmware-x4-classic-2.1.0-4eefdc6-RC.bin")
        );
        assert_eq!(pick_asset(Choice::CrossInk, Model::X4Pro, &rc), None);
        let crosspoint: Vec<String> = [
            "crosspoint-2.1.0-x3-x4.bin",
            "crosspoint-2.1.0-x4c.bin",
            "crosspoint-2.1.0-x4pro.bin",
            "crosspoint-2.1.0-picco.bin",
        ]
        .map(String::from)
        .into();
        assert_eq!(
            pick_asset(Choice::CrossPoint, Model::X4Pro, &crosspoint).as_deref(),
            Some("crosspoint-2.1.0-x4pro.bin")
        );
        assert_eq!(
            pick_asset(Choice::CrossPoint, Model::X4Classic, &crosspoint).as_deref(),
            Some("crosspoint-2.1.0-x4c.bin")
        );
        assert_eq!(
            pick_asset(Choice::CrossPoint, Model::X4Classic, &crossink),
            None
        );
    }

    #[test]
    fn the_release_names_the_model_only_when_the_image_does_not() {
        let image = |model| Firmware {
            name: "f.bin".into(),
            chip: "esp32s3",
            model,
            sha256: String::new(),
            image: Vec::new(),
            full_image: None,
        };
        assert_eq!(
            with_release_model(image(None), Model::X4Classic)
                .unwrap()
                .model,
            Some(Model::X4Classic)
        );
        assert!(with_release_model(image(Some(Model::X4Pro)), Model::X4Classic).is_err());
    }

    #[test]
    fn beta_takes_the_newest_release_that_has_the_models_file() {
        // As GitHub lists them, newest first: an RC for other readers only, an RC, then stable.
        let body = br#"[
            {"tag_name":"v2.2.0-rc","prerelease":true,"published_at":"2026-12-20T10:00:00Z","assets":[{"name":"firmware-x4-pro-2.2.0-RC.bin","browser_download_url":"https://github.com/a"}]},
            {"tag_name":"v2.1.0-rc-2","prerelease":true,"published_at":"2026-12-17T23:22:29Z","assets":[{"name":"firmware-x4-classic-2.1.0-4eefdc6-RC.bin","browser_download_url":"https://github.com/b"}]},
            {"tag_name":"v2.0.0","prerelease":false,"published_at":"2026-11-25T20:38:10Z","assets":[{"name":"firmware-x4-classic-v2.0.0.bin","browser_download_url":"https://github.com/c"}]}
        ]"#;
        let beta = parse_newest(Choice::CrossInk, Some(Model::X4Classic), body).unwrap();
        assert_eq!(
            (beta.version.as_str(), beta.date.as_str(), beta.prerelease),
            ("v2.1.0-rc-2", "2026-12-17", true)
        );
        assert_eq!(
            beta.file.unwrap().name,
            "firmware-x4-classic-2.1.0-4eefdc6-RC.bin"
        );
        assert_eq!(
            parse_newest(Choice::CrossInk, Some(Model::X4Pro), body)
                .unwrap()
                .version,
            "v2.2.0-rc"
        );
        assert!(parse_newest(Choice::CrossInk, Some(Model::X4), body).is_err());
        // Without a model, the newest X4-family release, and no file yet.
        let any = parse_newest(Choice::CrossInk, None, body).unwrap();
        assert_eq!((any.version.as_str(), any.file), ("v2.2.0-rc", None));
    }

    #[test]
    fn refuses_a_release_link_off_github() {
        let body = br#"{"tag_name":"2.1.0","assets":[{"name":"crosspoint-2.1.0-x4c.bin","browser_download_url":"https://example.com/crosspoint-2.1.0-x4c.bin"}]}"#;
        assert!(matches!(
            parse_release(Choice::CrossPoint, Some(Model::X4Classic), body),
            Err(Error::Refused(_))
        ));
        let missing = br#"{"tag_name":"2.1.0","assets":[]}"#;
        assert!(parse_release(Choice::CrossPoint, Some(Model::X4Classic), missing).is_err());
        // A version check without a model does not need the file yet.
        assert_eq!(
            parse_release(Choice::CrossPoint, None, missing)
                .unwrap()
                .version,
            "2.1.0"
        );
    }
}
