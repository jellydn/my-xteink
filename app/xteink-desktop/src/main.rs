//! XTEINK X4 desktop app: find the reader, read its chip info, back up and restore its flash,
//! install firmware, and reach CrossInk over Wi-Fi for its networks and settings. It also
//! updates itself from the repository's GitHub releases.
//!
//! Device work blocks for minutes, so it runs on a worker thread that sends [`Event`]s back;
//! `poll` applies them on the UI thread.

#![forbid(unsafe_code)]

mod guided;
mod view;

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use guided::Whole;
use rune::{App, AppSpec, FileDialogOptions, TextEdit, Tx, WakeKey, Waker};
use xteink_core::backup::{self, Backup, Safety};
use xteink_core::catalog::{self, Collection, Package};
use xteink_core::device::{Device, DeviceInfo, Model, Progress};
use xteink_core::ebook_fonts::{self, Release};
use xteink_core::firmware::{self, Firmware, TableChoice};
use xteink_core::ports::{self, Port};
use xteink_core::reading_sync;
use xteink_core::sdcard::{self, Install, Kind, Target};
use xteink_core::setup::{self, Channel, Choice, Flow, Step};
use xteink_core::setup_backup::{CardPlan, SetupBackup};
use xteink_core::stock;
use xteink_core::update::{self, Update};
use xteink_core::web::{self, Network, Plan, Reader, Restored, SettingsBackup};

pub struct State {
    library: PathBuf,
    ports: Vec<Port>,
    selected: Option<usize>,
    device: Option<DeviceInfo>,
    /// The reader model, chosen by the user in the Device or Firmware section. It is kept when
    /// the port goes away: the reader resets after each read or write, and its port comes back.
    /// Read chip info replaces it only when the chip rules it out ([`DeviceInfo::settle_model`]).
    /// Every write checks the chip against it again.
    model: Option<Model>,
    /// The user chose, on the danger sheet that says there is then no way back, to flash
    /// without a verified backup until the app quits.
    no_backup: bool,
    /// The "Install without backup" danger sheet is open.
    confirm_no_backup: bool,
    /// The flashing guard's answer for `device`: the verified backup's title, or why not.
    guard: Option<Result<String, String>>,
    busy: Option<Busy>,
    /// The user's optional note for the next full-flash backup.
    backup_label: TextEdit,
    /// The open backup list: the connected reader's backups, or all of them before Read chip
    /// info. `None` inside while the list loads.
    backups: Option<Option<Vec<Backup>>>,
    /// A restore that waits for the user to confirm the erase.
    confirm: Option<Backup>,
    /// A firmware install that waits for the user to confirm it.
    install: Option<Firmware>,
    /// A stock image whose partition table differs from the reader's, waiting for the user to
    /// choose a restore, a table replacement or neither.
    stock_mismatch: Option<(Firmware, stock::Mismatch)>,
    /// A stock install that replaces the partition table, waiting for its own confirmation.
    repartition: Option<Firmware>,
    /// A full-flash write of XTEINK's whole image, waiting for its own confirmation.
    full_flash: Option<Firmware>,
    /// The reader's SD card as a folder on this computer.
    card: Option<PathBuf>,
    /// The firmware that reads the card, which decides folders and formats. Guessed from the
    /// card's folders; the user can change it, and must choose when the guess fails.
    card_target: Option<Target>,
    /// The model for font installs. It is separate from `model`, which is cleared when the serial
    /// port goes away: stock firmware turns its port off in USB Mode, the only mode that shows
    /// the card. A wrong choice cannot write a font the reader rejects silently: each model's
    /// font rule is checked by the plan, and the user sees the plan before anything is copied.
    card_model: Option<Model>,
    /// Font, dictionary or sleep image copies that wait for the user to confirm them on one
    /// sheet. Several only for font families picked from ebook-fonts.
    sd_install: Vec<Install>,
    /// The open Inky catalog sheet.
    catalog: Option<Catalog>,
    /// The open ebook-fonts sheet.
    fonts: Option<FontSheet>,
    /// The ebook-fonts release read this session. It is kept after the sheet closes, because
    /// each read is one of the 60 GitHub API calls a network may make in an hour.
    fonts_release: Option<Release>,
    /// The reader's address for CrossInk's web API, and the Wi-Fi form.
    host: TextEdit,
    ssid: TextEdit,
    password: TextEdit,
    /// The reader that the last Connect reached. Every later Wi-Fi job goes to its host, so a
    /// confirmation sheet always names the reader that the job writes to.
    web: Option<Connected>,
    /// A settings restore and what it would change, waiting for the user to confirm it.
    settings_restore: Option<(SettingsBackup, Plan)>,
    /// A Wi-Fi network change waiting for the user to confirm it.
    wifi_change: Option<WifiChange>,
    /// The reading-sync form. The logins stay in memory only: nothing saves them, and the
    /// password fields are cleared when the write starts.
    sync: SyncForm,
    /// A reading-sync write and what it changes, waiting for the user to confirm it.
    sync_plan: Option<reading_sync::Plan>,
    /// The Firmware card's choice, channel, and the release found for them and the model it
    /// was found for. A release is for one model, so a changed model needs a new check.
    pick: Choice,
    channel: Channel,
    found: Option<(Option<Model>, Found)>,
    /// The guided setup for the firmware the user picked.
    flow: Option<Flow>,
    /// The step whose guided button started the running action. Only that action moves the
    /// flow, so the same kind of action started elsewhere in the window does not.
    guided: Option<Step>,
    whole: Option<Whole>,
    /// A whole-setup card restore waiting for the user to confirm it.
    card_restore: Option<CardPlan>,
    notice: Option<Notice>,
    /// A newer release of this app, found at start or by Check for updates.
    update: Option<Update>,
    /// The update is in place of the old app and runs after a restart.
    updated: bool,
    /// The model the stock version check last ran for. The check runs again only when the
    /// selected model changes.
    stock_checked: Option<Model>,
    /// A stock release on XTEINK's server that differs from the version this app knows, with
    /// that version.
    stock_news: Option<(stock::Release, &'static str)>,
    events: Receiver<Event>,
    sender: Sender<Event>,
    waker: Option<Waker>,
    /// When `poll` next checks the port list or a running job, in `poll`'s clock seconds.
    next_tick: f64,
    /// Whether the 2 s check may replace the port list. Headless scenes turn it off, so the real
    /// scan does not replace their made-up ports and device.
    follow_ports: bool,
}

pub struct Catalog {
    collection: Collection,
    /// `None` while the list loads.
    packages: Option<Result<Vec<Package>, String>>,
}

pub struct FontSheet {
    tab: ebook_fonts::Collection,
    /// The family names the user ticked, in the order ticked.
    picked: Vec<String>,
    /// Why the release could not be read. Without it and without a release, the list loads.
    error: Option<String>,
}

pub struct Connected {
    /// The address typed in the form when Connect ran.
    host: String,
    status: web::Status,
    networks: Vec<Network>,
}

#[derive(Clone)]
pub enum Found {
    Github(setup::Release),
    Stock(stock::Release),
}

pub enum WifiChange {
    /// `None` keeps the password the reader has for an existing network.
    Save {
        ssid: String,
        password: Option<String>,
        index: Option<u32>,
    },
    Delete {
        ssid: String,
        index: u32,
    },
}

pub struct SyncForm {
    server: TextEdit,
    opds_user: TextEdit,
    opds_password: TextEdit,
    sync_user: TextEdit,
    sync_password: TextEdit,
}

struct Busy {
    what: String,
    progress: Option<Progress>,
    /// What the user must keep connected meanwhile: the cable for device jobs, the reader's
    /// File Transfer screen for Wi-Fi jobs. Empty when nothing needs to stay connected.
    hint: &'static str,
}

/// The notice after a reading-sync write that read back as written.
const SYNC_WRITTEN: &str = "BookOrbit written and read back. The reader never sends the sync password back, so test it on the reader as the guided setup shows.";

const CABLE: &str = "Keep the cable connected until this finishes.";

/// The running version. The release workflow refuses a tag that differs from it.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    Ok(String),
    Error(String),
}

