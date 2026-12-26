//! The window: ports, device info, backup, restore, firmware install, the SD card, CrossInk's
//! Wi-Fi networks and settings, and the confirmation sheets that every write goes through.

use rune::tok::{self, Theme, radius, space, type_};
use rune::{Color, Cx, El, ScrollSpec, col, el, row, text, text_input};
use xteink_core::backup::{Backup, Safety};
use xteink_core::catalog::Collection;
use xteink_core::device::{DeviceInfo, Model, Step};
use xteink_core::firmware::Firmware;
use xteink_core::ports::Port;
use xteink_core::reading_sync;
use xteink_core::sdcard::Target;
use xteink_core::setup::{Channel, Choice};
use xteink_core::web::{self, Plan, SettingsBackup};

use crate::{Found, Notice, State, WifiChange, guided};

#[derive(Clone, Copy)]
pub(crate) struct Paint {
    pub t: Theme,
    pub accent: Color,
    pub good: Color,
    pub danger: Color,
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = cx.system_dark();
    let p = Paint {
        t: tok::theme(dark),
        accent: tok::accent(0, dark),
        good: tok::accent(4, dark),
        danger: tok::accent(2, dark),
    };
    let header = row()
        .key("header")
        .w_full()
        .justify_between()
        .center_y()
        // The title gives way, so the header buttons always fit the window.
        .child(
            col()
                .grow(1.0)
                .shrink()
                .gap(space::S1)
                .child(
                    text("XTEINK X4")
                        .font(rune::tok::TextStyle::new(18.0, 600.0))
                        .color(p.t.text),
                )
                .child(
                    text("Backup, restore and firmware install for CrossInk and CrossPoint")
                        .w_full()
                        .wrap()
                        .font(type_::BODY)
                        .color(p.t.text_secondary),
                ),
        )
        .child(
            row()
                .gap(space::S2)
                .child(button(
                    p,
                    "check-update",
                    "Check for updates",
                    Kind::Plain,
                    true,
                    |s: &mut State, _| s.check_for_updates(true),
                ))
                .child(button(
                    p,
                    "rescan",
                    "Rescan",
                    Kind::Plain,
                    s.busy.is_none(),
                    |s: &mut State, _| s.rescan(),
                )),
        );

    // The cards scroll; the header and the job status stay in view.
    let cards = col()
        .key("cards")
        .w_full()
        .grow(1.0)
        .shrink()
        .gap(space::S3)
        .scroll(ScrollSpec::default())
        .child(guided::guided_card(s, p))
        .child(ports_card(s, p))
        .child(device_card(s, p))
        .child(firmware_card(s, p))
        .child(sd_card(s, p))
        .child(wifi_card(s, p))
        .child(guided::whole_card(s, p));
    col()
        .key("root")
        .w_full()
        .h_full()
        .padding(space::S6)
        .gap(space::S3)
        .fill(p.t.bg)
        .child(header)
        .children(update_banner(s, p))
        .children(stock_banner(s, p))
        .child(cards)
        .children(status(s, p))
        .children(
            s.backups
                .as_ref()
                .map(|list| backups_sheet(s, list.as_deref(), p)),
        )
        .children(s.confirm.as_ref().map(|chosen| confirm_sheet(s, chosen, p)))
        .children(s.install.as_ref().map(|chosen| install_sheet(s, chosen, p)))
        .children(
            s.stock_mismatch
                .as_ref()
                .map(|(chosen, mismatch)| mismatch_sheet(chosen, mismatch, p)),
        )
        .children(
            s.repartition
                .as_ref()
                .map(|chosen| repartition_sheet(s, chosen, p)),
        )
        .children(
            s.full_flash
                .as_ref()
                .map(|chosen| full_flash_sheet(s, chosen, p)),
        )
        .children(s.catalog.as_ref().map(|open| catalog_sheet(s, open, p)))
        .children(s.fonts.as_ref().map(|open| fonts_sheet(s, open, p)))
        .children((!s.sd_install.is_empty()).then(|| sd_sheet(s, &s.sd_install, p)))
        .children(
            s.settings_restore
                .as_ref()
                .map(|(backup, plan)| settings_sheet(s, backup, plan, p)),
        )
        .children(
            s.wifi_change
                .as_ref()
                .map(|change| wifi_sheet(s, change, p)),
        )
        .children(
            s.card_restore
                .as_ref()
                .map(|plan| guided::card_restore_sheet(s, plan, p)),
        )
        .children(
            s.sync_plan
                .as_ref()
                .map(|plan| guided::reading_sync_sheet(s, plan, p)),
        )
        .children(s.confirm_no_backup.then(|| no_backup_sheet(p)))
}

/// A newer release of the app. Installing waits for a running reader job, and the app restarts
/// only when the user asks.
fn update_banner(s: &State, p: Paint) -> Option<El> {
    let found = s.update.as_ref()?;
    let idle = s.busy.is_none();
    let (line, action) = if s.updated {
        (
            format!(
                "XTEINK Desktop {} is installed. Restart to use it.",
                found.version
            ),
            button(
                p,
                "restart",
                "Restart",
                Kind::Primary,
                idle,
                |_: &mut State, tx| tx.relaunch(),
            ),
        )
    } else {
        (
            format!(
                "XTEINK Desktop {} is available. You have {}.",
                found.version,
                crate::VERSION
            ),
            button(
                p,
                "install-update",
                "Install update",
                Kind::Primary,
                idle,
                |s: &mut State, _| s.install_update(),
            ),
        )
    };
    let notes = button(
        p,
        "release-notes",
        "What's new",
        Kind::Plain,
        true,
        |s: &mut State, tx| {
            if let Some(found) = &s.update {
                let _ = tx.open_url(&found.page);
            }
        },
    );
    Some(banner(p, "update", line).child(notes).child(action))
}

/// XTEINK's server offers another stock version for the selected model than this app knows.
fn stock_banner(s: &State, p: Paint) -> Option<El> {
    let (release, known) = s
        .stock_news
        .as_ref()
        .filter(|(r, _)| Some(r.model) == s.model)?;
    Some(banner(
        p,
        "stock-news",
        format!(
            "XTEINK published stock firmware {} for the {}. This app knows {known}, so it is not tested with the new version yet.",
            release.version,
            release.model.name()
        ),
    ))
}

fn banner(p: Paint, key: &'static str, line: String) -> El {
    row()
        .key(key)
        .role("status")
        .w_full()
        .gap(space::S2)
        .center_y()
        .padding(space::S3)
        .radius(radius::LG)
        .fill(p.t.card)
        .border(1.0, p.accent)
        .child(
            text(line)
                .grow(1.0)
                .shrink()
                .wrap()
                .font(type_::BODY)
                .color(p.t.text),
        )
}

/// CrossInk's web API over Wi-Fi. The reader must show File Transfer, on the same network as
/// this computer or with this computer joined to the reader's hotspot.
fn wifi_card(s: &State, p: Paint) -> El {
    let idle = s.busy.is_none();
    let connected = s.web.is_some() && idle;
    let address = row()
        .key("web-address")
        .w_full()
        .gap(space::S2)
        .center_y()
        .child(
            field(p, &s.host, "host", "Reader address")
                .on_edit(|s: &mut State| &mut s.host)
                .on_submit(|s: &mut State, _| s.connect_web()),
        )
        .child(button(
            p,
            "web-connect",
            "Connect",
            Kind::Plain,
            idle,
            |s: &mut State, _| s.connect_web(),
        ));
    let mut body = vec![address];
    match &s.web {
        None => body.push(text("On the reader, open File Transfer and join Wi-Fi or start its hotspot. Then type the address it shows, or keep crosspoint.local, and Connect.")
            .key("web-hint").w_full().wrap().font(type_::BODY).color(p.t.text_secondary)),
        Some(crate::Connected { status, networks, .. }) => {
            let mode = if status.mode == "AP" { "its own hotspot" } else { "joined Wi-Fi" };
            // Two short lines: a long version string and an IP do not fit one mono line.
            body.push(fact(p, "web-status", "Reader", &format!("CrossInk {} ({})", status.version, status.device)));
            body.push(fact(p, "web-ip", "Address", &format!("{}, {mode}", status.ip)));
            body.extend(networks.iter().map(|net| {
                let (index, ssid) = (net.index, net.ssid.clone());
                let tag = if net.is_last_connected { " · last used" } else { "" };
                row().key(format!("net-{index}")).w_full().gap(space::S3).center_y()
                    .child(text(net.ssid.clone()).font(type_::BODY).color(p.t.text))
                    .child(text(format!("{}{tag}", if net.has_password { "password saved" } else { "open" })).font(type_::LABEL).color(p.t.text_secondary))
                    .child(el().grow(1.0))
                    .child(el().key(format!("net-delete-{index}")).role("button").label(format!("Remove {ssid}")).focusable(idle)
                        .h(26.0).px(space::S2).center().radius(radius::MD).fill(p.t.control_track).hover(p.t.hover)
                        .on_press(move |s: &mut State| if s.busy.is_none() {
                            s.wifi_change = Some(WifiChange::Delete { ssid: ssid.clone(), index });
                        })
                        .child(text("Remove…").font(type_::LABEL).color(p.t.text).a11y_hidden()))
            }));
        }
    }
    let add = row()
        .key("wifi-form")
        .w_full()
        .gap(space::S2)
        .center_y()
        .child(field(p, &s.ssid, "ssid", "Network name").on_edit(|s: &mut State| &mut s.ssid))
        .child(
            field(p, &s.password, "password", "Password").on_edit(|s: &mut State| &mut s.password),
        )
        .child(button(
            p,
            "wifi-save",
            "Save network…",
            Kind::Plain,
            connected,
            |s: &mut State, _| s.ask_save_network(),
        ));
    let settings = row()
        .key("settings-actions")
        .gap(space::S2)
        .child(button(
            p,
            "settings-backup",
            "Back up settings",
            Kind::Primary,
            connected,
            |s: &mut State, _| s.back_up_settings(),
        ))
        .child(button(
            p,
            "settings-restore",
            "Restore settings…",
            Kind::Plain,
            connected,
            |s: &mut State, tx| {
                s.guided = None;
                s.choose_settings_restore(tx)
            },
        ));
    // One form on screen at a time: two copies would share keys and confuse the reader of the
    // window. The guided step shows it while that step is the one to do.
    let ready = Some(xteink_core::setup::Step::ReadingSync);
    let in_guided = s
        .flow
        .as_ref()
        .filter(|f| f.current() == ready)
        .and_then(|f| {
            f.choice
                .steps()
                .iter()
                .position(|&step| Some(step) == ready)
        });
    let sync = if let Some(index) = in_guided {
        text(format!(
            "To set BookOrbit, use step {} of the guided setup above.",
            index + 1
        ))
        .key("sync-in-guided")
        .w_full()
        .wrap()
        .font(type_::LABEL)
        .color(p.t.text_secondary)
    } else {
        guided::reading_sync_form(s, p, None)
    };
    card(p, "wifi", "Wi-Fi and settings (CrossInk)")
        .children(body)
        .child(add)
        .child(settings)
        .child(
            text("BookOrbit catalog and progress sync")
                .key("sync-title")
                .font(type_::LABEL)
                .color(p.t.text_secondary),
        )
        .child(sync)
}

