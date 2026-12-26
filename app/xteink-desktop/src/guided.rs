//! The guided setup and the whole-setup backup. Both only order actions the app already has:
//! every write still goes through that action's checks and its confirmation sheet.

use rune::tok::{radius, space, type_};
use rune::{El, FileDialogOptions, Tx, el, row, text};
use xteink_core::backup;
use xteink_core::reading_sync::{self, CATALOG_NAME, Login, Plan as SyncPlan};
use xteink_core::sdcard::Kind as Sd;
use xteink_core::setup::{self, Choice, Flow, State as StepState, Step};
use xteink_core::setup_backup::{CardPlan, SetupBackup};
use xteink_core::web::SettingsBackup;

use crate::view::{Kind, Paint, button, card, fact, field, mib, sheet};
use crate::{Event, Notice, State};

/// A whole-setup backup being made, or one opened to restore.
pub enum Whole {
    Building(SetupBackup),
    Restoring(SetupBackup),
}

impl State {
    pub(crate) fn start_flow(&mut self, choice: Choice) {
        if self.flow.as_ref().map(|f| f.choice) != Some(choice) {
            self.flow = Some(Flow::new(choice));
        }
    }

    /// Moves the guided setup on when the action that a guided button started for `step`
    /// finished. The same kind of action started elsewhere does not count.
    pub(crate) fn advance(&mut self, step: Step) {
        if self.guided == Some(step) {
            self.guided = None;
            self.finish_step(step);
        }
    }

    /// Marks `step` done without an action: the user's own Done, or a verified backup.
    pub(crate) fn finish_step(&mut self, step: Step) {
        if let Some(flow) = &mut self.flow {
            flow.finish(step);
        }
    }

    fn skip_step(&mut self) {
        let Some(flow) = &mut self.flow else { return };
        if let Some(step) = flow.current()
            && let Err(e) = flow.skip(step)
        {
            self.notice = Some(Notice::Error(e.to_string()));
        }
    }

    /// Downloads the official release for the chosen model and opens the usual install sheet.
    /// Nothing is written until the user confirms it.
    fn fetch_official(&mut self) {
        let (Some(flow), Some(model)) = (&self.flow, self.model) else {
            return;
        };
        let choice = flow.choice;
        self.guided = Some(Step::Firmware);
        if choice == Choice::Stock {
            return self.fetch_stock();
        }
        self.spawn_job("Downloading firmware from GitHub", "", move |_| {
            let result = setup::latest(choice, Some(model), setup::Channel::Stable)
                .and_then(|release| setup::download(&release, model));
            Event::Official(result.map_err(|e| e.to_string()))
        });
    }

    /// The SD-card steps use the layout of the firmware the flow installs.
    fn flow_sd_source(&mut self, kind: Sd, tx: &mut Tx) {
        if let Some(flow) = &self.flow {
            self.guided = Some(match kind {
                Sd::Font => Step::Fonts,
                Sd::Dictionary => Step::Dictionary,
                Sd::SleepImage => Step::SleepImage,
            });
            self.card_target = Some(flow.choice.sd_target());
            self.choose_sd_source(kind, tx);
        }
    }

    /// Backs up the full flash into a new whole-setup backup. The card and the settings are
    /// added later, because the reader needs another mode for each.
    fn back_up_setup(&mut self) {
        self.spawn(
            "Backing up full flash for the setup backup",
            |port, library, send| {
                let result =
                    backup::backup_device(&port, &library, None, &mut |p| send(Event::Progress(p)))
                        .and_then(|flash| Ok((SetupBackup::start(&library, &flash)?, flash)));
                Event::SetupStarted(
                    result
                        .map(|(setup, flash)| (setup, flash.manifest.title()))
                        .map_err(|e| e.to_string()),
                )
            },
        );
    }

    fn add_card_to_setup(&mut self) {
        let (Some(Whole::Building(setup)), Some(card)) = (&self.whole, self.card.clone()) else {
            return;
        };
        let mut setup = setup.clone();
        self.spawn_job(
            "Copying the SD card's setup folders",
            "Keep the drive connected until this finishes.",
            move |send| {
                let result = setup
                    .add_card(&card, &mut |p| send(Event::Progress(p)))
                    .map(|count| {
                        format!("{count} card file(s) added to the setup backup and checked.")
                    });
                Event::SetupSaved(result.map(|line| (setup, line)).map_err(|e| e.to_string()))
            },
        );
    }