enum Event {
    Progress(Progress),
    Info(Result<(DeviceInfo, Result<String, String>), String>),
    BackedUp(Result<Backup, String>),
    Restored(Result<(), String>),
    /// The OTA slot that now holds the new firmware.
    Installed(Result<u32, String>),
    /// XTEINK's full image was written over the whole flash.
    FullFlashed(Result<(), String>),
    /// What was copied to the card, so the guided setup knows which step finished.
    Copied(Kind, Result<String, String>),
    /// The release that a Check latest found, with the choice, channel and model it was for.
    Found(Choice, Channel, Option<Model>, Result<Found, String>),
    /// A CrossInk or CrossPoint release downloaded from GitHub, ready for the install sheet.
    Official(Result<Firmware, String>),
    /// A new whole-setup backup, with the flash backup's title for the flashing guard.
    SetupStarted(Result<(SetupBackup, String), String>),
    /// A part added to the whole-setup backup, with what to tell the user.
    SetupSaved(Result<(SetupBackup, String), String>),
    SetupOpened(Result<Whole, String>),
    /// A verified flash backup the user picked for the guided backup step, by title.
    BackupChosen(Result<String, String>),
    CardRestored(Result<usize, String>),
    Listed(Collection, Result<Vec<Package>, String>),
    /// The backups for the backup list.
    Backups(Vec<Backup>),
    /// Stock firmware downloaded from XTEINK, ready for the install sheet.
    Stock(Result<(Firmware, Option<stock::Mismatch>), String>),
    /// The folder a catalog package was unpacked into.
    Downloaded(Collection, Result<PathBuf, String>),
    /// The latest ebook-fonts release, for the font sheet.
    FontsListed(Result<Release, String>),
    /// One folder per ebook-fonts family, unpacked for the card layout of this target.
    FontsDownloaded(Target, Result<Vec<PathBuf>, String>),
    /// The reader's web status and saved networks.
    Web(Result<Connected, String>),
    /// A saved or removed network, with what to tell the user, and the list read again after it.
    WifiChanged(String, Result<Connected, String>),
    SettingsSaved(Result<PathBuf, String>),
    /// A settings backup and the changes it would make, ready for the confirmation sheet.
    SettingsPlanned(Result<(SettingsBackup, Plan), String>),
    SettingsRestored(Result<Restored, String>),
    /// A reading-sync write planned against the reader, ready for the confirmation sheet.
    SyncPlanned(Result<reading_sync::Plan, String>),
    /// What the reader still shows differently after the reading-sync write.
    SyncWritten(Result<Vec<String>, String>),
    /// The latest release, if newer. `true` when the user asked, so "no update" is shown too.
    UpdateChecked(bool, Result<Option<Update>, String>),
    Updated(Result<(), String>),
    /// A stock release that differs from the version this app knows. `None` also when the check
    /// failed: the user did not ask, and the Firmware section reports XTEINK's errors.
    StockChecked(Option<(stock::Release, &'static str)>),
}

impl State {
    fn new() -> Self {
        let (sender, events) = channel();
        let mut state = State {
            library: backup::library_dir(),
            ports: Vec::new(),
            selected: None,
            device: None,
            model: None,
            no_backup: false,
            confirm_no_backup: false,
            guard: None,
            busy: None,
            backup_label: TextEdit::default(),
            backups: None,
            confirm: None,
            install: None,
            stock_mismatch: None,
            repartition: None,
            full_flash: None,
            card: None,
            card_target: None,
            card_model: None,
            sd_install: Vec::new(),
            catalog: None,
            fonts: None,
            fonts_release: None,
            host: TextEdit::new(web::DEFAULT_HOST),
            ssid: TextEdit::default(),
            password: TextEdit::default().secure(),
            web: None,
            settings_restore: None,
            wifi_change: None,
            sync: SyncForm {
                server: TextEdit::default(),
                opds_user: TextEdit::default(),
                opds_password: TextEdit::default().secure(),
                sync_user: TextEdit::default(),
                sync_password: TextEdit::default().secure(),
            },
            sync_plan: None,
            pick: Choice::CrossInk,
            channel: Channel::Stable,
            found: None,
            flow: None,
            guided: None,
            whole: None,
            card_restore: None,
            notice: None,
            update: None,
            updated: false,
            stock_checked: None,
            stock_news: None,
            events,
            sender,
            waker: None,
            next_tick: 0.0,
            follow_ports: true,
        };
        state.rescan();
        state
    }

    fn port(&self) -> Option<&Port> {
        self.selected.and_then(|i| self.ports.get(i))
    }

    /// What a flash write asks of the backup. The write itself finds the reader's verified
    /// backup when it connects and stops without one, unless the user chose to go without; a
    /// known backup is still used then.
    pub(crate) fn safety(&self) -> Safety {
        match &self.guard {
            Some(Ok(_)) => Safety::RequireBackup,
            _ if self.no_backup => Safety::NoBackup,
            _ => Safety::RequireBackup,
        }
    }

    /// Called from both Model rows, so the Device, Firmware and SD card sections agree.
    pub(crate) fn choose_model(&mut self, model: Model) {
        if self.busy.is_none() {
            self.model = Some(model);
            self.card_model = Some(model);
        }
    }

    /// Called only from the "Install without backup" danger sheet's confirm button.
    pub(crate) fn no_backup_confirmed(&mut self) {
        self.confirm_no_backup = false;
        self.no_backup = true;
    }

    fn rescan(&mut self) {
        match ports::scan() {
            Ok(found) => {
                self.ports = found;
                self.selected = self.ports.iter().position(Port::is_reader);
                self.notice = None;
            }
            Err(e) => self.notice = Some(Notice::Error(format!("Cannot list serial ports: {e}"))),
        }
        self.device = None;
        self.guard = None;
    }

    /// Rescans without the Rescan button's reset, so the list follows the reader as its port
    /// comes and goes: stock firmware turns the port off, and a reset re-creates it. The chosen
    /// port and device facts stay while that port stays; the model stays in any case. Returns whether the list changed.
    fn refresh_ports(&mut self) -> bool {
        if !self.follow_ports {
            return false;
        }
        let Ok(found) = ports::scan() else {
            return false;
        };
        if found
            .iter()
            .map(|p| &p.name)
            .eq(self.ports.iter().map(|p| &p.name))
        {
            return false;
        }
        let before = self.port().map(|p| p.name.clone());
        self.ports = found;
        self.selected = before
            .as_ref()
            .and_then(|name| self.ports.iter().position(|p| &p.name == name))
            .or_else(|| self.ports.iter().position(Port::is_reader));
        if self.port().map(|p| &p.name) != before.as_ref() {
            self.device = None;
            self.guard = None;
        }
        true
    }

    fn select(&mut self, index: usize) {
        if self.selected != Some(index) {
            self.selected = Some(index);
            self.device = None;
            self.guard = None;
        }
    }

    /// Runs a device `job` on a worker thread with the selected port.
    fn spawn(
        &mut self,
        what: impl Into<String>,
        job: impl FnOnce(Port, PathBuf, &dyn Fn(Event)) -> Event + Send + 'static,
    ) {
        let Some(port) = self.port().cloned() else {
            return;
        };
        let library = self.library.clone();
        self.spawn_job(what, CABLE, move |send| job(port, library, send));
    }

    /// Runs `job` on a worker thread with a channel back to `poll`. One job at a time.
    fn spawn_job(
        &mut self,
        what: impl Into<String>,
        hint: &'static str,
        job: impl FnOnce(&dyn Fn(Event)) -> Event + Send + 'static,
    ) {
        if self.busy.is_some() {
            return;
        }
        self.busy = Some(Busy {
            what: what.into(),
            progress: None,
            hint,
        });
        self.notice = None;
        let (sender, waker) = (self.sender.clone(), self.waker.clone());
        std::thread::spawn(move || {
            let send = |event| {
                let _ = sender.send(event);
                if let Some(waker) = &waker {
                    waker();
                }
            };
            send(job(&send));
        });
    }

    fn choose_card(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions {
            title: "Choose the reader's SD card (USB Drive mode or a card reader)".into(),
            directory: Some(PathBuf::from("/Volumes")),
            ..Default::default()
        };
        tx.open_folder(options, |s: &mut State, answer, _| match answer {
            Ok(Some(path)) => match sdcard::check_card(&path) {
                Ok(()) => {
                    s.card_target = sdcard::detect_target(&path);
                    s.card = Some(path);
                }
                Err(e) => s.notice = Some(Notice::Error(e.to_string())),
            },
            Ok(None) => {}
            Err(e) => s.notice = Some(Notice::Error(e.to_string())),
        });
    }

    /// Asks for the source, plans the install, and opens the confirmation sheet. Nothing is
    /// written to the card until the user confirms.
    fn choose_sd_source(&mut self, kind: Kind, tx: &mut Tx) {
        let Some(target) = self.card_target else {
            return;
        };
        // Stock imports a dictionary from the StarDict ZIP as downloaded, not from a folder.
        let (title, folder) = match (kind, target) {
            (Kind::Font, _) => ("Choose one font family folder", true),
            (Kind::Dictionary, Target::CrossInk) => ("Choose a StarDict dictionary folder", true),
            (Kind::Dictionary, Target::Stock) => ("Choose a StarDict dictionary ZIP", false),
            (Kind::SleepImage, _) => ("Choose a sleep image", false),
        };
        let options = FileDialogOptions {
            title: title.into(),
            ..Default::default()
        };
        let on_answer = move |s: &mut State, answer: rune::FileDialogResult, _: &mut Tx| {
            let (Ok(Some(source)), Some(card)) = (answer, s.card.clone()) else {
                return;
            };
            let planned = match kind {
                Kind::Font => sdcard::plan_font(&card, &source, s.card_model, target),
                Kind::Dictionary => sdcard::plan_dictionary(&card, &source, target),
                Kind::SleepImage => sdcard::plan_sleep_image(&card, &source, target),
            };
            match planned {
                Ok(plan) => s.sd_install = vec![plan],
                Err(e) => s.notice = Some(Notice::Error(e.to_string())),
            }
        };
        if folder {
            tx.open_folder(options, on_answer);
        } else if kind == Kind::Dictionary {
            tx.open_file(options.filter("StarDict ZIP", &["zip"]), on_answer);
        } else {
            tx.open_file(
                options.filter("Image", &["png", "jpg", "jpeg", "bmp"]),
                on_answer,
            );
        }
    }

    fn open_catalog(&mut self, collection: Collection) {
        self.catalog = Some(Catalog {
            collection,
            packages: None,
        });
        self.spawn_job("Reading Inky's catalog", "", move |_| {
            Event::Listed(
                collection,
                catalog::list(collection).map_err(|e| e.to_string()),
            )
        });
    }

    /// Downloads into a temporary folder only. The copy to the card waits for the same
    /// confirmation sheet as a folder the user chose.
    fn download(&mut self, index: usize) {
        let Some(Catalog {
            collection,
            packages: Some(Ok(packages)),
        }) = &self.catalog
        else {
            return;
        };
        let (collection, package) = (*collection, packages[index].clone());
        self.catalog = None;
        let cache = std::env::temp_dir().join("xteink-catalog");
        self.spawn_job(format!("{} from Inky", package.filename), "", move |send| {
            let result = catalog::download(collection, &package, &cache, &mut |p| {
                send(Event::Progress(p))
            });
            Event::Downloaded(collection, result.map_err(|e| e.to_string()))
        });
    }

    fn open_fonts(&mut self) {
        self.fonts = Some(FontSheet {
            tab: ebook_fonts::Collection::Core,
            picked: Vec::new(),
            error: None,
        });
        if self.fonts_release.is_none() {
            self.spawn_job("Reading the latest ebook-fonts release", "", |_| {
                Event::FontsListed(
                    ebook_fonts::latest(ebook_fonts::RELEASES_API).map_err(|e| e.to_string()),
                )
            });
        }
    }

    fn toggle_font(&mut self, family: &str) {
        if let Some(sheet) = &mut self.fonts {
            match sheet.picked.iter().position(|f| f == family) {
                Some(at) => _ = sheet.picked.remove(at),
                None => sheet.picked.push(family.to_string()),
            }
        }
    }

    /// Downloads the ticked families into a temporary folder only. The copy to the card waits
    /// for the confirmation sheet, as for a folder the user chose.
    fn download_fonts(&mut self) {
        let (Some(sheet), Some(release), Some(target)) =
            (&self.fonts, &self.fonts_release, self.card_target)
        else {
            return;
        };
        let picks: Vec<ebook_fonts::Family> = release
            .families
            .iter()
            .filter(|f| sheet.picked.contains(&f.name))
            .cloned()
            .collect();
        if picks.is_empty() {
            return;
        }
        let release = release.clone();
        self.fonts = None;
        let what = match picks.as_slice() {
            [one] => format!("{} from ebook-fonts", one.name),
            many => format!("{} font families from ebook-fonts", many.len()),
        };
        let cache = std::env::temp_dir().join("xteink-ebook-fonts");
        self.spawn_job(what, "", move |send| {
            let result = ebook_fonts::download(&release, &picks, target, &cache, &mut |p| {
                send(Event::Progress(p))
            });
            Event::FontsDownloaded(target, result.map_err(|e| e.to_string()))
        });
    }

    /// Called only from the SD-card confirmation sheet's button. The plans are copied one after
    /// another; a failure stops the rest and names what was already copied.
    fn sd_install_confirmed(&mut self) {
        let (plans, Some(card)) = (std::mem::take(&mut self.sd_install), self.card.clone()) else {
            return;
        };
        let Some(kind) = plans.first().map(|p| p.kind) else {
            return;
        };
        let what = match plans.as_slice() {
            [one] => format!("Copying {} to the SD card", one.name),
            many => format!("Copying {} font families to the SD card", many.len()),
        };
        self.spawn_job(
            what,
            "Keep the drive connected until this finishes.",
            move |send| {
                let total: u64 = plans.iter().map(Install::bytes).sum();
                let mut before = 0;
                let mut copied: Vec<&str> = Vec::new();
                for plan in &plans {
                    let result = sdcard::apply(&card, plan, &mut |p| {
                        send(Event::Progress(Progress {
                            done: before + p.done,
                            total: total.max(before + p.total),
                            ..p
                        }))
                    });
                    if let Err(e) = result {
                        let done = if copied.is_empty() {
                            String::new()
                        } else {
                            format!(" Copied and verified before it: {}.", copied.join(", "))
                        };
                        return Event::Copied(kind, Err(format!("{}: {e}.{done}", plan.name)));
                    }
                    before += plan.bytes();
                    copied.push(&plan.name);
                }
                let line = match plans.as_slice() {
                    [one] => format!(
                        "{} copied to {} and verified.",
                        one.name,
                        one.dest.display()
                    ),
                    _ => format!(
                        "{} font families copied and verified: {}.",
                        copied.len(),
                        copied.join(", ")
                    ),
                };
                Event::Copied(kind, Ok(line))
            },
        );
    }

    fn read_info(&mut self) {
        self.spawn("Reading chip info", |port, library, _| {
            Event::Info(read_info(&port, &library).map_err(|e| e.to_string()))
        });
    }

    fn back_up(&mut self) {
        let label = self.backup_label.text.clone();
        self.spawn("Backing up full flash", move |port, library, send| {
            let result = backup::backup_device(&port, &library, Some(&label), &mut |p| {
                send(Event::Progress(p))
            });
            Event::BackedUp(result.map_err(|e| e.to_string()))
        });
    }

    /// Opens the backup list. Backups from 0.2.1 and older name no firmware, so listing reads
    /// their images; that runs as a job.
    fn open_backups(&mut self) {
        let (library, mac) = (
            self.library.clone(),
            self.device.as_ref().map(|info| info.mac.clone()),
        );
        self.backups = Some(None);
        self.spawn_job("Reading backups", "", move |_| {
            Event::Backups(match mac {
                Some(mac) => backup::backups_of(&library, &mac),
                None => backup::list(&library),
            })
        });
    }

    /// For a backup outside the backup folder, such as one copied from another computer.
    fn choose_restore(&mut self, tx: &mut Tx) {
        self.backups = None;
        let options = FileDialogOptions {
            title: "Choose a backup manifest".into(),
            directory: Some(self.library.clone()),
            ..Default::default()
        }
        .filter("Backup manifest", &["json"]);
        tx.open_file(options, |s: &mut State, answer, _| match answer {
            Ok(Some(path)) => match Backup::open(&path) {
                Ok(chosen) => s.confirm = Some(chosen),
                Err(e) => {
                    s.notice = Some(Notice::Error(format!(
                        "Cannot open {}: {e}",
                        path.display()
                    )))
                }
            },
            Ok(None) => {}
            Err(e) => s.notice = Some(Notice::Error(e.to_string())),
        });
    }

    /// Called only from the confirmation sheet's erase button.
    fn restore_confirmed(&mut self) {
        let Some(chosen) = self.confirm.take() else {
            return;
        };
        self.spawn("Restoring backup", move |port, _, send| {
            let result = backup::restore_device(&port, &chosen, &mut |p| send(Event::Progress(p)));
            Event::Restored(result.map_err(|e| e.to_string()))
        });
    }

    fn choose_firmware(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions {
            title: "Choose a firmware image".into(),
            ..Default::default()
        }
        .filter("ESP app image", &["bin"]);
        tx.open_file(options, |s: &mut State, answer, _| match answer {
            Ok(Some(path)) => match Firmware::open(&path) {
                Ok(chosen) => s.install = Some(chosen),
                Err(e) => s.notice = Some(Notice::Error(e.to_string())),
            },
            Ok(None) => {}
            Err(e) => s.notice = Some(Notice::Error(e.to_string())),
        });
    }

    /// Reads which version the picked firmware and channel offer for the model. Nothing is
    /// downloaded yet, so the user sees the version and date before choosing to install.
    /// CrossInk and CrossPoint need no model or reader for this: without a model, the card
    /// shows the version and date, and the model's file is picked when installing.
    fn check_firmware(&mut self) {
        let (choice, channel, model) = (self.pick, self.channel, self.model);
        if choice == Choice::Stock && model.is_none() {
            return;
        }
        self.found = None;
        self.spawn_job("Checking for firmware", "", move |_| {
            let found = match (choice, model) {
                (Choice::Stock, Some(model)) => stock::latest(model).map(Found::Stock),
                _ => setup::latest(choice, model, channel).map(Found::Github),
            };
            Event::Found(choice, channel, model, found.map_err(|e| e.to_string()))
        });
    }

    /// Downloads the found release and opens the usual install sheet, with its guard checks.
    fn install_found(&mut self) {
        let (Some((for_model, found)), Some(model)) = (self.found.clone(), self.model) else {
            return;
        };
        let (choice, channel) = (self.pick, self.channel);
        self.guided = None;
        match found {
            Found::Stock(_) => self.fetch_stock(),
            // Read for this model: its file is known.
            Found::Github(release) if for_model == Some(model) => {
                self.spawn_job("Downloading firmware from GitHub", "", move |_| {
                    Event::Official(setup::download(&release, model).map_err(|e| e.to_string()))
                })
            }
            // Read without a model: find the model's file on the same channel now.
            Found::Github(_) => self.spawn_job("Downloading firmware from GitHub", "", move |_| {
                let result = setup::latest(choice, Some(model), channel)
                    .and_then(|release| setup::download(&release, model));
                Event::Official(result.map_err(|e| e.to_string()))
            }),
        }
    }

    /// Downloads XTEINK's stock firmware for the selected model and reads the reader's partition
    /// table. Nothing is written: a matching table opens the usual install sheet, and a
    /// different one opens the mismatch sheet.
    fn fetch_stock(&mut self) {
        let Some(model) = self.model else { return };
        self.spawn(
            "Downloading stock firmware from XTEINK",
            move |port, library, _| {
                let result = stock::latest(model)
                    .and_then(|release| stock::download(&release))
                    .and_then(|firmware| {
                        Ok((stock::preflight(&port, &library, &firmware)?, firmware))
                    })
                    .map(|(mismatch, firmware)| (firmware, mismatch));
                Event::Stock(result.map_err(|e| e.to_string()))
            },
        );
    }

    /// Called only from the install sheet's confirm button.
    fn install_confirmed(&mut self) {
        if let Some(chosen) = self.install.take() {
            self.run_install(chosen, TableChoice::Keep);
        }
    }

    /// Called only from the table replacement sheet's confirm button.
    fn repartition_confirmed(&mut self) {
        if let Some(chosen) = self.repartition.take() {
            self.run_install(chosen, TableChoice::Replace);
        }
    }

    /// Called only from the full-flash sheet's confirm button.
    fn full_flash_confirmed(&mut self) {
        let (Some(chosen), Some(model), safety) =
            (self.full_flash.take(), self.model, self.safety())
        else {
            return;
        };
        self.spawn("Writing XTEINK's full image", move |port, library, send| {
            let result = stock::flash_full(&port, &library, &chosen, model, safety, &mut |p| {
                send(Event::Progress(p))
            });
            Event::FullFlashed(result.map_err(|e| e.to_string()))
        });
    }

    fn run_install(&mut self, chosen: Firmware, table: TableChoice) {
        let (Some(model), safety) = (self.model, self.safety()) else {
            return;
        };
        self.spawn("Installing firmware", move |port, library, send| {
            let result =
                firmware::install(&port, &library, &chosen, model, table, safety, &mut |p| {
                    send(Event::Progress(p))
                });
            Event::Installed(result.map_err(|e| e.to_string()))
        });
    }

    /// Runs a job against the reader's web server at `host`.
    fn spawn_web(
        &mut self,
        host: String,
        what: &'static str,
        job: impl FnOnce(Reader, String, PathBuf) -> Event + Send + 'static,
    ) {
        match Reader::new(&host) {
            Ok(reader) => {
                let library = self.library.clone();
                self.spawn_job(
                    what,
                    "Keep File Transfer open on the reader until this finishes.",
                    move |_| job(reader, host, library),
                );
            }
            Err(e) => self.notice = Some(Notice::Error(e.to_string())),
        }
    }

    /// Runs a job against the reader that the last Connect reached, not the address in the form,
    /// which the user can edit after Connect.
    fn spawn_connected(
        &mut self,
        what: &'static str,
        job: impl FnOnce(Reader, String, PathBuf) -> Event + Send + 'static,
    ) {
        if let Some(host) = self.web.as_ref().map(|c| c.host.clone()) {
            self.spawn_web(host, what, job);
        }
    }

    /// The only Wi-Fi job that reads the address field.
    ///
    /// On the X4 Classic, the reader refused connections for a few minutes after File Transfer
    /// showed its address, and `crosspoint.local` sometimes did not resolve. So Connect tries 6
    /// times, 10 s apart. When it reached a `.local` name, later jobs use the IP address the
    /// reader reports; see [`lan_address_for`].
    fn connect_web(&mut self) {
        let host = self.host.text.trim().to_string();
        self.spawn_web(
            host,
            "Connecting to the reader over Wi-Fi",
            |reader, host, _| {
                let mut tries = 0;
                loop {
                    tries += 1;
                    match read_web(&reader, host.clone()) {
                        Err(_) if tries < 6 => {
                            std::thread::sleep(std::time::Duration::from_secs(10))
                        }
                        result => {
                            return Event::Web(result.map(|mut connected| {
                                if let Some(ip) =
                                    lan_address_for(&connected.host, &connected.status.ip)
                                {
                                    connected.host = ip;
                                }
                                connected
                            }));
                        }
                    }
                }
            },
        );
    }

    fn back_up_settings(&mut self) {
        self.spawn_connected("Backing up settings", |reader, _, library| {
            let result = SettingsBackup::take(&reader).and_then(|backup| backup.save(&library));
            Event::SettingsSaved(result.map_err(|e| e.to_string()))
        });
    }

    /// Opens a settings backup and compares it with the reader. Nothing is written until the
    /// user confirms the sheet that shows the changes.
    fn choose_settings_restore(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions {
            title: "Choose a settings backup".into(),
            directory: Some(self.library.join("settings")),
            ..Default::default()
        }
        .filter("Settings backup", &["json"]);
        tx.open_file(options, |s: &mut State, answer, _| match answer {
            Ok(Some(path)) => s.plan_settings_restore(path),
            Ok(None) => {}
            Err(e) => s.notice = Some(Notice::Error(e.to_string())),
        });
    }

    fn plan_settings_restore(&mut self, path: PathBuf) {
        self.spawn_connected("Comparing settings", move |reader, _, _| {
            let planned = SettingsBackup::load(&path).and_then(|backup| {
                web::check_restore_target(&backup, &reader.status()?)?;
                let plan = web::plan_restore(&backup.settings, &reader.settings()?);
                Ok((backup, plan))
            });
            Event::SettingsPlanned(planned.map_err(|e| e.to_string()))
        });
    }

    /// Called only from the settings restore sheet's button.
    fn settings_restore_confirmed(&mut self) {
        let Some((backup, plan)) = self.settings_restore.take() else {
            return;
        };
        self.spawn_connected("Restoring settings", move |reader, _, _| {
            Event::SettingsRestored(
                web::restore(&reader, &backup, &plan).map_err(|e| e.to_string()),
            )
        });
    }

    /// Fills the confirmation for the network in the form. A name the reader already has is an
    /// update, and an empty password field then keeps the saved password.
    fn ask_save_network(&mut self) {
        let ssid = self.ssid.text.trim().to_string();
        if ssid.is_empty() {
            self.notice = Some(Notice::Error("Type the network name first.".into()));
            return;
        }
        let index = self
            .web
            .as_ref()
            .and_then(|c| c.networks.iter().find(|n| n.ssid == ssid))
            .map(|n| n.index);
        let typed = self.password.text.clone();
        let password = if typed.is_empty() && index.is_some() {
            None
        } else {
            Some(typed)
        };
        self.wifi_change = Some(WifiChange::Save {
            ssid,
            password,
            index,
        });
    }

    /// Called only from the Wi-Fi sheet's button.
    fn wifi_change_confirmed(&mut self) {
        let Some(change) = self.wifi_change.take() else {
            return;
        };
        self.ssid.text.clear();
        self.password.text.clear();
        self.spawn_connected(
            "Changing the reader's Wi-Fi networks",
            move |reader, host, _| {
                let (written, done) = match &change {
                    WifiChange::Save {
                        ssid,
                        password,
                        index,
                    } => (
                        reader.save_network(ssid, password.as_deref(), *index),
                        format!("Network \"{ssid}\" saved on the reader."),
                    ),
                    WifiChange::Delete { ssid, index } => (
                        reader.delete_network(*index),
                        format!("Network \"{ssid}\" removed from the reader."),
                    ),
                };
                Event::WifiChanged(
                    done,
                    written
                        .map_err(|e| e.to_string())
                        .and_then(|()| read_web(&reader, host)),
                )
            },
        );
    }

    /// Asks GitHub for the latest release on a thread of its own, not as a job: the check is not
    /// a reader job, so it must not block one or end one.
    fn check_for_updates(&self, asked: bool) {
        let api =
            std::env::var("XTEINK_RELEASE_API").unwrap_or_else(|_| update::RELEASES_API.into());
        let (sender, waker) = (self.sender.clone(), self.waker.clone());
        std::thread::spawn(move || {
            let _ = sender.send(Event::UpdateChecked(
                asked,
                update::latest(&api, VERSION).map_err(|e| e.to_string()),
            ));
            if let Some(waker) = &waker {
                waker();
            }
        });
    }

    /// Asks XTEINK for the selected model's stock version on a thread of its own, like
    /// [`Self::check_for_updates`], when the selected model changes.
    fn check_stock_version(&mut self) {
        let Some(model) = self.model.filter(|&m| self.stock_checked != Some(m)) else {
            return;
        };
        self.stock_checked = Some(model);
        let (sender, waker) = (self.sender.clone(), self.waker.clone());
        std::thread::spawn(move || {
            let news = stock::latest(model).ok().and_then(|release| {
                let known = stock::newer_than_known(&release)?;
                Some((release, known))
            });
            let _ = sender.send(Event::StockChecked(news));
            if let Some(waker) = &waker {
                waker();
            }
        });
    }

    /// A job, so no reader job can start while the app replaces itself.
    fn install_update(&mut self) {
        let Some(found) = self.update.clone() else {
            return;
        };
        self.spawn_job("Downloading and installing the update", "", move |_| {
            let Some(app) = update::running_app() else {
                return Event::Updated(Err("This copy does not run from an app bundle. Install the update with install.sh.".into()));
            };
            Event::Updated(update::download(&found).and_then(|zip| update::install(&zip, &app)).map_err(|e| e.to_string()))
        });
    }

    fn apply(&mut self, event: Event) {
        match event {
            Event::Progress(p) => {
                if let Some(busy) = &mut self.busy {
                    busy.progress = Some(p);
                }
                return;
            }
            Event::UpdateChecked(asked, result) => {
                match result {
                    // An installed update keeps its bar: a later check must not rename it.
                    Ok(Some(found)) if !self.updated && self.busy.is_none() => {
                        self.update = Some(found)
                    }
                    Ok(None) if asked => {
                        self.notice = Some(Notice::Ok(format!(
                            "XTEINK Desktop {VERSION} is the latest version."
                        )))
                    }
                    Err(e) if asked => self.notice = Some(Notice::Error(e)),
                    // At start, the user did not ask, so the line must not replace another
                    // message. It still shows: a silent failure looks like "no update".
                    Err(e) if self.notice.is_none() && self.busy.is_none() => {
                        self.notice = Some(Notice::Error(start_check_failed(&e)))
                    }
                    _ => {}
                }
                return;
            }
            Event::StockChecked(news) => {
                if news.is_some() {
                    self.stock_news = news;
                }
                return;
            }
            _ => {}
        }
        self.busy = None;
        match event {
            Event::Progress(_) | Event::UpdateChecked(..) | Event::StockChecked(_) => {}
            Event::Updated(Ok(())) => self.updated = true,
            Event::Info(Ok((info, guard))) => {
                self.model = info.settle_model(self.model);
                self.card_model = self.model.or(self.card_model);
                self.device = Some(info);
                self.guard = Some(guard);
            }
            Event::BackedUp(Ok(done)) => {
                self.advance(Step::Backup);
                self.guard = Some(Ok(done.manifest.title()));
                self.backup_label = TextEdit::default();
                self.notice = Some(Notice::Ok(format!(
                    "Backup saved and verified: {}. File: {}",
                    done.manifest.title(),
                    done.manifest_path.display()
                )));
            }
            Event::Restored(Ok(())) => {
                self.notice = Some(Notice::Ok(
                    "Restore written and verified. The reader restarts now.".into(),
                ));
            }
            Event::Installed(Ok(slot)) => {
                self.advance(Step::Firmware);
                self.notice = Some(Notice::Ok(format!(
                    "Firmware written to app slot {slot} and verified. The reader restarts into it. To go back, restore your backup."
                )));
            }
            Event::Stock(Ok((firmware, None))) => self.install = Some(firmware),
            Event::Stock(Ok((firmware, Some(mismatch)))) => {
                self.stock_mismatch = Some((firmware, mismatch))
            }
            Event::Backups(found) => {
                if self.backups.is_some() {
                    self.backups = Some(Some(found));
                }
            }
            Event::Listed(collection, packages) => {
                if let Some(open) = self.catalog.as_mut().filter(|c| c.collection == collection) {
                    open.packages = Some(packages);
                }
            }
            Event::Downloaded(collection, Ok(folder)) => {
                let Some(card) = self.card.clone() else {
                    return;
                };
                let planned = match collection.kind() {
                    // Inky's packages are CrossInk formats; the card shows Inky only for CrossInk.
                    Kind::Dictionary => sdcard::plan_dictionary(&card, &folder, Target::CrossInk),
                    _ => sdcard::plan_font(&card, &folder, self.card_model, Target::CrossInk),
                };
                match planned {
                    Ok(plan) => self.sd_install = vec![plan],
                    Err(e) => self.notice = Some(Notice::Error(e.to_string())),
                }
            }
            Event::FontsListed(Ok(release)) => self.fonts_release = Some(release),
            Event::FontsListed(Err(e)) => {
                if let Some(sheet) = &mut self.fonts {
                    sheet.error = Some(e);
                }
            }
            Event::FontsDownloaded(target, Ok(folders)) => {
                let Some(card) = self.card.clone() else {
                    return;
                };
                let planned: Result<Vec<Install>, _> = folders
                    .iter()
                    .map(|folder| sdcard::plan_font(&card, folder, self.card_model, target))
                    .collect();
                match planned {
                    Ok(plans) => self.sd_install = plans,
                    Err(e) => self.notice = Some(Notice::Error(e.to_string())),
                }
            }
            Event::FullFlashed(Ok(())) => {
                self.advance(Step::Firmware);
                self.notice = Some(Notice::Ok(
                    "XTEINK's full image written and verified. Restart the reader if it does not restart; it starts stock firmware as from the factory. To go back, restore your backup.".into(),
                ));
            }
            Event::Web(Ok(read)) => self.web = Some(read),
            Event::WifiChanged(done, Ok(read)) => {
                self.web = Some(read);
                self.notice = Some(Notice::Ok(done));
            }
            Event::SettingsSaved(Ok(path)) => {
                self.notice = Some(Notice::Ok(format!(
                    "Settings saved: {}. Wi-Fi passwords are not in it; the reader never sends them.",
                    path.display()
                )));
            }
            Event::SettingsPlanned(Ok(planned)) => self.settings_restore = Some(planned),
            Event::SettingsRestored(Ok(done)) => {
                // Settings that still differ keep the step open, so the user can try again.
                if done.differ.is_empty() {
                    self.advance(Step::Settings);
                }
                self.notice = Some(restored_notice(&done));
            }
            Event::SyncPlanned(Ok(plan)) => self.sync_plan = Some(plan),
            Event::SyncWritten(Ok(differ)) => {
                // Values that still differ keep the step open, so the user can try again.
                self.notice = Some(if differ.is_empty() {
                    self.advance(Step::ReadingSync);
                    Notice::Ok(SYNC_WRITTEN.into())
                } else {
                    Notice::Error(format!(
                        "Written, but the reader still shows: {}. Check the address and logins, then try again.",
                        differ.join("; ")
                    ))
                });
            }
            Event::Official(Ok(firmware)) => self.install = Some(firmware),
            Event::Found(choice, channel, model, Ok(found)) => {
                // The user may have changed the choice while the check ran.
                if (choice, channel) == (self.pick, self.channel) {
                    self.found = Some((model, found));
                }
            }
            Event::SetupStarted(Ok((setup, title))) => {
                // A verified backup of this reader, like Use verified backup.
                self.finish_step(Step::Backup);
                self.guard = Some(Ok(title));
                self.whole = Some(Whole::Building(setup));
            }
            Event::SetupSaved(Ok((setup, line))) => {
                self.whole = Some(Whole::Building(setup));
                self.notice = Some(Notice::Ok(line));
            }
            Event::SetupOpened(Ok(whole)) => self.whole = Some(whole),
            Event::BackupChosen(Ok(title)) => {
                self.finish_step(Step::Backup);
                self.notice = Some(Notice::Ok(format!(
                    "Backup step done with the verified backup {title}. Flashing still checks it against the connected reader."
                )));
            }
            Event::CardRestored(Ok(count)) => {
                self.notice = Some(Notice::Ok(format!(
                    "{count} file(s) copied to the card and verified. Eject the drive in Finder, then restart the reader."
                )));
            }
            Event::Copied(kind, Ok(line)) => {
                self.advance(match kind {
                    Kind::Font => Step::Fonts,
                    Kind::Dictionary => Step::Dictionary,
                    Kind::SleepImage => Step::SleepImage,
                });
                self.notice = Some(Notice::Ok(format!(
                    "{line} Eject the drive in Finder, then restart the reader so it finds the new files."
                )));
            }
            Event::Info(Err(e))
            | Event::BackedUp(Err(e))
            | Event::Restored(Err(e))
            | Event::Installed(Err(e))
            | Event::Copied(_, Err(e))
            | Event::Official(Err(e))
            | Event::Found(.., Err(e))
            | Event::SetupStarted(Err(e))
            | Event::SetupSaved(Err(e))
            | Event::SetupOpened(Err(e))
            | Event::BackupChosen(Err(e))
            | Event::CardRestored(Err(e))
            | Event::Downloaded(_, Err(e))
            | Event::FontsDownloaded(_, Err(e))
            | Event::Web(Err(e))
            | Event::WifiChanged(_, Err(e))
            | Event::SettingsSaved(Err(e))
            | Event::SettingsPlanned(Err(e))
            | Event::SettingsRestored(Err(e))
            | Event::SyncPlanned(Err(e))
            | Event::SyncWritten(Err(e))
            | Event::Stock(Err(e))
            | Event::FullFlashed(Err(e))
            | Event::Updated(Err(e)) => {
                self.notice = Some(Notice::Error(e));
            }
        }
    }
}

/// The notice for a start-up update check that failed.
fn start_check_failed(error: &str) -> String {
    let why = if update::is_github_limit(error) {
        update::GITHUB_LIMIT
    } else {
        "Check the internet connection."
    };
    format!("{error}. {why} Click Check for updates to try again.")
}

/// The reader's own IP address to use instead of `host`, or `None` to keep `host`. Only a
/// `.local` name is replaced, and only by a private or link-local IPv4 address: the reply is
/// not proof of who answered, so it must not send later writes, such as a Wi-Fi password, to
/// an address outside the local network. Every sheet names the address it writes to.
fn lan_address_for(host: &str, reported: &str) -> Option<String> {
    let ip: std::net::Ipv4Addr = reported.parse().ok()?;
    (host.ends_with(".local") && (ip.is_private() || ip.is_link_local())).then(|| ip.to_string())
}

fn read_web(reader: &Reader, host: String) -> Result<Connected, String> {
    let status = reader.status().map_err(|e| e.to_string())?;
    let networks = reader.networks().map_err(|e| e.to_string())?;
    Ok(Connected {
        host,
        status,
        networks,
    })
}

fn restored_notice(done: &Restored) -> Notice {
    let mut lines = vec![format!(
        "{} setting(s) written and read back.",
        done.written
    )];
    if !done.differ.is_empty() {
        lines.push(format!(
            "Still different on the reader: {}.",
            done.differ.join(", ")
        ));
    }
    lines.extend(
        done.skipped
            .iter()
            .map(|why| format!("Not restored: {why}.")),
    );
    if !done.missing_networks.is_empty() {
        lines.push(format!(
            "Add these networks again with their passwords: {}.",
            done.missing_networks.join(", ")
        ));
    }
    let line = lines.join(" ");
    if done.differ.is_empty() {
        Notice::Ok(line)
    } else {
        Notice::Error(line)
    }
}

fn read_info(
    port: &Port,
    library: &std::path::Path,
) -> xteink_core::Result<(DeviceInfo, Result<String, String>)> {
    let device = Device::connect(port)?;
    let info = device.info.clone();
    device.finish()?;
    let guard = backup::require_verified_backup(library, &info.mac)
        .map(|found| found.manifest.title())
        .map_err(|e| e.to_string());
    Ok((info, guard))
}

fn main() {
    let spec = AppSpec {
        setup: Some(|s: &mut State, waker| {
            s.waker = Some(waker);
            s.check_for_updates(false);
        }),
        poll: Some(|s: &mut State, now, tx| {
            const TICK: WakeKey = WakeKey::new(1);
            let mut changed = false;
            while let Ok(event) = s.events.try_recv() {
                s.apply(event);
                changed = true;
            }
            s.check_stock_version();
            // A worker's wake was sometimes not followed by a frame on macOS, which left a
            // finished job on screen as running. The timer runs `poll` anyway: often while a job
            // runs, and every 2 s when idle to refresh the port list. A job holds its port, so
            // the list is left alone then.
            let interval = if s.busy.is_some() { 0.25 } else { 2.0 };
            if now >= s.next_tick {
                if s.busy.is_none() {
                    changed |= s.refresh_ports();
                }
                s.next_tick = now + interval;
            }
            s.next_tick = s.next_tick.min(now + interval);
            tx.wake_at_key(TICK, s.next_tick);
            changed
        }),
        scenes: view::SCENES,
        ..AppSpec::new("XTEINK X4", (600.0, 820.0), State::new, view::view)
    };
    App::new(spec).run();
}