fn settings_sheet(s: &State, backup: &SettingsBackup, plan: &Plan, p: Paint) -> El {
    let names: Vec<String> = plan
        .changes
        .keys()
        .map(|key| {
            backup
                .settings
                .iter()
                .find(|x| &x.key == key)
                .map_or(key.clone(), |x| x.name.clone())
        })
        .collect();
    let to = s.web.as_ref().map_or("the reader".to_string(), |c| {
        format!("CrossInk {} at {}", c.status.version, c.host)
    });
    let skipped = if plan.skipped.is_empty() {
        String::new()
    } else {
        format!("\n\nNot restored:\n• {}", plan.skipped.join("\n• "))
    };
    let body = format!(
        "This writes {} setting(s) from the backup of CrossInk {} ({} settings) to {to}:\n\n{}{skipped}\n\nThe reader saves them at once. Wi-Fi networks are not changed: the backup holds their names only.",
        plan.changes.len(),
        backup.status.version,
        backup.settings.len(),
        if names.is_empty() {
            "Nothing differs.".to_string()
        } else {
            names.join(", ")
        }
    );
    let refusal = match s
        .web
        .as_ref()
        .map(|c| web::check_restore_target(backup, &c.status))
    {
        Some(Err(e)) => Some(e.to_string()),
        _ if plan.changes.is_empty() => Some("The reader already has these settings.".to_string()),
        _ => None,
    };
    let confirm = button(
        p,
        "confirm-settings",
        "Write settings",
        Kind::Primary,
        true,
        |s: &mut State, _| s.settings_restore_confirmed(),
    );
    sheet(
        p,
        "Restore the reader's settings?",
        body,
        refusal,
        confirm,
        |s| s.settings_restore = None,
    )
}

fn wifi_sheet(s: &State, change: &WifiChange, p: Paint) -> El {
    let to = s
        .web
        .as_ref()
        .map_or("the reader".to_string(), |c| c.host.clone());
    let (title, body, label) = match change {
        WifiChange::Save {
            ssid,
            password,
            index,
        } => {
            let what = if index.is_some() {
                "updates the saved network"
            } else {
                "adds the network"
            };
            let secret = match password {
                None => "It keeps the saved password.",
                Some(p) if p.is_empty() => "It saves it as an open network, with no password.",
                Some(_) => "It saves the password you typed. The reader never sends it back.",
            };
            (
                "Save this Wi-Fi network on the reader?",
                format!("This {what} \"{ssid}\" on the reader at {to}. {secret}"),
                "Save network",
            )
        }
        WifiChange::Delete { ssid, .. } => (
            "Remove this Wi-Fi network from the reader?",
            format!(
                "This removes \"{ssid}\" and its password from the reader at {to}. If the reader is on this network now, it stays connected until it restarts."
            ),
            "Remove network",
        ),
    };
    let confirm = button(
        p,
        "confirm-wifi",
        label,
        Kind::Danger,
        true,
        |s: &mut State, _| s.wifi_change_confirmed(),
    );
    sheet(p, title, body, None, confirm, |s| s.wifi_change = None)
}

fn sd_card(s: &State, p: Paint) -> El {
    use xteink_core::sdcard::Kind as Sd;
    let line = match &s.card {
        Some(card) => fact(p, "card-path", "SD card", &card.display().to_string()),
        None => text("Connect the reader in USB mode (CrossInk: File Transfer > USB Drive; stock: USB Mode), or put its SD card in a card reader. Then choose the drive.")
            .key("card-hint").w_full().wrap().font(type_::BODY).color(p.t.text_secondary),
    };
    let ready = s.card.is_some() && s.card_target.is_some() && s.busy.is_none();
    let stock = s.card_target == Some(Target::Stock);
    let choices = Target::ALL.map(|target| {
        let on = s.card_target == Some(target);
        el().key(format!("target-{}", target.name()))
            .role("radio")
            .label(target.name())
            .checked(on)
            .focusable(s.card.is_some() && s.busy.is_none())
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
                if s.card.is_some() && s.busy.is_none() {
                    s.card_target = Some(target)
                }
            })
            .child(
                text(target.name())
                    .font(type_::LABEL)
                    .color(if on { p.t.text } else { p.t.text_secondary })
                    .a11y_hidden(),
            )
    });
    let firmware = row()
        .key("card-target")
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
                .label("Firmware on the reader")
                .gap(space::S2)
                .children(choices),
        );
    // Fonts depend on the model, and the card is often mounted with no serial port to read it.
    let models = [Model::X4, Model::X4Classic, Model::X4Pro].map(|model| {
        let on = s.card_model == Some(model);
        el().key(format!("card-model-{}", model.name()))
            .role("radio")
            .label(model.name())
            .checked(on)
            .focusable(s.busy.is_none())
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
                    s.card_model = Some(model)
                }
            })
            .child(
                text(model.name())
                    .font(type_::LABEL)
                    .color(if on { p.t.text } else { p.t.text_secondary })
                    .a11y_hidden(),
            )
    });
    let model_row = row()
        .key("card-model")
        .w_full()
        .gap(space::S3)
        .center_y()
        .child(
            text("Model")
                .w(90.0)
                .font(type_::LABEL)
                .color(p.t.text_secondary),
        )
        .child(
            row()
                .role("radiogroup")
                .label("Reader model, for fonts")
                .gap(space::S2)
                .children(models),
        );
    let target_hint = match s.card_target {
        _ if s.card.is_none() => None,
        None => Some((
            "The card has folders from both firmwares, or from neither. Choose the firmware the reader runs now.",
            p.t.text,
        )),
        Some(Target::Stock) => Some((
            "Stock reads .ttf/.otf fonts from fonts/, StarDict ZIPs from dictionaries/ and wallpapers from wallpaper/.",
            p.t.text_secondary,
        )),
        Some(Target::CrossInk) => None,
    };
    let actions = row()
        .key("sd-actions")
        .gap(space::S2)
        .child(button(
            p,
            "choose-card",
            "Choose SD card…",
            Kind::Plain,
            s.busy.is_none(),
            |s: &mut State, tx| s.choose_card(tx),
        ))
        .child(button(
            p,
            "add-font",
            "Add font…",
            Kind::Plain,
            ready,
            |s: &mut State, tx| {
                s.guided = None;
                s.choose_sd_source(Sd::Font, tx)
            },
        ))
        .child(button(
            p,
            "add-dictionary",
            "Add dictionary…",
            Kind::Plain,
            ready,
            |s: &mut State, tx| {
                s.guided = None;
                s.choose_sd_source(Sd::Dictionary, tx)
            },
        ))
        .child(button(
            p,
            "add-sleep",
            "Add sleep image…",
            Kind::Plain,
            ready,
            |s: &mut State, tx| {
                s.guided = None;
                s.choose_sd_source(Sd::SleepImage, tx)
            },
        ));
    let inky = row()
        .key("sd-inky")
        .gap(space::S2)
        .center_y()
        .child(button(
            p,
            "inky-catalog",
            "Download from Inky…",
            Kind::Plain,
            ready && !stock,
            |s: &mut State, _| {
                s.guided = None;
                s.open_catalog(Collection::ReaderFonts)
            },
        ))
        .child(
            text(if stock {
                "Inky's packages are CrossInk formats, not for stock"
            } else {
                "Fonts and dictionaries from CrossInk's Inky site"
            })
            .font(type_::LABEL)
            .color(p.t.text_secondary),
        );
    let ebook = row()
        .key("sd-ebook-fonts")
        .gap(space::S2)
        .center_y()
        .child(button(
            p,
            "ebook-fonts",
            "Download from ebook-fonts…",
            Kind::Plain,
            // Stock refuses the fonts on the X4, so the download would be wasted.
            ready && (!stock || matches!(s.card_model, Some(Model::X4Classic | Model::X4Pro))),
            |s: &mut State, _| {
                s.guided = None;
                s.open_fonts()
            },
        ))
        .child(
            text(if stock {
                "NV .ttf fonts, for the X4 Classic and X4 Pro"
            } else {
                "Nico Verbruggen's e-reader fonts (OFL) from GitHub"
            })
            .font(type_::LABEL)
            .color(p.t.text_secondary),
        );
    card(p, "sd", "SD card: fonts, dictionaries, sleep images")
        .child(line)
        .children(s.card.is_some().then_some(firmware))
        .children(s.card.is_some().then_some(model_row))
        .children(target_hint.map(|(hint, color)| {
            text(hint)
                .key("target-hint")
                .w_full()
                .wrap()
                .font(type_::LABEL)
                .color(color)
        }))
        .child(actions)
        .child(inky)
        .child(ebook)
}

/// Inky's packages in three tabs. A click downloads to a temporary folder; the copy sheet
/// that follows is the only way onto the card.
fn catalog_sheet(s: &State, open: &crate::Catalog, p: Paint) -> El {
    let tabs = Collection::ALL.map(|c| {
        let on = open.collection == c;
        el().key(format!("tab-{}", c.name()))
            .role("tab")
            .label(c.name())
            .checked(on)
            .focusable(s.busy.is_none())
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
                    s.open_catalog(c)
                }
            })
            .child(
                text(c.name())
                    .font(type_::LABEL)
                    .color(if on { p.t.text } else { p.t.text_secondary })
                    .a11y_hidden(),
            )
    });
    let rows: Vec<El> = match &open.packages {
        None => vec![
            text("Loading…")
                .key("catalog-loading")
                .font(type_::BODY)
                .color(p.t.text_secondary),
        ],
        Some(Err(why)) => vec![
            text(why.clone())
                .key("catalog-error")
                .w_full()
                .wrap()
                .font(type_::BODY)
                .color(p.danger),
        ],
        Some(Ok(packages)) => packages
            .iter()
            .enumerate()
            .map(|(i, pkg)| {
                col()
                    .key(format!("pkg-{i}"))
                    .role("button")
                    .label(pkg.name().to_string())
                    .focusable(true)
                    .w_full()
                    .padding(space::S2)
                    .gap(space::S1)
                    .radius(radius::MD)
                    .fill(p.t.control_track)
                    .hover(p.t.hover)
                    .press(p.t.press)
                    .on_press(move |s: &mut State| s.download(i))
                    .child(
                        row()
                            .w_full()
                            .gap(space::S3)
                            .child(
                                text(pkg.name().to_string())
                                    .font(type_::BODY)
                                    .color(p.t.text),
                            )
                            .child(el().grow(1.0))
                            .child(
                                text(mib(pkg.size))
                                    .font(type_::LABEL)
                                    .color(p.t.text_secondary),
                            ),
                    )
                    .children(pkg.description.clone().map(|d| {
                        text(d)
                            .w_full()
                            .wrap()
                            .font(type_::LABEL)
                            .color(p.t.text_secondary)
                    }))
            })
            .collect(),
    };
    let note = match open.collection {
        Collection::ReaderFonts => ".cpfont packs, sizes 8 to 20. They work on every model.",
        Collection::DictionaryFonts => {
            "Reader fonts plus IPA symbols, for pronunciations. They share the reader fonts' names, so one replaces the other. Choose it as Dictionary Font in the reader's settings."
        }
        Collection::Dictionaries => "Prepared StarDict dictionaries, ready for word lookup.",
    };
    let cancel = |s: &mut State| s.catalog = None;
    el().key("backdrop").absolute(0.0, 0.0).w_full().h_full().center().fill(Color::BLACK.alpha(0.4))
        .child(col().key("catalog").role("dialog").label("Inky catalog").modal(true, cancel)
            .w(480.0).h(640.0).padding(space::S6).gap(space::S3).fill(p.t.card).radius(radius::LG).border(1.0, p.t.card_border)
            .child(text("Download from Inky").font(type_::TITLE).color(p.t.text))
            .child(row().role("tablist").label("Collection").gap(space::S2).children(tabs))
            .child(text(note).w_full().wrap().font(type_::BODY).color(p.t.text_secondary))
            .child(col().key("packages").w_full().grow(1.0).gap(space::S2).scroll(ScrollSpec::default()).children(rows))
            .child(text("Choose a package. It downloads to a temporary folder; the copy to the card asks first.")
                .w_full().wrap().font(type_::LABEL).color(p.t.text_secondary))
            .child(row().w_full().justify_end()
                .child(el().key("catalog-close").role("button").label("Close").focusable(true).h(30.0).px(space::S3).center()
                    .radius(radius::MD).fill(p.t.control_track).hover(p.t.hover).press(p.t.press).on_press(cancel)
                    .child(text("Close").font(type_::LABEL).color(p.t.text).a11y_hidden()))))
}