    fn add_settings_to_setup(&mut self) {
        let Some(Whole::Building(setup)) = &self.whole else {
            return;
        };
        let mut setup = setup.clone();
        self.spawn_connected("Reading settings for the setup backup", move |reader, _, _| {
            let result = SettingsBackup::take(&reader).and_then(|settings| setup.add_settings(&settings));
            let line = "Settings added to the setup backup. Wi-Fi passwords are not in it; the reader never sends them.".to_string();
            Event::SetupSaved(result.map(|()| (setup, line)).map_err(|e| e.to_string()))
        });
    }

    /// Opens a setup backup to restore it, or with `resume` to add the parts it lacks. Resuming
    /// is how a backup started with the cable goes on after the app restarted in USB Drive
    /// mode, where the reader has no serial port.
    fn choose_setup(&mut self, resume: bool, tx: &mut Tx) {
        let options = FileDialogOptions {
            title: "Choose a setup backup (setup.json)".into(),
            directory: Some(self.library.join("setups")),
            ..Default::default()
        }
        .filter("Setup backup", &["json"]);
        tx.open_file(options, move |s: &mut State, answer, _| match answer {
            // Opening checks every file's checksum, which takes a moment for big dictionaries.
            Ok(Some(path)) => s.spawn_job("Checking the setup backup", "", move |_| {
                let opened = SetupBackup::open(&path).map(|setup| {
                    if resume {
                        Whole::Building(setup)
                    } else {
                        Whole::Restoring(setup)
                    }
                });
                Event::SetupOpened(opened.map_err(|e| e.to_string()))
            }),
            Ok(None) => {}
            Err(e) => s.notice = Some(Notice::Error(e.to_string())),
        });
    }

    /// Opens the usual restore sheet with the setup backup's copy of the flash.
    /// Marks the backup step done with a verified backup the user picks, for when the reader
    /// has no serial port, as in USB Drive mode. This only moves the flow: every flash write
    /// still needs a verified backup whose MAC matches the connected reader.
    fn choose_verified_backup(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions {
            title: "Choose a verified backup of this reader".into(),
            directory: Some(self.library.clone()),
            ..Default::default()
        }
        .filter("Backup manifest", &["json"]);
        tx.open_file(options, |s: &mut State, answer, _| match answer {
            Ok(Some(path)) => s.spawn_job("Checking the backup", "", move |_| {
                let checked = backup::Backup::open(&path)
                    .and_then(|b| b.load_verified_image().map(|_| b.manifest.title()));
                Event::BackupChosen(checked.map_err(|e| e.to_string()))
            }),
            Ok(None) => {}
            Err(e) => s.notice = Some(Notice::Error(e.to_string())),
        });
    }

    fn restore_setup_flash(&mut self) {
        let Some(Whole::Restoring(setup)) = &self.whole else {
            return;
        };
        match setup.flash() {
            Ok(flash) => self.confirm = Some(flash),
            Err(e) => self.notice = Some(Notice::Error(e.to_string())),
        }
    }

    fn plan_setup_card(&mut self) {
        let (Some(Whole::Restoring(setup)), Some(card)) = (&self.whole, &self.card) else {
            return;
        };
        match setup.plan_card_restore(card) {
            Ok(plan) => self.card_restore = Some(plan),
            Err(e) => self.notice = Some(Notice::Error(e.to_string())),
        }
    }

    /// Called only from the card restore sheet's button.
    fn card_restore_confirmed(&mut self) {
        let (Some(_), Some(Whole::Restoring(setup)), Some(card)) =
            (self.card_restore.take(), &self.whole, self.card.clone())
        else {
            return;
        };
        let setup = setup.clone();
        self.spawn_job(
            "Copying the setup to the SD card",
            "Keep the drive connected until this finishes.",
            move |send| {
                Event::CardRestored(
                    setup
                        .restore_card(&card, &mut |p| send(Event::Progress(p)))
                        .map_err(|e| e.to_string()),
                )
            },
        );
    }

