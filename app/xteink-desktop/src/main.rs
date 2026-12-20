//! XTEINK X4 desktop app: find the reader, read its chip info, back up and restore its flash,
//! and install firmware.
//!
//! Device work blocks for minutes, so it runs on a worker thread that sends [`Event`]s back;
//! `poll` applies them on the UI thread.

#![forbid(unsafe_code)]

mod view;

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};

use rune::{App, AppSpec, FileDialogOptions, Tx, Waker};
use xteink_core::backup::{self, Backup};
use xteink_core::device::{Device, DeviceInfo, Model, Progress};
use xteink_core::firmware::{self, Firmware};
use xteink_core::ports::{self, Port};

pub struct State {
    library: PathBuf,
    ports: Vec<Port>,
    selected: Option<usize>,
    device: Option<DeviceInfo>,
    /// The reader model. The chip settles it for the X4; for an ESP32-S3 the user picks the
    /// X4 Classic or X4 Pro, or a reader running CrossInk names it in its USB product string.
    model: Option<Model>,
    /// The flashing guard's answer for `device`: the verified backup's file name, or why not.
    guard: Option<Result<String, String>>,
    busy: Option<Busy>,
    /// A restore that waits for the user to confirm the erase.
    confirm: Option<Backup>,
    /// A firmware install that waits for the user to confirm it.
    install: Option<Firmware>,
    notice: Option<Notice>,
    events: Receiver<Event>,
    sender: Sender<Event>,
    waker: Option<Waker>,
}

struct Busy {
    what: &'static str,
    progress: Option<Progress>,
}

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
            guard: None,
            busy: None,
            confirm: None,
            install: None,
            notice: None,
            events,
            sender,
            waker: None,
        };
        state.rescan();
        state
    }

    fn port(&self) -> Option<&Port> {
        self.selected.and_then(|i| self.ports.get(i))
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
        self.model = None;
        self.guard = None;
    }

    fn select(&mut self, index: usize) {
        if self.selected != Some(index) {
            self.selected = Some(index);
            self.device = None;
            self.model = None;
            self.guard = None;
        }
    }

    /// Runs `job` on a worker thread with a channel back to `poll`.
    fn spawn(&mut self, what: &'static str, job: impl FnOnce(Port, PathBuf, &dyn Fn(Event)) -> Event + Send + 'static) {
        let (Some(port), None) = (self.port().cloned(), &self.busy) else { return };
        self.busy = Some(Busy { what, progress: None });
        self.notice = None;
        let (sender, waker, library) = (self.sender.clone(), self.waker.clone(), self.library.clone());
        std::thread::spawn(move || {
            let send = |event| {
                let _ = sender.send(event);
                if let Some(waker) = &waker {
                    waker();
                }
            };
            send(job(port, library, &send));
        });
    }

    fn read_info(&mut self) {
        self.spawn("Reading chip info", |port, library, _| {
            Event::Info(read_info(&port, &library).map_err(|e| e.to_string()))
        });
    }

    fn back_up(&mut self) {
        self.spawn("Backing up full flash", |port, library, send| {
            let result = backup::backup_device(&port, &library, &mut |p| send(Event::Progress(p)));
            Event::BackedUp(result.map_err(|e| e.to_string()))
        });
    }

    fn choose_restore(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions {
            title: "Choose a backup manifest".into(),
            directory: Some(self.library.clone()),
            ..Default::default()
        }
        .filter("Backup manifest", &["json"]);
        tx.open_file(options, |s: &mut State, answer, _| match answer {
            Ok(Some(path)) => match Backup::open(&path) {
                Ok(chosen) => s.confirm = Some(chosen),
                Err(e) => s.notice = Some(Notice::Error(format!("Cannot open {}: {e}", path.display()))),
            },
            Ok(None) => {}
            Err(e) => s.notice = Some(Notice::Error(e.to_string())),
        });
    }

    /// Called only from the confirmation sheet's erase button.
    fn restore_confirmed(&mut self) {
        let Some(chosen) = self.confirm.take() else { return };
        self.spawn("Restoring backup", move |port, _, send| {
            let result = backup::restore_device(&port, &chosen, &mut |p| send(Event::Progress(p)));
            Event::Restored(result.map_err(|e| e.to_string()))
        });
    }

    fn choose_firmware(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions { title: "Choose a firmware image".into(), ..Default::default() }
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

    /// Called only from the install sheet's confirm button.
    fn install_confirmed(&mut self) {
        let (Some(chosen), Some(model)) = (self.install.take(), self.model) else { return };
        self.spawn("Installing firmware", move |port, library, send| {
            let result = firmware::install(&port, &library, &chosen, model, &mut |p| send(Event::Progress(p)));
            Event::Installed(result.map_err(|e| e.to_string()))
        });
    }

    fn apply(&mut self, event: Event) {
        if let Event::Progress(p) = event {
            if let Some(busy) = &mut self.busy {
                busy.progress = Some(p);
            }
            return;
        }
        self.busy = None;
        match event {
            Event::Progress(_) => {}
            Event::Info(Ok((info, guard))) => {
                // The USB product string is the running firmware's, read by the scan before
                // the chip was reset into its loader.
                let product = self.port().and_then(|port| port.usb.product.clone()).unwrap_or_default();
                self.model = match info.models() {
                    [only] => Some(*only),
                    models => Model::named_in(product.as_bytes()).filter(|m| models.contains(m)),
                };
                self.device = Some(info);
                self.guard = Some(guard);
            }
            Event::BackedUp(Ok(done)) => {
                self.guard = Some(Ok(done.manifest.image.clone()));
                self.notice = Some(Notice::Ok(format!("Backup saved and verified: {}", done.manifest_path.display())));
            }
            Event::Restored(Ok(())) => {
                self.notice = Some(Notice::Ok("Restore written and verified. The reader restarts now.".into()));
            }
            Event::Installed(Ok(slot)) => {
                self.notice = Some(Notice::Ok(format!(
                    "Firmware written to app slot {slot} and verified. The reader restarts into it. To go back, restore your backup."
                )));
            }
            Event::Info(Err(e)) | Event::BackedUp(Err(e)) | Event::Restored(Err(e)) | Event::Installed(Err(e)) => {
                self.notice = Some(Notice::Error(e));
            }
        }
    }
}

fn read_info(port: &Port, library: &std::path::Path) -> xteink_core::Result<(DeviceInfo, Result<String, String>)> {
    let device = Device::connect(port)?;
    let info = device.info.clone();
    device.finish()?;
    let guard = backup::require_verified_backup(library, &info.mac)
        .map(|found| found.manifest.image)
        .map_err(|e| e.to_string());
    Ok((info, guard))
}

fn main() {
    let spec = AppSpec {
        setup: Some(|s: &mut State, waker| s.waker = Some(waker)),
        poll: Some(|s: &mut State, _, _| {
            let mut changed = false;
            while let Ok(event) = s.events.try_recv() {
                s.apply(event);
                changed = true;
            }
            changed
        }),
        scenes: view::SCENES,
        ..AppSpec::new("XTEINK X4", (560.0, 600.0), State::new, view::view)
    };
    App::new(spec).run();
}