/// The families of the latest ebook-fonts release, in Core and Extra tabs, with a checkbox each.
/// Download fills a temporary folder; the copy sheet that follows is the only way onto the card.
fn fonts_sheet(s: &State, open: &crate::FontSheet, p: Paint) -> El {
    use xteink_core::ebook_fonts::Collection as Set;
    let release = s.fonts_release.as_ref();
    let tabs = Set::ALL.map(|c| {
        let on = open.tab == c;
        let count = release.map_or(0, |r| {
            r.families.iter().filter(|f| f.collection == c).count()
        });
        let label = if count == 0 {
            c.name().to_string()
        } else {
            format!("{} ({count})", c.name())
        };
        el().key(format!("fonts-tab-{}", c.name()))
            .role("tab")
            .label(label.clone())
            .checked(on)
            .focusable(true)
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
                if let Some(sheet) = &mut s.fonts {
                    sheet.tab = c
                }
            })
            .child(
                text(label)
                    .font(type_::LABEL)
                    .color(if on { p.t.text } else { p.t.text_secondary })
                    .a11y_hidden(),
            )
    });
    let rows: Vec<El> = match (release, &open.error) {
        (_, Some(why)) => vec![
            text(why.clone())
                .key("fonts-error")
                .w_full()
                .wrap()
                .font(type_::BODY)
                .color(p.danger),
        ],
        (None, None) => vec![
            text("Loading…")
                .key("fonts-loading")
                .font(type_::BODY)
                .color(p.t.text_secondary),
        ],
        (Some(release), None) => release
            .families
            .iter()
            .filter(|f| f.collection == open.tab)
            .map(|family| {
                let on = open.picked.contains(&family.name);
                let name = family.name.clone();
                row()
                    .key(format!("font-{name}"))
                    .role("checkbox")
                    .label(name.clone())
                    .checked(on)
                    .focusable(true)
                    .w_full()
                    .h(34.0)
                    .px(space::S2)
                    .gap(space::S2)
                    .center_y()
                    .radius(radius::MD)
                    .fill(if on {
                        p.accent.alpha(0.16)
                    } else {
                        p.t.control_track
                    })
                    .hover(p.t.hover)
                    .press(p.t.press)
                    .on_press(move |s: &mut State| s.toggle_font(&name))
                    .child(
                        el().w(16.0)
                            .h(16.0)
                            .center()
                            .radius(radius::SM)
                            .fill(if on { p.accent } else { p.t.card })
                            .border(1.0, if on { p.accent } else { p.t.card_border })
                            .children(on.then(|| {
                                text("✓")
                                    .font(type_::LABEL)
                                    .color(Color::WHITE)
                                    .a11y_hidden()
                            })),
                    )
                    .child(
                        text(family.name.clone())
                            .font(type_::BODY)
                            .color(p.t.text)
                            .a11y_hidden(),
                    )
            })
            .collect(),
    };
    let set = match s.card_target {
        Some(Target::Stock) => {
            "The NV TrueType files, for stock firmware on the X4 Classic and X4 Pro. They go side by side into fonts/ on the card."
        }
        _ => {
            ".cpfont packs, sizes 12 to 18, from the release's CrossPoint set. They work on every model. Each family goes to .fonts/<family>."
        }
    };
    let about = match open.tab {
        Set::Core => {
            "Core: Nico's favourites, each with four complete styles and wide glyph coverage."
        }
        Set::Extra => "Extra: more fonts to try. A few have fewer than four styles.",
    };
    let footer = match (release, open.picked.len()) {
        (None, _) => {
            "Lists the latest release of github.com/nicoverbruggen/ebook-fonts.".to_string()
        }
        (Some(r), 0) => format!(
            "Release {} of github.com/nicoverbruggen/ebook-fonts, Open Font License. Choose families; they download to a temporary folder, and the copy to the card asks first.",
            r.tag
        ),
        (Some(r), n) => format!(
            "Release {} of github.com/nicoverbruggen/ebook-fonts, Open Font License. {n} selected; they download to a temporary folder, and the copy to the card asks first.",
            r.tag
        ),
    };
    let cancel = |s: &mut State| s.fonts = None;
    let download = button(
        p,
        "fonts-download",
        "Download selected",
        Kind::Primary,
        release.is_some() && !open.picked.is_empty() && s.busy.is_none(),
        |s: &mut State, _| s.download_fonts(),
    );
    el().key("backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(Color::BLACK.alpha(0.4))
        .child(
            col()
                .key("fonts")
                .role("dialog")
                .label("ebook-fonts")
                .modal(true, cancel)
                .w(480.0)
                .h(640.0)
                .padding(space::S6)
                .gap(space::S3)
                .fill(p.t.card)
                .radius(radius::LG)
                .border(1.0, p.t.card_border)
                .child(
                    text("Download from ebook-fonts")
                        .font(type_::TITLE)
                        .color(p.t.text),
                )
                .child(
                    text(set)
                        .w_full()
                        .wrap()
                        .font(type_::BODY)
                        .color(p.t.text_secondary),
                )
                .child(
                    row()
                        .role("tablist")
                        .label("Collection")
                        .gap(space::S2)
                        .children(tabs),
                )
                .child(
                    text(about)
                        .w_full()
                        .wrap()
                        .font(type_::LABEL)
                        .color(p.t.text_secondary),
                )
                .child(
                    col()
                        .key("families")
                        .w_full()
                        .grow(1.0)
                        .gap(space::S1)
                        .scroll(ScrollSpec::default())
                        .children(rows),
                )
                .child(
                    text(footer)
                        .w_full()
                        .wrap()
                        .font(type_::LABEL)
                        .color(p.t.text_secondary),
                )
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        .gap(space::S2)
                        .child(
                            el().key("fonts-close")
                                .role("button")
                                .label("Close")
                                .focusable(true)
                                .h(30.0)
                                .px(space::S3)
                                .center()
                                .radius(radius::MD)
                                .fill(p.t.control_track)
                                .hover(p.t.hover)
                                .press(p.t.press)
                                .on_press(cancel)
                                .child(
                                    text("Close")
                                        .font(type_::LABEL)
                                        .color(p.t.text)
                                        .a11y_hidden(),
                                ),
                        )
                        .child(download),
                ),
        )
}

/// The confirmation for one install, or for several font families picked from ebook-fonts.
fn sd_sheet(s: &State, plans: &[xteink_core::sdcard::Install], p: Paint) -> El {
    use xteink_core::sdcard::Kind as Sd;
    let plan = &plans[0];
    let card = s
        .card
        .as_ref()
        .map_or_else(|| "no card".to_string(), |c| c.display().to_string());
    let stock = plan.target == Target::Stock;
    let what = match (plan.kind, stock) {
        (Sd::Font, _) => "font family",
        (Sd::Dictionary, false) => "dictionary",
        (Sd::Dictionary, true) => "StarDict dictionary ZIP, unchanged,",
        (Sd::SleepImage, false) => "sleep image (480×800 grayscale BMP)",
        (Sd::SleepImage, true) => "wallpaper (480×800 grayscale 24-bit BMP)",
    };
    // Stock's steps are its own on-screen text in Licorice 20261124.
    let after = match (plan.kind, stock) {
        (Sd::Font, false) => "Then choose it in Settings > Reader > Font Options > Font Family.",
        (Sd::Dictionary, false) => "Then choose it in Settings > Reader > Dictionary.",
        (Sd::SleepImage, false) => {
            "Then set Settings > Display > Sleep Screen > Wallpaper to Custom."
        }
        (Sd::Font, true) => {
            "Then eject the drive, exit USB mode, and choose the font in the reader's font settings."
        }
        (Sd::Dictionary, true) => {
            "Then eject the drive and exit USB mode. In the reader's dictionary settings, open Current dictionary, tap the ZIP and wait for the import. Turn on lookup there."
        }
        (Sd::SleepImage, true) => {
            "Then eject the drive, exit USB mode, open the reader's wallpapers and tap the picture to use it as the lock screen."
        }
    };
    let files = |n: usize| {
        if n == 1 {
            "1 file".to_string()
        } else {
            format!("{n} files")
        }
    };
    let body = if let [plan] = plans {
        let names: Vec<&str> = plan.files.iter().map(|(name, _)| name.as_str()).collect();
        let replaces = match &plan.replaces {
            None => String::new(),
            Some(old) if !plan.owns_folder() => format!("\n\nThis replaces {old}."),
            Some(old) => format!(
                "\n\nThis replaces {old}. Its files that the new set does not have are deleted."
            ),
        };
        format!(
            "This copies the {what} {} ({}, {}) to {}/{} on the card.\n\n{}{replaces}\n\nEach file is read back and checked. {after}",
            plan.name,
            files(names.len()),
            mib(plan.bytes()),
            card,
            plan.dest.display(),
            names.join(", ")
        )
    } else {
        let lines: Vec<String> = plans
            .iter()
            .map(|plan| {
                let replaces = match &plan.replaces {
                    None => String::new(),
                    Some(old) if !plan.owns_folder() => format!(" Replaces {old}."),
                    Some(old) => format!(
                        " Replaces {old}; its files that the new set does not have are deleted."
                    ),
                };
                format!(
                    "• {} → {} ({}, {}).{replaces}",
                    plan.name,
                    plan.dest.display(),
                    files(plan.files.len()),
                    mib(plan.bytes())
                )
            })
            .collect();
        format!(
            "This copies {} font families to {card}:\n\n{}\n\nEach file is read back and checked. {after}",
            plans.len(),
            lines.join("\n")
        )
    };
    let copy = button(
        p,
        "confirm-copy",
        "Copy to card",
        Kind::Primary,
        true,
        |s: &mut State, _| s.sd_install_confirmed(),
    );
    sheet(p, "Copy to the reader's SD card?", body, None, copy, |s| {
        s.sd_install.clear()
    })
}

fn ports_card(s: &State, p: Paint) -> El {
    let rows: Vec<El> = if s.ports.is_empty() {
        vec![
            text(
                "No USB serial ports. Connect the reader with a data cable, wake it, then Rescan.",
            )
            .key("no-ports")
            .w_full()
            .wrap()
            .font(type_::BODY)
            .color(p.t.text_secondary),
        ]
    } else {
        s.ports
            .iter()
            .enumerate()
            .map(|(i, port)| port_row(p, i, port, s.selected == Some(i)))
            .collect()
    };
    card(p, "ports", "Serial ports").children(rows)
}