    /// Reads the form, then the reader's catalogs and sync settings, and opens the confirmation
    /// sheet. Nothing is written until the user confirms it.
    fn ask_reading_sync(&mut self) {
        let f = &self.sync;
        let read = || -> xteink_core::Result<_> {
            Ok((
                reading_sync::server(&f.server.text)?,
                // Empty keeps the password the reader saved for this catalog.
                if f.opds_password.text.is_empty() {
                    Login::keep_saved("OPDS", &f.opds_user.text)?
                } else {
                    Login::new("OPDS", &f.opds_user.text, &f.opds_password.text)?
                },
                Login::new("KOReader sync", &f.sync_user.text, &f.sync_password.text)?,
            ))
        };
        match read() {
            Ok((server, opds, sync)) => self.spawn_connected(
                "Reading the reader's catalogs and sync settings",
                move |reader, _, _| {
                    let planned = reader.opds_servers().and_then(|catalogs| {
                        reading_sync::plan(server, opds, sync, &catalogs, &reader.settings()?)
                    });
                    Event::SyncPlanned(planned.map_err(|e| e.to_string()))
                },
            ),
            Err(e) => self.notice = Some(Notice::Error(e.to_string())),
        }
    }

    /// Called only from the reading-sync sheet's button.
    fn reading_sync_confirmed(&mut self) {
        let Some(plan) = self.sync_plan.take() else {
            return;
        };
        self.sync.opds_password.text.clear();
        self.sync.sync_password.text.clear();
        self.spawn_connected("Writing BookOrbit to the reader", move |reader, _, _| {
            Event::SyncWritten(reading_sync::apply(&reader, &plan).map_err(|e| e.to_string()))
        });
    }

    fn restore_setup_settings(&mut self) {
        let Some(path) = (match &self.whole {
            Some(Whole::Restoring(setup)) => setup.settings(),
            _ => None,
        }) else {
            return;
        };
        self.plan_settings_restore(path);
    }
}

fn step_title(choice: Choice, step: Step) -> &'static str {
    match (step, choice) {
        (Step::Backup, _) => "Back up the flash",
        (Step::Firmware, Choice::CrossInk) => "Install CrossInk",
        (Step::Firmware, Choice::CrossPoint) => "Install CrossPoint",
        (Step::Firmware, Choice::Stock) => "Install stock firmware",
        (Step::Fonts, _) => "Add fonts",
        (Step::Dictionary, _) => "Add a dictionary",
        (Step::SleepImage, Choice::Stock) => "Add a wallpaper",
        (Step::SleepImage, _) => "Add a sleep image",
        (Step::Wifi, _) => "Set up Wi-Fi",
        (Step::Settings, _) => "Restore settings",
        (Step::ReadingSync, _) => "Sync with BookOrbit (optional)",
    }
}

fn step_hint(choice: Choice, step: Step) -> &'static str {
    let stock = choice == Choice::Stock;
    match step {
        Step::Backup => {
            "This is the way back if a later step fails. Connect the cable and back up, or use a verified backup of this reader that you already have."
        }
        Step::Firmware if stock => {
            "Downloads XTEINK's latest stock image for your model, then shows the install sheet. Skip if the reader already runs it."
        }
        Step::Firmware => {
            "Downloads the latest official release for your model from GitHub, then shows the install sheet. Read chip info and choose the model first. Skip if the reader already runs it."
        }
        Step::Fonts if stock => {
            "On the reader, open USB Mode and choose its card. Then choose a folder of .ttf or .otf files, or download fonts with Download from ebook-fonts in the SD card section."
        }
        Step::Fonts => {
            "On the reader, open File Transfer > USB Drive and choose its card. Then choose one font family folder, or download fonts with Download from Inky or Download from ebook-fonts in the SD card section."
        }
        Step::Dictionary if stock => {
            "Choose the StarDict dictionary ZIP as downloaded. The reader imports it."
        }
        Step::Dictionary => {
            "Choose a StarDict dictionary folder, or download one with Download from Inky in the SD card section."
        }
        Step::SleepImage => {
            "Choose any PNG, JPEG or BMP. The app makes a 480×800 BMP that fits the screen."
        }
        Step::Wifi => match choice {
            Choice::CrossInk => {
                "On the reader, open File Transfer and join Wi-Fi. In the Wi-Fi section, Connect, then Save network. Click Done when the reader has your networks."
            }
            Choice::CrossPoint => {
                "On the reader, join your network in its Wi-Fi settings and type the password there. The app cannot do this step for CrossPoint."
            }
            Choice::Stock => {
                "On the reader, join your network in its Wi-Fi settings. Stock then updates itself over Wi-Fi."
            }
        },
        Step::Settings => {
            "Restore a settings backup from this or another X4-family reader, or set the reader by hand and skip this step."
        }
        Step::ReadingSync => {
            "Adds your BookOrbit library as the reader's OPDS catalog and makes BookOrbit its progress sync server. Connect in the Wi-Fi section first. Copy the logins from BookOrbit: Settings > OPDS (an OPDS user) and Settings > KOReader. Leave the OPDS password empty to keep the one the reader saved. The app does not save the logins."
        }
    }
}

/// How to check on the reader what the read-back cannot: that both logins work.
fn on_reader_test(choice: Choice) -> String {
    let sync = if choice == Choice::CrossPoint {
        "Sync Progress in the Reader Menu"
    } else {
        "Sync Book in the reader menu"
    };
    format!(
        "Test on the reader: 1. Open OPDS Browser, choose the BookOrbit catalog and download a book. 2. Open it, turn a few pages, choose {sync} and upload the progress. 3. Open the book in BookOrbit: it shows the same page. If a login fails, check it in BookOrbit and run this step again."
    )
}

/// The ready step's buttons. Each opens an existing action and its confirmation sheet.
fn step_actions(s: &State, step: Step, p: Paint) -> El {
    let idle = s.busy.is_none();
    let skip = button(
        p,
        "step-skip",
        "Skip",
        Kind::Plain,
        idle && step != Step::Backup,
        |s: &mut State, _| s.skip_step(),
    );
    let choose_card = button(
        p,
        "step-card",
        "Choose SD card…",
        Kind::Plain,
        idle,
        |s: &mut State, tx| s.choose_card(tx),
    );
    let has_card = s.card.is_some();
    let main = match step {
        Step::Backup => {
            let back_up = button(
                p,
                "step-backup",
                "Back up full flash",
                Kind::Primary,
                idle && s.port().is_some(),
                |s: &mut State, _| {
                    s.guided = Some(Step::Backup);
                    s.back_up();
                },
            );
            // With chip info, the guard already found this reader's backup; without a port, the
            // user picks one.
            let reuse = if matches!(s.guard, Some(Ok(_))) {
                button(
                    p,
                    "step-use-backup",
                    "Use verified backup",
                    Kind::Plain,
                    idle,
                    |s: &mut State, _| s.finish_step(Step::Backup),
                )
            } else {
                button(
                    p,
                    "step-use-backup",
                    "Use verified backup…",
                    Kind::Plain,
                    idle,
                    |s: &mut State, tx| s.choose_verified_backup(tx),
                )
            };
            return row()
                .key("step-actions")
                .gap(space::S2)
                .child(back_up)
                .child(reuse);
        }
        Step::Firmware => button(
            p,
            "step-firmware",
            "Download and install…",
            Kind::Primary,
            idle && s.model.is_some() && matches!(s.guard, Some(Ok(_))),
            |s: &mut State, _| s.fetch_official(),
        ),
        Step::Fonts if has_card => button(
            p,
            "step-font",
            "Add font…",
            Kind::Primary,
            idle,
            |s: &mut State, tx| s.flow_sd_source(Sd::Font, tx),
        ),
        Step::Dictionary if has_card => button(
            p,
            "step-dictionary",
            "Add dictionary…",
            Kind::Primary,
            idle,
            |s: &mut State, tx| s.flow_sd_source(Sd::Dictionary, tx),
        ),
        Step::SleepImage if has_card => button(
            p,
            "step-sleep",
            "Add image…",
            Kind::Primary,
            idle,
            |s: &mut State, tx| s.flow_sd_source(Sd::SleepImage, tx),
        ),
        Step::Fonts | Step::Dictionary | Step::SleepImage => choose_card,
        Step::Wifi => button(
            p,
            "step-done",
            "Done",
            Kind::Primary,
            idle,
            |s: &mut State, _| s.finish_step(Step::Wifi),
        ),
        Step::ReadingSync => return reading_sync_form(s, p, Some(skip)),
        Step::Settings => button(
            p,
            "step-settings",
            "Restore settings…",
            Kind::Primary,
            idle && s.web.is_some(),
            |s: &mut State, tx| {
                s.guided = Some(Step::Settings);
                s.choose_settings_restore(tx);
            },
        ),
    };
    row()
        .key("step-actions")
        .gap(space::S2)
        .child(main)
        .child(skip)
}