fn port_row(p: Paint, index: usize, port: &Port, selected: bool) -> El {
    let product = port.usb.product.clone().unwrap_or_default();
    let tag = if port.is_reader() {
        "Espressif USB-Serial/JTAG"
    } else {
        "other USB device"
    };
    row()
        .key(format!("port-{index}"))
        .role("radio")
        .label(port.name.clone())
        .checked(selected)
        .focusable(true)
        .w_full()
        .px(space::S3)
        .h(40.0)
        .gap(space::S3)
        .center_y()
        .radius(radius::MD)
        .fill(if selected {
            p.accent.alpha(0.16)
        } else {
            p.t.control_track
        })
        .hover(p.t.hover)
        .on_press(move |s: &mut State| s.select(index))
        // The port name is what the user picks by, so the USB description gives up width first.
        .child(
            text(port.name.clone())
                .font(type_::BODY.mono())
                .color(p.t.text),
        )
        .child(el().grow(1.0))
        .child(
            text(format!("{} · {tag} {product}", port.usb_id()))
                .font(type_::LABEL)
                .shrink()
                .truncate()
                .color(if port.is_reader() {
                    p.good
                } else {
                    p.t.text_secondary
                }),
        )
}

fn device_card(s: &State, p: Paint) -> El {
    let ready = s.port().is_some() && s.busy.is_none();
    let body: Vec<El> = match &s.device {
        None => vec![text("Read chip info to identify the device. Connecting restarts the reader into download mode; it boots normally afterwards.")
            .key("device-hint").w_full().wrap().font(type_::BODY).color(p.t.text_secondary)],
        Some(info) => device_facts(s, info, p),
    };
    // The backup's own name comes from its firmware and date; the label is for anything else.
    let label = row()
        .key("backup-label-row")
        .w_full()
        .gap(space::S3)
        .center_y()
        .child(
            text("Label")
                .w(90.0)
                .font(type_::LABEL)
                .color(p.t.text_secondary),
        )
        .child(
            text_input(&s.backup_label, type_::BODY)
                .key("backup-label")
                .label("Backup label (optional)")
                .single_line()
                .placeholder("Optional, such as before the RC-3 test", p.t.text_secondary)
                .color(p.t.text)
                .grow(1.0)
                .h(28.0)
                .px(space::S2)
                .radius(radius::MD)
                .fill(p.t.control_track)
                .on_edit(|s: &mut State| &mut s.backup_label),
        );
    // Firmware installs are in the Firmware card; the restore stays with the backup it reads.
    // The list needs no port, so the user can look at the backups before connecting.
    let actions = row()
        .key("device-actions")
        .gap(space::S2)
        .child(button(
            p,
            "read-info",
            "Read chip info",
            Kind::Plain,
            ready,
            |s: &mut State, _| s.read_info(),
        ))
        .child(button(
            p,
            "backup",
            "Back up full flash",
            Kind::Primary,
            ready,
            |s: &mut State, _| {
                s.guided = None;
                s.back_up()
            },
        ))
        .child(button(
            p,
            "restore",
            "Restore from backup…",
            Kind::Plain,
            s.busy.is_none(),
            |s: &mut State, _| s.open_backups(),
        ));
    card(p, "device", "Device")
        .children(body)
        .child(label)
        .child(actions)
}

/// Pick a firmware and channel, see its version, then download and install it. Every install
/// still goes through the install sheet, which checks the backup or the user's choice to go
/// without one.
fn firmware_card(s: &State, p: Paint) -> El {
    let idle = s.busy.is_none();
    let blocker = install_blocker(s);
    let ready = idle && blocker.is_none();
    let models = [Model::X4, Model::X4Classic, Model::X4Pro].map(|model| {
        chip(
            p,
            format!("fw-model-{}", model.name()),
            model.name(),
            s.model == Some(model),
            move |s: &mut State| s.choose_model(model),
        )
    });
    let choices = Choice::ALL.map(|choice| {
        chip(
            p,
            format!("fw-{}", choice.name()),
            choice.name(),
            s.pick == choice,
            move |s: &mut State| {
                if s.busy.is_none() && s.pick != choice {
                    s.pick = choice;
                    s.found = None;
                }
            },
        )
    });
    let channels = [
        (Channel::Stable, "Stable"),
        (Channel::Beta, "Beta (RC, pre-release)"),
    ]
    .map(|(channel, label)| {
        chip(
            p,
            format!("channel-{label}"),
            label,
            s.channel == channel,
            move |s: &mut State| {
                if s.busy.is_none() && s.channel != channel {
                    s.channel = channel;
                    s.found = None;
                }
            },
        )
    });
    let channel_row = if s.pick == Choice::Stock {
        text("XTEINK publishes one stock image per model.")
            .font(type_::BODY)
            .color(p.t.text_secondary)
    } else {
        row()
            .role("radiogroup")
            .label("Channel")
            .gap(space::S2)
            .children(channels)
    };
    // A GitHub release holds files for every model, so it stays when the model changes and
    // the install picks the model's file. A stock image is for one model only.
    let found = s
        .found
        .as_ref()
        .filter(|(model, found)| matches!(found, Found::Github(_)) || *model == s.model);
    let file_known = found.is_some_and(|(model, _)| model.is_some() && *model == s.model);
    let found = found.map(|(_, found)| found);
    let stock_needs_model = s.pick == Choice::Stock && s.model.is_none();
    let line = match found {
        None if stock_needs_model => {
            "XTEINK stock has one image per model: choose the model to check it.".to_string()
        }
        None => "Click Check latest to see the newest version. It needs no reader.".to_string(),
        Some(Found::Stock(release)) => format!(
            "XTEINK stock {} for the {}.",
            release.version,
            s.model.map_or("chosen model", Model::name)
        ),
        Some(Found::Github(release)) => {
            let kind = if release.prerelease {
                "pre-release"
            } else if s.channel == Channel::Beta {
                "stable; no newer beta"
            } else {
                "stable"
            };
            let file = match &release.file {
                Some(f) if file_known => format!("File: {}", f.name),
                _ => "The file for your model is picked when you install".to_string(),
            };
            format!(
                "{} {} ({kind}), released {}. {file}.",
                s.pick.name(),
                release.version,
                release.date
            )
        }
    };
    let no_backup = s.safety() == Safety::NoBackup;
    // Offered until a verified backup is known; the write looks for one when it connects.
    let offer_skip = !no_backup && !matches!(s.guard, Some(Ok(_)));
    let actions = row()
        .key("firmware-actions")
        .gap(space::S2)
        .child(button(
            p,
            "check-firmware",
            "Check latest",
            Kind::Plain,
            idle && !stock_needs_model,
            |s: &mut State, _| s.check_firmware(),
        ))
        .child(button(
            p,
            "install-found",
            "Download and install…",
            Kind::Primary,
            ready && found.is_some(),
            |s: &mut State, _| s.install_found(),
        ))
        .child(button(
            p,
            "install",
            "Install from file…",
            Kind::Plain,
            ready,
            |s: &mut State, tx| {
                s.guided = None;
                s.choose_firmware(tx)
            },
        ));
    // On its own row, away from the install buttons, as it removes the way back.
    let skip = offer_skip.then(|| {
        row().key("skip-actions").child(button(
            p,
            "skip-backup",
            "Install without backup…",
            Kind::Danger,
            idle,
            |s: &mut State, _| s.confirm_no_backup = true,
        ))
    });
    let step = match (blocker, &s.guard) {
        (Some(why), _) => Some((why.to_string(), p.accent)),
        _ if no_backup => Some(("No backup: you chose to install without one, so there is no way back.".to_string(), p.danger)),
        (None, Some(Err(_))) => Some((
            "No verified backup of this reader yet. Click Back up full flash in the Device section first (recommended). To go on without one, use the Install without backup button below.".to_string(),
            p.accent,
        )),
        (None, _) => None,
    };
    card(p, "firmware", "Firmware")
        .child(labeled(
            p,
            "fw-choice",
            "Firmware",
            row()
                .role("radiogroup")
                .label("Firmware")
                .gap(space::S2)
                .children(choices),
        ))
        .child(labeled(p, "fw-channel", "Channel", channel_row))
        .child(labeled(
            p,
            "fw-model",
            "Model",
            row()
                .role("radiogroup")
                .label("Model")
                .gap(space::S2)
                .children(models),
        ))
        .child(
            text(line)
                .key("fw-release")
                .w_full()
                .wrap()
                .font(type_::BODY)
                .color(if found.is_some() {
                    p.t.text
                } else {
                    p.t.text_secondary
                })
                .selectable(true),
        )
        .children(step.map(|(line, color)| {
            text(line)
                .key("fw-blocker")
                .w_full()
                .wrap()
                .font(type_::BODY)
                .color(color)
        }))
        .child(actions)
        .children(skip)
}

/// The one step the user must take before the Firmware card can install, or `None` when it
/// can. Chip info is not one: the write reads the chip and refuses a chip or model mismatch.
fn install_blocker(s: &State) -> Option<String> {
    let chip_rules_out = s
        .device
        .as_ref()
        .zip(s.model)
        .filter(|(info, model)| !info.models().contains(model));
    if s.model.is_none() {
        Some(
            "To install: choose the model above. It is on the label on the back of the reader."
                .into(),
        )
    } else if let Some((info, model)) = chip_rules_out {
        Some(format!(
            "The connected chip is an {}, so it is not an {}. Choose the model on its label.",
            info.chip,
            model.name()
        ))
    } else if s.port().is_none() {
        Some("To install: connect the reader with a USB-C data cable and wake it, so it shows under Serial ports.".into())
    } else {
        None
    }
}

/// The danger confirmation for installing without a verified backup of this reader.
fn no_backup_sheet(p: Paint) -> El {
    let body = String::from(
        "If you go on, firmware installs go ahead when the reader has no verified backup.\n\n\
• There is no way back. This app cannot put back the firmware, settings or data that are on the reader now.\n\
• If the new firmware does not start, you must find a working image for this exact model yourself.\n\
• A table replacement or a full flash erases settings and data for good.\n\n\
A backup takes about 2 minutes. Cancel and click Back up full flash unless you are sure. This choice applies to every reader until the app quits. A verified backup that the app finds is still used.",
    );
    let confirm = button(
        p,
        "confirm-no-backup",
        "Install without backup",
        Kind::Danger,
        true,
        |s: &mut State, _| s.no_backup_confirmed(),
    );
    sheet(p, "Install without a backup?", body, None, confirm, |s| {
        s.confirm_no_backup = false
    })
}

fn labeled(p: Paint, key: &'static str, label: &'static str, value: El) -> El {
    row()
        .key(key)
        .w_full()
        .gap(space::S3)
        .center_y()
        .child(
            text(label)
                .w(90.0)
                .font(type_::LABEL)
                .color(p.t.text_secondary),
        )
        .child(value)
}

/// One choice of a radio group. The chosen one is filled and ticked; the others have an
/// outline and full-strength text, so they do not look disabled.
fn chip(
    p: Paint,
    key: String,
    label: &'static str,
    on: bool,
    pick: impl Fn(&mut State) + 'static,
) -> El {
    let (fill, ink, shown) = if on {
        (p.accent, Color::WHITE, format!("✓ {label}"))
    } else {
        (p.t.control_track, p.t.text, label.to_string())
    };
    el().key(key)
        .role("radio")
        .label(label)
        .checked(on)
        .focusable(true)
        .h(28.0)
        .px(space::S3)
        .center()
        .radius(radius::MD)
        .fill(fill)
        .border(1.0, if on { p.accent } else { p.accent.alpha(0.5) })
        .hover(if on { fill.alpha(0.85) } else { p.t.hover })
        .on_press(pick)
        .child(text(shown).font(type_::LABEL).color(ink).a11y_hidden())
}