/// The server address and both logins, with the button that opens the confirmation sheet. The
/// guided step passes its Skip button; only a write started there moves the flow, as for the
/// settings restore. The Wi-Fi card shows the same form, except while the guided step shows it.
pub(crate) fn reading_sync_form(s: &State, p: Paint, skip: Option<El>) -> El {
    let f = &s.sync;
    // Filled fields hide their placeholders, so each row keeps a label.
    let line = |key: &'static str, label: &'static str, fields: Vec<El>| {
        row()
            .key(key)
            .w_full()
            .gap(space::S2)
            .center_y()
            .child(
                text(label)
                    .w(60.0)
                    .font(type_::LABEL)
                    .color(p.t.text_secondary),
            )
            .children(fields)
    };
    let ready = s.busy.is_none() && s.web.is_some();
    let write = if skip.is_some() {
        button(
            p,
            "step-sync",
            "Write to reader…",
            Kind::Primary,
            ready,
            |s: &mut State, _| {
                s.guided = Some(Step::ReadingSync);
                s.ask_reading_sync();
            },
        )
    } else {
        button(
            p,
            "wifi-sync",
            "Write to reader…",
            Kind::Primary,
            ready,
            |s: &mut State, _| {
                s.guided = None;
                s.ask_reading_sync();
            },
        )
    };
    rune::col()
        .key(if skip.is_some() {
            "step-actions"
        } else {
            "sync-form"
        })
        .w_full()
        .gap(space::S2)
        .child(line(
            "sync-address",
            "Server",
            vec![
                field(
                    p,
                    &f.server,
                    "sync-server",
                    "BookOrbit address, such as books.example.com",
                )
                .on_edit(|s: &mut State| &mut s.sync.server),
            ],
        ))
        .child(line(
            "sync-opds",
            "OPDS",
            vec![
                field(p, &f.opds_user, "sync-opds-user", "OPDS user")
                    .on_edit(|s: &mut State| &mut s.sync.opds_user),
                field(p, &f.opds_password, "sync-opds-password", "OPDS password")
                    .on_edit(|s: &mut State| &mut s.sync.opds_password),
            ],
        ))
        .child(line(
            "sync-kosync",
            "Sync",
            vec![
                field(p, &f.sync_user, "sync-user", "KOReader sync user")
                    .on_edit(|s: &mut State| &mut s.sync.sync_user),
                field(
                    p,
                    &f.sync_password,
                    "sync-password",
                    "KOReader sync password",
                )
                .on_edit(|s: &mut State| &mut s.sync.sync_password),
            ],
        ))
        .child(row().gap(space::S2).child(write).children(skip))
}

pub(crate) fn reading_sync_sheet(s: &State, plan: &SyncPlan, p: Paint) -> El {
    let to = s.web.as_ref().map_or("the reader".to_string(), |c| {
        format!("the reader at {}", c.host)
    });
    let catalog = match &plan.opds_entry {
        Some(entry) => format!("updates the catalog \"{}\"", entry.name),
        None => format!("adds the catalog {CATALOG_NAME}"),
    };
    let opds_password = if plan.opds.password.is_empty() {
        "keeping its saved password"
    } else {
        "with the password you typed"
    };
    let replaces = plan.replaces_sync.as_ref().map_or_else(String::new, |old| {
        format!(
            "\n\nThis replaces the current sync server, {old}. Progress saved there stays there."
        )
    });
    let body = format!(
        "This writes to {to}:\n\nOPDS: {catalog} at {}, user {}, {opds_password}.\n\nProgress sync: server type KOSync, server {}, user {}, the password you typed, and Document Matching set to Binary.{replaces}\n\nThen the app reads both back. The reader never sends passwords back, so the app can check that the OPDS password is saved, but not the sync password. The app does not save these logins.",
        plan.server.opds_url, plan.opds.username, plan.server.kosync_url, plan.sync.username
    );
    let confirm = button(
        p,
        "confirm-sync",
        "Write to reader",
        Kind::Primary,
        true,
        |s: &mut State, _| s.reading_sync_confirmed(),
    );
    sheet(
        p,
        "Write BookOrbit to the reader?",
        body,
        None,
        confirm,
        |s| s.sync_plan = None,
    )
}