fn device_facts(s: &State, info: &DeviceInfo, p: Paint) -> Vec<El> {
    let chip = format!("{} {}", info.chip, info.revision.as_deref().unwrap_or(""));
    let model = match (info.models(), s.model) {
        ([], _) => (format!("Not an XTEINK X4-family chip ({}). Do not flash reader firmware to it.", info.chip), p.danger),
        (_, Some(model)) => (format!("Model: {}. Install only firmware built for it.", model.name()), p.good),
        // Nothing can be installed until this is answered, so it is the line that stands out.
        (_, None) => ("Choose X4 Classic or X4 Pro above. Both use this chip, so the app cannot tell; the model is on the label on the back of the reader.".to_string(), p.accent),
    };
    let guard = match &s.guard {
        Some(Ok(title)) => (format!("Flashing allowed: verified backup {title}"), p.good),
        Some(Err(why)) => (format!("Flashing blocked: {why}"), p.danger),
        None => (
            "Flashing guard not checked yet.".to_string(),
            p.t.text_secondary,
        ),
    };
    vec![
        fact(p, "chip", "Chip", &chip),
        fact(p, "mac", "MAC", &info.mac),
        fact(p, "flash", "Flash size", &mib(info.flash_size.into())),
        fact(p, "features", "Features", &info.features.join(", ")),
        model_picker(s, info, p),
        text(model.0)
            .key("model-hint")
            .w_full()
            .wrap()
            .font(type_::BODY)
            .color(model.1),
        text(guard.0)
            .key("guard")
            .w_full()
            .wrap()
            .font(type_::BODY)
            .color(guard.1),
    ]
}

/// One radio button per model this chip can be; only the ESP32-S3 offers a choice.
fn model_picker(s: &State, info: &DeviceInfo, p: Paint) -> El {
    let choices = info.models().iter().map(|&model| {
        chip(
            p,
            format!("model-{}", model.name()),
            model.name(),
            s.model == Some(model),
            move |s: &mut State| s.choose_model(model),
        )
    });
    row()
        .key("model")
        .w_full()
        .gap(space::S3)
        .center_y()
        .child(
            text("Model")
                .w(90.0)
                .font(type_::LABEL)
                .color(p.t.text_secondary),
        )
        .child(
            row()
                .role("radiogroup")
                .label("Model")
                .gap(space::S2)
                .children(choices),
        )
}

fn status(s: &State, p: Paint) -> Option<El> {
    if let Some(busy) = &s.busy {
        let (line, fraction) = match busy.progress {
            Some(pr) if pr.step == Step::Verifying => {
                (format!("{}: Verifying on device", busy.what), 1.0)
            }
            Some(pr) => {
                let step = match pr.step {
                    Step::Reading => "Reading",
                    Step::Writing | Step::Verifying => "Writing",
                    Step::Downloading => "Downloading",
                    Step::Unpacking => "Checking and unpacking",
                };
                let fraction = if pr.total == 0 {
                    1.0
                } else {
                    pr.done as f32 / pr.total as f32
                };
                let percent = (fraction * 100.0).floor();
                (
                    format!(
                        "{}: {step} {} of {} ({percent}%)",
                        busy.what,
                        mib(pr.done),
                        mib(pr.total)
                    ),
                    fraction,
                )
            }
            None => (format!("{}: starting…", busy.what), 0.0),
        };
        let bar = el()
            .key("bar-track")
            .w_full()
            .h(6.0)
            .radius(3.0)
            .fill(p.t.control_track)
            .child(
                el().key("bar")
                    .w_frac(fraction)
                    .h(6.0)
                    .radius(3.0)
                    .fill(p.accent),
            );
        return Some(
            col()
                .key("busy")
                .role("status")
                .w_full()
                .gap(space::S2)
                .child(text(line).font(type_::BODY).color(p.t.text))
                .child(bar)
                .children(
                    (!busy.hint.is_empty())
                        .then(|| text(busy.hint).font(type_::LABEL).color(p.t.text_secondary)),
                ),
        );
    }
    s.notice.as_ref().map(|notice| {
        let (line, color) = match notice {
            Notice::Ok(line) => (line, p.good),
            Notice::Error(line) => (line, p.danger),
        };
        text(line.clone())
            .key("notice")
            .role("status")
            .w_full()
            .wrap()
            .font(type_::BODY)
            .color(color)
    })
}

/// The backups the app keeps, newest first, named by firmware, date and label. Picking one
/// opens the erase confirmation; the file chooser stays for backups kept elsewhere.
fn backups_sheet(s: &State, list: Option<&[Backup]>, p: Paint) -> El {
    let rows: Vec<El> = match list {
        None => vec![text("Reading backups…").key("backups-loading").font(type_::BODY).color(p.t.text_secondary)],
        Some([]) => vec![text("No backups in the backup folder yet. Click Back up full flash first, or choose a backup file.")
            .key("backups-empty").w_full().wrap().font(type_::BODY).color(p.t.text_secondary)],
        Some(list) => list.iter().enumerate().map(|(i, backup)| {
            let m = &backup.manifest;
            let chosen = backup.clone();
            col().key(format!("backup-{i}")).role("button").label(m.title()).focusable(true)
                .w_full().padding(space::S2).gap(space::S1).radius(radius::MD).fill(p.t.control_track).hover(p.t.hover).press(p.t.press)
                .on_press(move |s: &mut State| { s.backups = None; s.confirm = Some(chosen.clone()) })
                .child(text(m.title()).w_full().wrap().font(type_::BODY).color(p.t.text))
                .child(text(format!("{} · {} · {}", m.mac, mib(m.flash_size.into()), m.image)).w_full().truncate().font(type_::LABEL).color(p.t.text_secondary))
        }).collect(),
    };
    let scope = match &s.device {
        Some(info) => format!("Backups of the reader {}, newest first.", info.mac),
        None => {
            "All backups, newest first. Read chip info first to see only this reader's.".to_string()
        }
    };
    let close = |s: &mut State| s.backups = None;
    el().key("backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(Color::BLACK.alpha(0.4))
        .child(
            col()
                .key("backups")
                .role("dialog")
                .label("Backups")
                .modal(true, close)
                .w(480.0)
                .h(560.0)
                .padding(space::S6)
                .gap(space::S3)
                .fill(p.t.card)
                .radius(radius::LG)
                .border(1.0, p.t.card_border)
                .child(
                    text("Restore from backup")
                        .font(type_::TITLE)
                        .color(p.t.text),
                )
                .child(
                    text(scope)
                        .w_full()
                        .wrap()
                        .font(type_::BODY)
                        .color(p.t.text_secondary),
                )
                .child(
                    col()
                        .key("backup-list")
                        .w_full()
                        .grow(1.0)
                        .gap(space::S2)
                        .scroll(ScrollSpec::default())
                        .children(rows),
                )
                .child(
                    text("Choose a backup. The next sheet asks before anything is erased.")
                        .w_full()
                        .wrap()
                        .font(type_::LABEL)
                        .color(p.t.text_secondary),
                )
                .child(
                    row()
                        .w_full()
                        .gap(space::S2)
                        .child(button(
                            p,
                            "backups-file",
                            "Choose file…",
                            Kind::Plain,
                            true,
                            |s: &mut State, tx| s.choose_restore(tx),
                        ))
                        .child(el().grow(1.0))
                        .child(
                            el().key("backups-close")
                                .role("button")
                                .label("Close")
                                .focusable(true)
                                .h(30.0)
                                .px(space::S3)
                                .center()
                                .radius(radius::MD)
                                .fill(p.t.control_track)
                                .hover(p.t.hover)
                                .press(p.t.press)
                                .on_press(close)
                                .child(
                                    text("Close")
                                        .font(type_::LABEL)
                                        .color(p.t.text)
                                        .a11y_hidden(),
                                ),
                        ),
                ),
        )
}

fn confirm_sheet(s: &State, chosen: &Backup, p: Paint) -> El {
    let m = &chosen.manifest;
    let port = s
        .port()
        .map_or("no port selected", |port| port.name.as_str());
    let connected = s
        .device
        .as_ref()
        .map_or("not read yet; checked before writing", |info| {
            info.mac.as_str()
        });
    let refusal = s
        .device
        .as_ref()
        .and_then(|info| xteink_core::backup::check_restore_target(m, info).err())
        .map(|e| e.to_string());
    let body = format!(
        "This erases all {} of flash on {port} and writes this backup back:\n\n{}\nFile: {}\n\nBackup from device {}.\nConnected device: {connected}.\n\nThe app checks the image SHA-256 and the device MAC before writing, and the device MD5 after.",
        mib(m.flash_size.into()),
        m.title(),
        m.image,
        m.mac
    );
    let erase = button(
        p,
        "confirm-erase",
        "Erase and restore",
        Kind::Danger,
        s.port().is_some(),
        |s: &mut State, _| s.restore_confirmed(),
    );
    sheet(
        p,
        "Erase and restore the reader?",
        body,
        refusal,
        erase,
        |s| s.confirm = None,
    )
}

fn install_sheet(s: &State, chosen: &Firmware, p: Paint) -> El {
    let port = s
        .port()
        .map_or("no port selected", |port| port.name.as_str());
    let backup = backup_line(s);
    let stock = if chosen.full_image.is_some() {
        "\n\nThis is XTEINK's stock firmware from XTEINK's server. The app installs only its app; the bootloader, partition table and your data stay as they are."
    } else {
        ""
    };
    let body = format!(
        "This writes {} ({}) into the app slot that is not running on {port}, then makes the reader boot it. The firmware running now stays in the other slot.{stock}\n\nImage built for: {}, {}. SHA-256 {}…\nReader: {}.\nVerified backup: {backup}.\n\nThe app checks the backup, chip, model and partition table again before writing, and the device MD5 after.",
        chosen.name,
        mib(chosen.image.len() as u64),
        chosen.chip,
        chosen.model.map_or("model not named", Model::name),
        &chosen.sha256[..16],
        s.model.map_or("model not chosen", Model::name)
    );
    // Chip info is checked here when known; the write checks it in any case.
    let refusal = match (&s.device, s.model) {
        (_, None) => Some("Choose the reader's model first.".to_string()),
        (Some(info), Some(model)) => xteink_core::firmware::check_install(chosen, info, model)
            .err()
            .map(|e| e.to_string()),
        (None, Some(_)) => None,
    };
    let install = button(
        p,
        "confirm-install",
        "Install firmware",
        Kind::Danger,
        s.port().is_some(),
        |s: &mut State, _| s.install_confirmed(),
    );
    sheet(
        p,
        "Install firmware on the reader?",
        body,
        refusal,
        install,
        |s| s.install = None,
    )
}

/// The stock image needs another partition table than the reader has. Restoring the reader's
/// own stock backup is offered first; replacing the table leads to a second, separate sheet.
fn mismatch_sheet(chosen: &Firmware, mismatch: &xteink_core::stock::Mismatch, p: Paint) -> El {
    let changes: Vec<String> = mismatch
        .change
        .changes
        .iter()
        .map(|c| format!("• {c}"))
        .collect();
    let restore = match &mismatch.stock_backup {
        Some(backup) => format!(
            "Recommended: restore {} ({}). It is the oldest verified backup of this reader that does not boot CrossInk, so it should hold its stock firmware, table and settings as they were then. Check its date before you confirm.",
            backup.manifest.title(),
            backup.manifest.image
        ),
        None => {
            "No verified backup of this reader boots stock firmware, so a restore is not offered."
                .to_string()
        }
    };
    let replace = match &mismatch.change.blocked {
        Some(why) => format!("The new table cannot be installed: {why}"),
        None => "Or replace the table: this installs XTEINK's current app with its new partition table and erases the changed data partitions. On the X4 Classic, stock did not boot this way.".to_string(),
    };
    let full = "Or flash the full image, as XTEINK's web flasher does: it erases the whole flash and writes XTEINK's bootloader, table and app, so the reader starts as from the factory and can update itself over Wi-Fi. The next sheet asks you again.";
    let body = format!(
        "{} needs another partition table than this reader has:\n\n{}\n\nThe stock firmware keeps its data in these partitions, so it must not run on the old table.\n\n{restore}\n\n{replace}\n\n{full}",
        chosen.name,
        changes.join("\n")
    );
    let mut choices = row().key("mismatch-actions").gap(space::S2);
    if let Some(backup) = mismatch.stock_backup.clone() {
        choices = choices.child(
            el().key("mismatch-restore")
                .role("button")
                .label("Restore…")
                .focusable(true)
                .h(30.0)
                .px(space::S3)
                .center()
                .radius(radius::MD)
                .fill(p.accent)
                .hover(p.accent.alpha(0.85))
                .press(p.t.press)
                .on_press(move |s: &mut State| {
                    s.stock_mismatch = None;
                    s.confirm = Some(backup.clone());
                })
                .child(
                    text("Restore…")
                        .font(type_::LABEL)
                        .color(Color::WHITE)
                        .a11y_hidden(),
                ),
        );
    }
    let can_replace = mismatch.change.blocked.is_none();
    choices = choices
        .child(button(
            p,
            "mismatch-replace",
            "New table…",
            Kind::Plain,
            can_replace,
            |s: &mut State, _| {
                s.repartition = s.stock_mismatch.take().map(|(chosen, _)| chosen);
            },
        ))
        .child(button(
            p,
            "mismatch-full",
            "Full flash…",
            Kind::Plain,
            true,
            |s: &mut State, _| {
                s.full_flash = s.stock_mismatch.take().map(|(chosen, _)| chosen);
            },
        ));
    sheet(
        p,
        "The reader's partition table differs",
        body,
        None,
        choices,
        |s| s.stock_mismatch = None,
    )
}

/// The second, separate confirmation for a stock install that writes outside the app slot.
fn repartition_sheet(s: &State, chosen: &Firmware, p: Paint) -> El {
    let port = s
        .port()
        .map_or("no port selected", |port| port.name.as_str());
    let backup = backup_line(s);
    let body = format!(
        "This installs {} on {port} and writes outside the app slot:\n\n• It replaces the partition table at 0x8000 with XTEINK's new one, which changes spiffs to littlefs.\n• It erases the changed data partition. Stock settings and files stored there are lost.\n• It writes the app into the slot that is not running, then a new boot entry.\n\nThe bootloader and the running app slot stay as they are. If the write stops after the table and before the boot entry, the reader may not start, and you need to recover it from download mode by restoring your backup with this app.\n\nBefore writing, the app checks that your newest verified backup ({backup}) holds the firmware now on the reader. If it does not, the app stops and asks you to back up again.",
        chosen.name
    );
    let refusal = s
        .model
        .is_none()
        .then(|| "Choose the reader's model first.".to_string());
    let confirm = button(
        p,
        "confirm-repartition",
        "Erase data and install",
        Kind::Danger,
        s.port().is_some(),
        |s: &mut State, _| s.repartition_confirmed(),
    );
    sheet(
        p,
        "Replace the partition table and erase data?",
        body,
        refusal,
        confirm,
        |s| s.repartition = None,
    )
}

/// The separate confirmation for writing XTEINK's whole image over the whole flash.
fn full_flash_sheet(s: &State, chosen: &Firmware, p: Paint) -> El {
    let port = s
        .port()
        .map_or("no port selected", |port| port.name.as_str());
    let backup = backup_line(s);
    let body = format!(
        "This erases the whole flash on {port} and writes {} from address 0, as XTEINK's web flasher does:\n\n• XTEINK's bootloader and partition table replace the reader's own.\n• Both app slots are overwritten, so CrossInk is gone until you restore.\n• Settings and Wi-Fi networks on the reader are erased. The SD card is not touched.\n\nThe reader then starts stock firmware as from the factory, and it can update itself over Wi-Fi to XTEINK's newest release. If the write stops, the reader may not start. The chip's download mode is in its ROM, not in flash, so it usually still works then, and you can restore your backup with this app.\n\nBefore writing, the app checks that your newest verified backup ({backup}) holds the firmware now on the reader, and after writing it compares the whole flash with a device MD5.",
        chosen.name
    );
    let refusal = s
        .model
        .is_none()
        .then(|| "Choose the reader's model first.".to_string());
    let confirm = button(
        p,
        "confirm-full-flash",
        "Erase all and flash",
        Kind::Danger,
        s.port().is_some(),
        |s: &mut State, _| s.full_flash_confirmed(),
    );
    sheet(
        p,
        "Erase the whole flash and write XTEINK's image?",
        body,
        refusal,
        confirm,
        |s| s.full_flash = None,
    )
}

/// The backup that a sheet names: the verified one, or the user's choice to go without.
fn backup_line(s: &State) -> &str {
    match (&s.guard, s.safety()) {
        (Some(Ok(image)), _) => image,
        (_, Safety::NoBackup) => {
            "none; you chose to install without a backup, so there is no way back"
        }
        _ => {
            "the newest verified backup of the connected reader, found when writing; without one the app stops"
        }
    }
}

/// A modal sheet that shows `confirm` only when there is no `refusal`.
pub(crate) fn sheet(
    p: Paint,
    title: &'static str,
    body: String,
    refusal: Option<String>,
    confirm: El,
    cancel: fn(&mut State),
) -> El {
    let mut actions = row()
        .key("confirm-actions")
        .w_full()
        .justify_end()
        .gap(space::S2)
        .child(
            el().key("confirm-cancel")
                .role("button")
                .label("Cancel")
                .focusable(true)
                .h(30.0)
                .px(space::S3)
                .center()
                .radius(radius::MD)
                .fill(p.t.control_track)
                .hover(p.t.hover)
                .press(p.t.press)
                .on_press(cancel)
                .child(
                    text("Cancel")
                        .font(type_::LABEL)
                        .color(p.t.text)
                        .a11y_hidden(),
                ),
        );
    if refusal.is_none() {
        actions = actions.child(confirm);
    }
    el().key("backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(Color::BLACK.alpha(0.4))
        .child(
            col()
                .key("confirm")
                .role("dialog")
                .label(title)
                .modal(true, cancel)
                .w(440.0)
                .padding(space::S6)
                .gap(space::S3)
                .fill(p.t.card)
                .radius(radius::LG)
                .border(1.0, p.t.card_border)
                .child(text(title).font(type_::TITLE).color(p.t.text))
                .child(
                    text(body)
                        .w_full()
                        .wrap()
                        .font(type_::BODY)
                        .color(p.t.text_secondary),
                )
                .children(refusal.map(|why| {
                    text(why)
                        .key("refusal")
                        .w_full()
                        .wrap()
                        .font(type_::BODY)
                        .color(p.danger)
                }))
                .child(actions),
        )
}

pub(crate) fn card(p: Paint, key: &'static str, title: &'static str) -> El {
    col()
        .key(key)
        .w_full()
        .padding(space::S3)
        .gap(space::S2)
        .radius(radius::LG)
        .fill(p.t.card)
        .border(1.0, p.t.card_border)
        .child(text(title).font(type_::SECTION).color(p.t.text_secondary))
}

/// A one-line text field that shows its label until the user types.
pub(crate) fn field(p: Paint, edit: &rune::TextEdit, key: &'static str, label: &'static str) -> El {
    text_input(edit, type_::BODY)
        .key(key)
        .label(label)
        .single_line()
        .placeholder(label, p.t.text_secondary)
        .color(p.t.text)
        // 13 pt body text is about 18 pt tall; 6 pt above it centers it in the 30 pt row.
        .grow(1.0)
        .h(30.0)
        .px(space::S2)
        .py(6.0)
        .radius(radius::MD)
        .fill(p.t.control_track)
}

pub(crate) fn fact(p: Paint, key: &'static str, label: &'static str, value: &str) -> El {
    row()
        .key(key)
        .w_full()
        .gap(space::S3)
        .child(
            text(label)
                .w(90.0)
                .font(type_::LABEL)
                .color(p.t.text_secondary),
        )
        .child(
            text(value.to_string())
                .font(type_::BODY.mono())
                .color(p.t.text)
                .selectable(true),
        )
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    Plain,
    Primary,
    Danger,
}

pub(crate) fn button(
    p: Paint,
    key: &'static str,
    label: &'static str,
    kind: Kind,
    enabled: bool,
    action: fn(&mut State, &mut rune::Tx),
) -> El {
    let (fill, ink) = match kind {
        Kind::Plain => (p.t.control_track, p.t.text),
        Kind::Primary => (p.accent, Color::WHITE),
        Kind::Danger => (p.danger, Color::WHITE),
    };
    let b = el()
        .key(key)
        .role("button")
        .label(label)
        .disabled(!enabled)
        .h(30.0)
        .px(space::S3)
        .center()
        .radius(radius::MD)
        .fill(if enabled { fill } else { fill.alpha(0.4) })
        .child(
            text(label)
                .font(type_::LABEL)
                .color(if enabled { ink } else { ink.alpha(0.5) })
                .a11y_hidden(),
        );
    if enabled {
        b.focusable(true)
            .hover(fill.alpha(0.85))
            .press(p.t.press)
            .on_press(action)
    } else {
        b
    }
}

/// A byte count for people: KiB below 1 MiB, so a small font pack does not read "0.1 MiB".
pub(crate) fn mib(bytes: u64) -> String {
    if bytes < 1 << 20 {
        format!("{:.0} KiB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
    }
}

/// The families of ebook-fonts release v2026.08.05, as its manifest lists them.
fn demo_fonts() -> xteink_core::ebook_fonts::Release {
    let core = [
        "Libron",
        "Sourcerer",
        "Cartisse",
        "NV Charis",
        "NV Garamond",
        "NV Jost",
        "NV Bitter",
        "NV Legible Next",
        "NV Palatium",
    ];
    let extra = [
        "Readerly",
        "NV Adelph",
        "NV Alegreya",
        "NV Alizar",
        "NV Basker",
        "NV Cardo",
        "NV Castoro",
        "NV Gentium",
        "NV Georsio",
        "NV Literata",
        "NV Newsreader",
        "NV Publica",
    ];
    let list = |names: &[&str]| {
        names
            .iter()
            .map(|n| serde_json::json!({ "family": n, "files": [format!("{}-Regular.ttf", n.replace(' ', "_"))] }))
            .collect::<Vec<_>>()
    };
    let manifest = serde_json::json!({ "collections": [
        { "name": "core", "fonts": list(&core) },
        { "name": "extra", "fonts": list(&extra) },
    ]});
    xteink_core::ebook_fonts::parse(
        br#"{"tag_name":"v2026.08.05","assets":[]}"#,
        manifest.to_string().as_bytes(),
    )
    .expect("demo release")
}

type Scene = (&'static str, fn(&mut State));

/// Headless snapshot states with made-up port and device data.
pub const SCENES: &[Scene] = &[
    ("detected", |s| demo_device(s)),
    ("firmware-beta", |s| {
        demo_device(s);
        if let Some(info) = &mut s.device {
            info.chip = "esp32s3".into();
        }
        s.model = Some(Model::X4Classic);
        s.channel = Channel::Beta;
        s.found = Some((Some(Model::X4Classic), crate::Found::Github(demo_rc(true))));
    }),
    // No chip info read: the Firmware section still checks releases and asks only for the model.
    ("firmware-no-model", |s| {
        demo_device(s);
        s.device = None;
        s.guard = None;
        s.model = None;
        s.found = Some((None, crate::Found::Github(demo_rc(false))));
    }),
    ("confirm-no-backup", |s| {
        demo_device(s);
        s.guard = Some(Err(
            "No verified backup of device AA:BB:CC:DD:EE:FF. Back up this device before flashing."
                .into(),
        ));
        s.confirm_no_backup = true;
    }),
    ("firmware-no-backup", |s| {
        demo_device(s);
        s.guard = Some(Err(
            "No verified backup of device AA:BB:CC:DD:EE:FF. Back up this device before flashing."
                .into(),
        ));
        s.no_backup = true;
    }),
    ("update-available", |s| {
        demo_device(s);
        s.update = demo_update();
    }),
    ("update-check-failed", |s| {
        demo_device(s);
        s.notice = Some(crate::Notice::Error(crate::start_check_failed(
            "Cannot check for updates: http status: 403",
        )));
    }),
    ("stock-newer", |s| {
        demo_device(s);
        if let Some(info) = &mut s.device {
            info.chip = "esp32s3".into();
        }
        s.model = Some(Model::X4Classic);
        let release = xteink_core::stock::Release {
            model: Model::X4Classic,
            version: "Licorice 20270110".into(),
            url: "https://fw.cdn-xteink.com/x.bin".into(),
        };
        s.stock_news = xteink_core::stock::newer_than_known(&release).map(|known| (release, known));
    }),
    ("update-installed", |s| {
        demo_device(s);
        s.update = demo_update();
        s.updated = true;
    }),
    ("setup-crossink", |s| {
        demo_device(s);
        s.card = Some("/Volumes/X4C".into());
        let mut flow = xteink_core::setup::Flow::new(xteink_core::setup::Choice::CrossInk);
        flow.finish(xteink_core::setup::Step::Backup);
        flow.finish(xteink_core::setup::Step::Firmware);
        s.flow = Some(flow);
    }),
    ("setup-reading-sync", |s| {
        demo_web(s);
        s.flow = Some(demo_flow_before_sync());
        let f = &mut s.sync;
        f.server.text = "books.example.com".into();
        f.opds_user.text = "reader".into();
        f.opds_password.text = "secret".into();
        f.sync_user.text = "reader".into();
    }),
    ("confirm-reading-sync", |s| {
        demo_web(s);
        s.flow = Some(demo_flow_before_sync());
        let settings: Vec<web::Setting> = serde_json::from_value(serde_json::json!([
            {"key":"koUsername","name":"Username","type":"string","value":"me"},
            {"key":"koServerUrl","name":"Sync Server URL","type":"string","value":""},
            {"key":"koMatchMethod","name":"Document Matching","type":"enum","value":0,"options":["Filename","Binary"]},
        ]))
        .unwrap();
        let login = |user: &str| reading_sync::Login::new("demo", user, "secret").unwrap();
        s.sync_plan = reading_sync::plan(
            reading_sync::server("books.example.com").unwrap(),
            login("reader"),
            login("reader"),
            &[],
            &settings,
        )
        .ok();
    }),
    ("reading-sync-done", |s| {
        demo_web(s);
        let mut flow = demo_flow_before_sync();
        flow.finish(xteink_core::setup::Step::ReadingSync);
        s.flow = Some(flow);
        s.notice = Some(crate::Notice::Ok(crate::SYNC_WRITTEN.into()));
    }),
    ("setup-stock", |s| {
        demo_device(s);
        s.flow = Some(xteink_core::setup::Flow::new(
            xteink_core::setup::Choice::Stock,
        ));
    }),
    ("whole-restore", |s| {
        demo_device(s);
        s.card = Some("/Volumes/X4C".into());
        s.whole = Some(crate::guided::Whole::Restoring(demo_setup()));
    }),
    ("confirm-card-restore", |s| {
        demo_device(s);
        s.card = Some("/Volumes/X4C".into());
        s.whole = Some(crate::guided::Whole::Restoring(demo_setup()));
        s.card_restore = Some(xteink_core::setup_backup::CardPlan {
            files: 2,
            bytes: 9 << 20,
            replaces: vec!["dictionaries/wikdict-en-vi.zip".into()],
        });
    }),
    ("backing-up", |s| {
        demo_device(s);
        s.busy = Some(crate::Busy {
            what: "Backing up full flash".into(),
            progress: Some(xteink_core::device::Progress {
                step: Step::Reading,
                done: 6 << 20,
                total: 16 << 20,
            }),
            hint: crate::CABLE,
        });
    }),
    ("backup-list", |s| {
        demo_device(s);
        let mut old = demo_backup("AA:BB:CC:DD:EE:FF");
        old.manifest.created_unix = 1_797_436_000;
        old.manifest.firmware = None;
        old.manifest.image = "x4-aabbccddeeff-1797436000.bin".into();
        s.backups = Some(Some(vec![
            demo_backup("AA:BB:CC:DD:EE:FF"),
            demo_stock_backup("AA:BB:CC:DD:EE:FF"),
            old,
        ]));
    }),
    ("inky-downloading", |s| {
        demo_device(s);
        s.card = Some("/Volumes/X4C".into());
        s.card_target = Some(Target::CrossInk);
        s.busy = Some(crate::Busy {
            what: "Oxford English.zip from Inky".into(),
            progress: Some(xteink_core::device::Progress {
                step: Step::Downloading,
                done: 3_400_000,
                total: 11_602_309,
            }),
            hint: "",
        });
    }),
    ("sd-copying", |s| {
        demo_device(s);
        s.card = Some("/Volumes/X4C".into());
        s.card_target = Some(Target::CrossInk);
        s.busy = Some(crate::Busy {
            what: "Copying Oxford English to the SD card".into(),
            progress: Some(xteink_core::device::Progress {
                step: Step::Writing,
                done: 24 << 20,
                total: 31 << 20,
            }),
            hint: "Keep the drive connected until this finishes.",
        });
    }),
    ("confirm-restore", |s| {
        demo_device(s);
        s.confirm = Some(demo_backup("AA:BB:CC:DD:EE:FF"));
    }),
    ("wrong-device", |s| {
        demo_device(s);
        s.confirm = Some(demo_backup("11:22:33:44:55:66"));
    }),
    ("confirm-install", |s| {
        demo_device(s);
        // The owner's reader: an X4 Classic, which uses an ESP32-S3.
        if let Some(info) = &mut s.device {
            info.chip = "esp32s3".into();
            info.revision = Some("v0.2".into());
        }
        s.model = Some(Model::X4Classic);
        s.install = Some(Firmware {
            name: "firmware-x4-classic-2.1.0-4eefdc6-RC.bin".into(),
            chip: "esp32s3",
            model: Some(Model::X4Classic),
            sha256: "a9cf917ea91bbcedc1b87aa21f7515189f0219b4f28cf49c64bfb68f76bc1ce6".into(),
            image: vec![0; 5_718_320],
            full_image: None,
        });
    }),
    ("confirm-stock", |s| demo_stock(s)),
    ("stock-mismatch", |s| {
        demo_stock(s);
        let firmware = s.install.take().unwrap();
        let mut stock_backup = demo_stock_backup("AA:BB:CC:DD:EE:FF");
        // A backup of this X4 Classic, so the restore sheet it opens has no chip refusal.
        stock_backup.manifest.chip = "esp32s3".into();
        stock_backup.manifest.chip_revision = Some("v0.2".into());
        let stock_backup = Some(stock_backup);
        s.stock_mismatch = Some((
            firmware,
            xteink_core::stock::Mismatch {
                change: xteink_core::firmware::Repartition {
                    changes: vec![
                        "spiffs (spiffs) at 0xFD0000, 80 KiB → littlefs (littlefs), 80 KiB".into(),
                    ],
                    erase: vec![(0xFD0000, 0x14000)],
                    blocked: None,
                },
                stock_backup,
            },
        ));
    }),
    ("confirm-full-flash", |s| {
        demo_stock(s);
        s.full_flash = s.install.take();
    }),
    ("confirm-repartition", |s| {
        demo_stock(s);
        s.repartition = s.install.take();
    }),
    ("pick-model", |s| {
        demo_device(s);
        if let Some(info) = &mut s.device {
            info.chip = "esp32s3".into();
            info.revision = Some("v0.2".into());
        }
        s.model = None;
    }),
    ("wrong-model", |s| {
        demo_device(s);
        if let Some(info) = &mut s.device {
            info.chip = "esp32s3".into();
            info.revision = Some("v0.2".into());
        }
        s.model = Some(Model::X4Pro);
        s.install = Some(Firmware {
            name: "firmware-x4-classic-2.1.0-4eefdc6-RC.bin".into(),
            chip: "esp32s3",
            model: Some(Model::X4Classic),
            sha256: "a9cf917ea91bbcedc1b87aa21f7515189f0219b4f28cf49c64bfb68f76bc1ce6".into(),
            image: vec![0; 5_718_320],
            full_image: None,
        });
    }),
    ("sd-card", |s| {
        demo_device(s);
        s.card = Some("/Volumes/X4C".into());
        s.card_target = Some(Target::CrossInk);
    }),
    // Stock in USB Mode: the serial port is off, so the model is chosen in the SD card section.
    ("sd-card-stock", |s| {
        s.ports.clear();
        s.selected = None;
        s.follow_ports = false;
        s.notice = None;
        s.card = Some("/Volumes/X4C".into());
        s.card_target = Some(Target::Stock);
        s.card_model = Some(Model::X4Classic);
    }),
    ("confirm-stock-dictionary", |s| {
        demo_device(s);
        s.card = Some("/Volumes/X4C".into());
        s.card_target = Some(Target::Stock);
        s.sd_install = vec![xteink_core::sdcard::Install {
            kind: xteink_core::sdcard::Kind::Dictionary,
            name: "wikdict-en-vi.zip".into(),
            dest: "dictionaries".into(),
            files: vec![(
                "wikdict-en-vi.zip".into(),
                xteink_core::sdcard::Source::Bytes(vec![0; 3 << 20]),
            )],
            replaces: None,
            target: Target::Stock,
        }];
    }),
    ("inky-catalog", |s| {
        demo_device(s);
        s.card = Some("/Volumes/X4C".into());
        s.card_target = Some(Target::CrossInk);
        let body = br#"{"dictionaries":[
            {"filename":"Cambridge.zip","size":16684207,"description":"Learner-focused definitions with extensive examples and common-mistake help. Best for improving reading and writing."},
            {"filename":"Oxford English.zip","size":11602309,"description":"Contains broad general-English references. Best for wide-ranging everyday reading."},
            {"filename":"Reader-Dict.zip","size":41474619,"description":"A Wiktionary-based dictionary built for e-readers that offers broad coverage."},
            {"filename":"WordWeb.zip","size":19453827,"description":"A dictionary and thesaurus combined."}]}"#;
        s.catalog = Some(crate::Catalog {
            collection: Collection::Dictionaries,
            packages: Some(
                xteink_core::catalog::parse(Collection::Dictionaries, body)
                    .map_err(|e| e.to_string()),
            ),
        });
    }),
    ("ebook-fonts", |s| {
        demo_device(s);
        s.card = Some("/Volumes/X4C".into());
        s.card_target = Some(Target::CrossInk);
        s.fonts_release = Some(demo_fonts());
        s.fonts = Some(crate::FontSheet {
            tab: xteink_core::ebook_fonts::Collection::Core,
            picked: vec!["Libron".into(), "NV Charis".into()],
            error: None,
        });
    }),
    ("ebook-fonts-stock", |s| {
        demo_device(s);
        s.card = Some("/Volumes/X4C".into());
        s.card_target = Some(Target::Stock);
        s.card_model = Some(Model::X4Classic);
        s.fonts_release = Some(demo_fonts());
        s.fonts = Some(crate::FontSheet {
            tab: xteink_core::ebook_fonts::Collection::Extra,
            picked: vec!["NV Alegreya".into()],
            error: None,
        });
    }),
    ("ebook-fonts-limit", |s| {
        demo_device(s);
        s.card = Some("/Volumes/X4C".into());
        s.card_target = Some(Target::CrossInk);
        s.fonts = Some(crate::FontSheet {
            tab: xteink_core::ebook_fonts::Collection::Core,
            picked: Vec::new(),
            error: Some(format!(
                "Cannot read the latest ebook-fonts release: http status: 403. {}",
                xteink_core::update::GITHUB_LIMIT
            )),
        });
    }),
    ("confirm-ebook-fonts", |s| {
        demo_device(s);
        s.card = Some("/Volumes/X4C".into());
        s.card_target = Some(Target::CrossInk);
        s.sd_install = ["Libron", "NV Charis", "Sourcerer"]
            .map(|name| xteink_core::sdcard::Install {
                kind: xteink_core::sdcard::Kind::Font,
                name: name.into(),
                dest: std::path::Path::new(".fonts").join(name),
                files: [12, 14, 16, 18]
                    .map(|size| {
                        (
                            format!("{name}_{size}.cpfont"),
                            xteink_core::sdcard::Source::Bytes(vec![0; 400 << 10]),
                        )
                    })
                    .into(),
                replaces: (name == "Libron").then(|| "the installed family .fonts/Libron".into()),
                target: Target::CrossInk,
            })
            .into();
    }),
    ("confirm-dictionary", |s| {
        demo_device(s);
        s.card = Some("/Volumes/X4C".into());
        s.card_target = Some(Target::CrossInk);
        s.sd_install = vec![xteink_core::sdcard::Install {
            kind: xteink_core::sdcard::Kind::Dictionary,
            name: "Webster1913".into(),
            dest: ".dictionaries/Webster1913".into(),
            files: ["web1913.dict.dz", "web1913.idx", "web1913.ifo"]
                .map(|n| {
                    (
                        n.to_string(),
                        xteink_core::sdcard::Source::Bytes(vec![0; 4 << 20]),
                    )
                })
                .into(),
            replaces: Some("the installed dictionary .dictionaries/Webster1913".into()),
            target: Target::CrossInk,
        }];
    }),
    ("wifi", |s| demo_web(s)),
    ("confirm-settings-restore", |s| {
        demo_web(s);
        let setting = |key: &str, name: &str, value: serde_json::Value| xteink_core::web::Setting {
            key: key.into(),
            name: name.into(),
            category: "Reader".into(),
            kind: "toggle".into(),
            value,
            options: Vec::new(),
            min: None,
            max: None,
        };
        let backup = SettingsBackup {
            taken_at: 1_797_836_000,
            status: s.web.as_ref().unwrap().status.clone(),
            settings: vec![
                setting("darkMode", "Dark Mode", 1.into()),
                setting("fontFamily", "Font Family", 2.into()),
            ],
            networks: vec!["Home".into(), "Office".into()],
        };
        let mut changes = serde_json::Map::new();
        changes.insert("darkMode".into(), 1.into());
        let plan = Plan {
            changes,
            skipped: vec!["Font Family: the option \"Bookerly\" is not on this reader".into()],
        };
        s.settings_restore = Some((backup, plan));
    }),
    ("confirm-wifi", |s| {
        demo_web(s);
        s.wifi_change = Some(WifiChange::Save {
            ssid: "Office".into(),
            password: Some("x".into()),
            index: None,
        });
    }),
    ("no-backup", |s| {
        demo_device(s);
        s.guard = Some(Err(
            "No verified backup of device AA:BB:CC:DD:EE:FF. Back up this device before flashing."
                .into(),
        ));
    }),
];

/// CrossInk RC-2 as GitHub lists it, with the X4 Classic file when `with_file`.
fn demo_rc(with_file: bool) -> xteink_core::setup::Release {
    let name = "firmware-x4-classic-2.1.0-4eefdc6-RC.bin";
    xteink_core::setup::Release {
        version: "v2.1.0-rc-2".into(),
        date: "2026-12-17".into(),
        prerelease: true,
        file: with_file.then(|| xteink_core::setup::Asset {
            name: name.into(),
            url: format!(
                "https://github.com/uxjulia/CrossInk/releases/download/v2.1.0-rc-2/{name}"
            ),
        }),
    }
}

/// A made-up release, read the way GitHub's answer is.
fn demo_update() -> Option<xteink_core::update::Update> {
    let assets: Vec<_> = ["XTEINK-Desktop-9.0.0-macos-arm64.zip", "SHA256SUMS.txt"]
        .map(|name| serde_json::json!({ "name": name, "browser_download_url": format!("https://github.com/jellydn/my-xteink/releases/download/v9.0.0/{name}") }))
        .into();
    let body = serde_json::json!({ "tag_name": "v9.0.0", "html_url": "https://github.com/jellydn/my-xteink/releases/tag/v9.0.0", "assets": assets });
    xteink_core::update::parse_latest(crate::VERSION, body.to_string().as_bytes())
        .ok()
        .flatten()
}

fn demo_device(s: &mut State) {
    use xteink_core::ports::UsbPortInfo;
    let usb = |vid, pid, product: &str| UsbPortInfo {
        vid,
        pid,
        serial_number: None,
        manufacturer: None,
        product: Some(product.into()),
    };
    s.ports = vec![
        Port {
            name: "/dev/cu.usbmodem1101".into(),
            usb: usb(0x303A, 0x1001, "USB JTAG/serial debug unit"),
        },
        Port {
            name: "/dev/cu.usbserial-0001".into(),
            usb: usb(0x10C4, 0xEA60, "CP2102"),
        },
    ];
    s.selected = Some(0);
    s.follow_ports = false;
    s.device = Some(DeviceInfo {
        port: "/dev/cu.usbmodem1101".into(),
        chip: "esp32c3".into(),
        revision: Some("v0.4".into()),
        mac: "AA:BB:CC:DD:EE:FF".into(),
        flash_size: 16 << 20,
        features: vec![
            "WiFi".into(),
            "BLE".into(),
            "Embedded PSRAM 8MB (AP_3v3)".into(),
        ],
    });
    s.model = Some(Model::X4);
    s.guard = Some(Ok(demo_backup("AA:BB:CC:DD:EE:FF").manifest.title()));
    s.notice = None;
}

fn demo_setup() -> xteink_core::setup_backup::SetupBackup {
    let file = |path: &str, len: u64| xteink_core::setup_backup::CardFile {
        path: path.into(),
        len,
        sha256: String::new(),
    };
    xteink_core::setup_backup::SetupBackup {
        dir: "~/Library/Application Support/xteink-desktop/backups/setups/aabbccddeeff-1797836000"
            .into(),
        manifest: xteink_core::setup_backup::Manifest {
            created_unix: 1_797_836_000,
            mac: "AA:BB:CC:DD:EE:FF".into(),
            flash: "flash.json".into(),
            settings: Some("settings.json".into()),
            settings_sha256: None,
            card_dir: "card".into(),
            card: vec![
                file(".fonts/Literata/Literata-Regular.cpfont", 6 << 20),
                file("dictionaries/wikdict-en-vi.zip", 3 << 20),
            ],
        },
    }
}

/// CrossInk's guided setup with every step before reading sync done.
fn demo_flow_before_sync() -> xteink_core::setup::Flow {
    let choice = xteink_core::setup::Choice::CrossInk;
    let mut flow = xteink_core::setup::Flow::new(choice);
    for &step in choice.steps() {
        if step != xteink_core::setup::Step::ReadingSync {
            flow.finish(step);
        }
    }
    flow
}

fn demo_web(s: &mut State) {
    demo_device(s);
    s.web = Some(crate::Connected {
        host: "192.168.1.42".into(),
        status: web::Status {
            version: "2.1.0-4eefdc6-RC".into(),
            mode: "STA".into(),
            device: "X4".into(),
            ip: "192.168.1.42".into(),
        },
        networks: vec![web::Network {
            index: 0,
            ssid: "Home".into(),
            has_password: true,
            is_last_connected: true,
        }],
    });
}

fn demo_stock(s: &mut State) {
    demo_device(s);
    if let Some(info) = &mut s.device {
        info.chip = "esp32s3".into();
        info.revision = Some("v0.2".into());
    }
    s.model = Some(Model::X4Classic);
    s.install = Some(Firmware {
        name: "Licorice 20261124-X4CLA-PROD-1124_135235_full-29A80203.bin".into(),
        chip: "esp32s3",
        model: Some(Model::X4Classic),
        sha256: "67f84a1eeef215eca9cb766b4de0a735f800f18b27c49b850f39ad5de86086ca".into(),
        image: vec![0; 6_543_530],
        full_image: Some(Vec::new()),
    });
}

fn demo_backup(mac: &str) -> Backup {
    let stem = format!(
        "x4-{}-20261220-100640-crossink-2.1.0-4eefdc6-rc",
        mac.replace(':', "").to_lowercase()
    );
    Backup {
        manifest_path: format!("/tmp/{stem}.json").into(),
        manifest: xteink_core::backup::Manifest {
            format: xteink_core::backup::MANIFEST_FORMAT,
            tool: "xteink-desktop 0.1.0".into(),
            created_unix: 1_797_732_400,
            chip: "esp32c3".into(),
            chip_revision: Some("v0.4".into()),
            mac: mac.into(),
            flash_size: 16 << 20,
            image: format!("{stem}.bin"),
            sha256: "0".repeat(64),
            md5: "0".repeat(32),
            firmware: Some("CrossInk 2.1.0-4eefdc6-RC".into()),
            label: None,
        },
    }
}

fn demo_stock_backup(mac: &str) -> Backup {
    let stem = format!(
        "x4-{}-20261218-073320-xteink-stock-licorice-20261218",
        mac.replace(':', "").to_lowercase()
    );
    let mut backup = demo_backup(mac);
    backup.manifest_path = format!("/tmp/{stem}.json").into();
    backup.manifest.created_unix = 1_797_550_400;
    backup.manifest.image = format!("{stem}.bin");
    backup.manifest.firmware = Some("XTEINK stock Licorice 20261218".into());
    backup.manifest.label = Some("as delivered".into());
    backup
}