pub(crate) fn guided_card(s: &State, p: Paint) -> El {
    let idle = s.busy.is_none();
    let choices = Choice::ALL.map(|choice| {
        let on = s.flow.as_ref().is_some_and(|f| f.choice == choice);
        el().key(format!("choice-{}", choice.name()))
            .role("radio")
            .label(choice.name())
            .checked(on)
            .focusable(idle)
            .h(28.0)
            .px(space::S3)
            .center()
            .radius(radius::MD)
            .fill(if on {
                p.accent.alpha(0.16)
            } else {
                p.t.control_track
            })
            .hover(p.t.hover)
            .on_press(move |s: &mut State| {
                if s.busy.is_none() {
                    s.start_flow(choice)
                }
            })
            .child(
                text(choice.name())
                    .font(type_::LABEL)
                    .color(if on { p.t.text } else { p.t.text_secondary })
                    .a11y_hidden(),
            )
    });
    let picker = row()
        .key("setup-choice")
        .w_full()
        .gap(space::S3)
        .center_y()
        .child(
            text("Firmware")
                .w(90.0)
                .font(type_::LABEL)
                .color(p.t.text_secondary),
        )
        .child(
            row()
                .role("radiogroup")
                .label("Firmware to set up")
                .gap(space::S2)
                .children(choices),
        );
    let card = card(p, "guided", "Guided setup").child(picker);
    let Some(flow) = &s.flow else {
        return card.child(text("Choose the firmware you want on the reader. The app then lists its steps in order, starting with a backup.")
            .key("setup-hint").w_full().wrap().font(type_::BODY).color(p.t.text_secondary));
    };
    let rows = flow.choice.steps().iter().enumerate().map(|(i, &step)| {
        let state = flow.state(step);
        let (mark, color) = match state {
            StepState::Done => ("Done", p.good),
            StepState::Skipped => ("Skipped", p.t.text_secondary),
            StepState::Ready => ("Now", p.accent),
            StepState::Waiting => ("", p.t.text_secondary),
        };
        let line = row()
            .w_full()
            .gap(space::S3)
            .center_y()
            .child(
                text(format!("{}. {}", i + 1, step_title(flow.choice, step)))
                    .font(type_::BODY)
                    .color(if state == StepState::Waiting {
                        p.t.text_secondary
                    } else {
                        p.t.text
                    }),
            )
            .child(el().grow(1.0))
            .child(text(mark).font(type_::LABEL).color(color));
        let mut item = rune::col()
            .key(format!("step-{i}"))
            .w_full()
            .gap(space::S2)
            .child(line);
        if state == StepState::Ready {
            item = item
                .child(
                    text(step_hint(flow.choice, step))
                        .w_full()
                        .wrap()
                        .font(type_::LABEL)
                        .color(p.t.text_secondary),
                )
                .child(step_actions(s, step, p));
        }
        if step == Step::ReadingSync && state == StepState::Done {
            item = item.child(
                text(on_reader_test(flow.choice))
                    .key("sync-test")
                    .w_full()
                    .wrap()
                    .font(type_::LABEL)
                    .color(p.t.text_secondary),
            );
        }
        item
    });
    let done = flow.current().is_none().then(|| {
        text("Setup finished. Eject the drive in Finder if it is mounted, and restart the reader.")
            .key("setup-done")
            .w_full()
            .wrap()
            .font(type_::BODY)
            .color(p.good)
    });
    card.children(rows).children(done)
}

pub(crate) fn whole_card(s: &State, p: Paint) -> El {
    let idle = s.busy.is_none();
    let card = card(p, "whole", "Whole setup backup");
    let (setup, building) = match &s.whole {
        None => {
            return card
                .child(text("One backup of the reader's flash, its CrossInk settings and the SD card's fonts, dictionaries and sleep images. Books are not included.")
                    .key("whole-hint").w_full().wrap().font(type_::BODY).color(p.t.text_secondary))
                .child(row().key("whole-actions").gap(space::S2)
                    .child(button(p, "whole-backup", "Back up whole setup", Kind::Primary, idle && s.port().is_some(), |s: &mut State, _| s.back_up_setup()))
                    .child(button(p, "whole-continue", "Continue a backup…", Kind::Plain, idle, |s: &mut State, tx| s.choose_setup(true, tx)))
                    .child(button(p, "whole-restore", "Restore whole setup…", Kind::Plain, idle, |s: &mut State, tx| s.choose_setup(false, tx))));
        }
        Some(Whole::Building(setup)) => (setup, true),
        Some(Whole::Restoring(setup)) => (setup, false),
    };
    let m = &setup.manifest;
    let card_line = if m.card.is_empty() {
        "not added".to_string()
    } else {
        format!(
            "{} files, {}",
            m.card.len(),
            mib(m.card.iter().map(|f| f.len).sum())
        )
    };
    let facts = [
        // The full path does not fit the card; Finish names it in full.
        fact(
            p,
            "whole-folder",
            "Folder",
            &format!(
                "setups/{}",
                setup
                    .dir
                    .file_name()
                    .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
            ),
        ),
        fact(p, "whole-flash", "Flash", &format!("device {}", m.mac)),
        fact(p, "whole-card", "SD card", &card_line),
        fact(
            p,
            "whole-settings",
            "Settings",
            if m.settings.is_some() {
                "included"
            } else {
                "not added"
            },
        ),
    ];
    let close = button(
        p,
        "whole-close",
        if building { "Finish" } else { "Close" },
        Kind::Plain,
        idle,
        |s: &mut State, _| {
            if let Some(Whole::Building(setup)) = s.whole.take() {
                s.notice = Some(Notice::Ok(format!(
                    "Setup backup saved: {}",
                    setup.dir.display()
                )));
            }
        },
    );
    let (hint, actions) = if building {
        (
            "Flash saved. Now add the card (reader in USB Drive mode, then choose the SD card) and the settings (CrossInk over Wi-Fi). You can add either later or leave it out.",
            row()
                .key("whole-actions")
                .gap(space::S2)
                .child(button(
                    p,
                    "whole-add-card",
                    "Add SD card",
                    Kind::Primary,
                    idle && s.card.is_some(),
                    |s: &mut State, _| s.add_card_to_setup(),
                ))
                .child(button(
                    p,
                    "whole-add-settings",
                    "Add settings",
                    Kind::Primary,
                    idle && s.web.is_some(),
                    |s: &mut State, _| s.add_settings_to_setup(),
                ))
                .child(close),
        )
    } else {
        (
            "Restore in this order. Each step asks first. 1: cable connected, chip info read. 2: reader in USB Drive mode, SD card chosen. 3: CrossInk over Wi-Fi, connected.",
            row()
                .key("whole-actions")
                .gap(space::S2)
                .child(button(
                    p,
                    "whole-restore-flash",
                    "1. Flash…",
                    Kind::Plain,
                    idle && s.port().is_some(),
                    |s: &mut State, _| s.restore_setup_flash(),
                ))
                .child(button(
                    p,
                    "whole-restore-card",
                    "2. SD card…",
                    Kind::Plain,
                    idle && s.card.is_some() && !m.card.is_empty(),
                    |s: &mut State, _| s.plan_setup_card(),
                ))
                .child(button(
                    p,
                    "whole-restore-settings",
                    "3. Settings…",
                    Kind::Plain,
                    idle && s.web.is_some() && m.settings.is_some(),
                    |s: &mut State, _| s.restore_setup_settings(),
                ))
                .child(close),
        )
    };
    card.children(facts)
        .child(
            text(hint)
                .key("whole-hint")
                .w_full()
                .wrap()
                .font(type_::LABEL)
                .color(p.t.text_secondary),
        )
        .child(actions)
}

pub(crate) fn card_restore_sheet(s: &State, plan: &CardPlan, p: Paint) -> El {
    let from = match &s.whole {
        Some(Whole::Restoring(setup)) => setup.dir.display().to_string(),
        _ => "the setup backup".into(),
    };
    let to = s
        .card
        .as_ref()
        .map_or_else(|| "no card".to_string(), |c| c.display().to_string());
    let replaces = match plan.replaces.len() {
        0 => String::new(),
        n => {
            let shown: Vec<&str> = plan.replaces.iter().take(5).map(String::as_str).collect();
            let more = if n > 5 {
                format!(" and {} more", n - 5)
            } else {
                String::new()
            };
            format!(
                "\n\nThis replaces {n} file(s) already on the card: {}{more}.",
                shown.join(", ")
            )
        }
    };
    let body = format!(
        "This copies {} file(s) ({}) from {from} to {to}: fonts, dictionaries and sleep images, in their folders.{replaces}\n\nFiles on the card that the backup does not hold stay. Each file is read back and checked. Then eject the drive and restart the reader.",
        plan.files,
        mib(plan.bytes)
    );
    let confirm = button(
        p,
        "confirm-card-restore",
        "Copy to card",
        Kind::Primary,
        true,
        |s: &mut State, _| s.card_restore_confirmed(),
    );
    sheet(
        p,
        "Copy the setup to the SD card?",
        body,
        None,
        confirm,
        |s| s.card_restore = None,
    )
}
