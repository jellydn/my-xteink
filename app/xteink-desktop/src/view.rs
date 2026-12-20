//! The window: ports, device info, backup and restore, and the erase confirmation sheet.

use rune::tok::{self, Theme, radius, space, type_};
use rune::{Color, Cx, El, col, el, row, text};
use xteink_core::backup::Backup;
use xteink_core::device::{DeviceInfo, Step, X4_CHIP};
use xteink_core::ports::Port;

use crate::{Notice, State};

#[derive(Clone, Copy)]
struct Paint {
    t: Theme,
    accent: Color,
    good: Color,
    danger: Color,
}

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let dark = cx.system_dark();
    let p = Paint { t: tok::theme(dark), accent: tok::accent(0, dark), good: tok::accent(4, dark), danger: tok::accent(2, dark) };
    let header = row().key("header").w_full().justify_between().center_y()
        .child(col().gap(space::S1)
            .child(text("XTEINK X4").font(rune::tok::TextStyle::new(18.0, 600.0)).color(p.t.text))
            .child(text("Full-flash backup and restore for CrossPoint and CrossInk readers").font(type_::BODY).color(p.t.text_secondary)))
        .child(button(p, "rescan", "Rescan", Kind::Plain, s.busy.is_none(), |s: &mut State, _| s.rescan()));

    col().key("root").w_full().h_full().padding(space::S6).gap(space::S3).fill(p.t.bg)
        .child(header)
        .child(ports_card(s, p))
        .child(device_card(s, p))
        .children(status(s, p))
        .children(s.confirm.as_ref().map(|chosen| confirm_sheet(s, chosen, p)))
}

fn ports_card(s: &State, p: Paint) -> El {
    let rows: Vec<El> = if s.ports.is_empty() {
        vec![text("No USB serial ports. Connect the reader with a data cable, wake it, then Rescan.")
            .key("no-ports").w_full().wrap().font(type_::BODY).color(p.t.text_secondary)]
    } else {
        s.ports.iter().enumerate().map(|(i, port)| port_row(p, i, port, s.selected == Some(i))).collect()
    };
    card(p, "ports", "Serial ports").children(rows)
}

fn port_row(p: Paint, index: usize, port: &Port, selected: bool) -> El {
    let product = port.usb.product.clone().unwrap_or_default();
    let tag = if port.is_reader() { "Espressif USB-Serial/JTAG" } else { "other USB device" };
    row().key(format!("port-{index}")).role("radio").label(port.name.clone()).checked(selected).focusable(true)
        .w_full().px(space::S3).h(40.0).gap(space::S3).center_y().radius(radius::MD)
        .fill(if selected { p.accent.alpha(0.16) } else { p.t.control_track })
        .hover(p.t.hover)
        .on_press(move |s: &mut State| s.select(index))
        // The port name is what the user picks by, so the USB description gives up width first.
        .child(text(port.name.clone()).font(type_::BODY.mono()).color(p.t.text))
        .child(el().grow(1.0))
        .child(text(format!("{} · {tag} {product}", port.usb_id())).font(type_::LABEL).shrink().truncate()
            .color(if port.is_reader() { p.good } else { p.t.text_secondary }))
}

fn device_card(s: &State, p: Paint) -> El {
    let ready = s.port().is_some() && s.busy.is_none();
    let body: Vec<El> = match &s.device {
        None => vec![text("Read chip info to identify the device. Connecting restarts the reader into download mode; it boots normally afterwards.")
            .key("device-hint").w_full().wrap().font(type_::BODY).color(p.t.text_secondary)],
        Some(info) => device_facts(s, info, p),
    };
    let actions = row().key("actions").gap(space::S2)
        .child(button(p, "read-info", "Read chip info", Kind::Plain, ready, |s: &mut State, _| s.read_info()))
        .child(button(p, "backup", "Back up full flash", Kind::Primary, ready, |s: &mut State, _| s.back_up()))
        .child(button(p, "restore", "Restore from backup…", Kind::Plain, ready, |s: &mut State, tx| s.choose_restore(tx)));
    card(p, "device", "Device").children(body).child(actions)
}

fn device_facts(s: &State, info: &DeviceInfo, p: Paint) -> Vec<El> {
    let chip = format!("{} {}", info.chip, info.revision.as_deref().unwrap_or(""));
    let model = if info.is_x4_chip() {
        ("Matches the X4 (ESP32-C3).".to_string(), p.good)
    } else {
        // X4 Pro and X4 Classic use an ESP32-S3 and need different firmware images.
        (format!("Not an X4: the X4 uses an {X4_CHIP}. Use firmware built for this model only."), p.danger)
    };
    let guard = match &s.guard {
        Some(Ok(image)) => (format!("Flashing allowed: verified backup {image}"), p.good),
        Some(Err(why)) => (format!("Flashing blocked: {why}"), p.danger),
        None => ("Flashing guard not checked yet.".to_string(), p.t.text_secondary),
    };
    vec![
        fact(p, "chip", "Chip", &chip),
        fact(p, "mac", "MAC", &info.mac),
        fact(p, "flash", "Flash size", &mib(info.flash_size.into())),
        text(model.0).key("model").w_full().wrap().font(type_::BODY).color(model.1),
        text(guard.0).key("guard").w_full().wrap().font(type_::BODY).color(guard.1),
    ]
}

fn status(s: &State, p: Paint) -> Option<El> {
    if let Some(busy) = &s.busy {
        let (line, fraction) = match busy.progress {
            Some(pr) => {
                let step = match pr.step { Step::Reading => "Reading", Step::Writing => "Writing", Step::Verifying => "Verifying on device" };
                let fraction = if pr.step == Step::Verifying || pr.total == 0 { 1.0 } else { pr.done as f32 / pr.total as f32 };
                (format!("{}: {step} {} of {}", busy.what, mib(pr.done), mib(pr.total)), fraction)
            }
            None => (format!("{}: connecting…", busy.what), 0.0),
        };
        let bar = el().key("bar-track").w_full().h(6.0).radius(3.0).fill(p.t.control_track)
            .child(el().key("bar").w_frac(fraction).h(6.0).radius(3.0).fill(p.accent));
        return Some(col().key("busy").role("status").w_full().gap(space::S2)
            .child(text(line).font(type_::BODY).color(p.t.text))
            .child(bar)
            .child(text("Keep the cable connected until this finishes.").font(type_::LABEL).color(p.t.text_secondary)));
    }
    s.notice.as_ref().map(|notice| {
        let (line, color) = match notice {
            Notice::Ok(line) => (line, p.good),
            Notice::Error(line) => (line, p.danger),
        };
        text(line.clone()).key("notice").role("status").w_full().wrap().font(type_::BODY).color(color)
    })
}

fn confirm_sheet(s: &State, chosen: &Backup, p: Paint) -> El {
    let m = &chosen.manifest;
    let port = s.port().map_or("no port selected", |port| port.name.as_str());
    let connected = s.device.as_ref().map_or("not read yet; checked before writing", |info| info.mac.as_str());
    let refusal = s.device.as_ref().and_then(|info| xteink_core::backup::check_restore_target(m, info).err());
    let body = format!(
        "This erases all {} of flash on {port} and writes {} back.\n\nBackup from device {}.\nConnected device: {connected}.\n\nThe app checks the image SHA-256 and the device MAC before writing, and the device MD5 after.",
        mib(m.flash_size.into()), m.image, m.mac
    );
    let mut actions = row().key("confirm-actions").w_full().justify_end().gap(space::S2)
        .child(button(p, "confirm-cancel", "Cancel", Kind::Plain, true, |s: &mut State, _| s.confirm = None));
    if refusal.is_none() {
        actions = actions.child(button(p, "confirm-erase", "Erase and restore", Kind::Danger, s.port().is_some(), |s: &mut State, _| s.restore_confirmed()));
    }
    el().key("backdrop").absolute(0.0, 0.0).w_full().h_full().center().fill(Color::BLACK.alpha(0.4))
        .child(col().key("confirm").role("dialog").label("Erase and restore the reader?").modal(true, |s: &mut State| s.confirm = None)
            .w(440.0).padding(space::S6).gap(space::S3).fill(p.t.card).radius(radius::LG).border(1.0, p.t.card_border)
            .child(text("Erase and restore the reader?").font(type_::TITLE).color(p.t.text))
            .child(text(body).w_full().wrap().font(type_::BODY).color(p.t.text_secondary))
            .children(refusal.map(|why| text(why.to_string()).key("refusal").w_full().wrap().font(type_::BODY).color(p.danger)))
            .child(actions))
}

fn card(p: Paint, key: &'static str, title: &'static str) -> El {
    col().key(key).w_full().padding(space::S3).gap(space::S2).radius(radius::LG).fill(p.t.card).border(1.0, p.t.card_border)
        .child(text(title).font(type_::SECTION).color(p.t.text_secondary))
}

fn fact(p: Paint, key: &'static str, label: &'static str, value: &str) -> El {
    row().key(key).w_full().gap(space::S3)
        .child(text(label).w(90.0).font(type_::LABEL).color(p.t.text_secondary))
        .child(text(value.to_string()).font(type_::BODY.mono()).color(p.t.text).selectable(true))
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Plain,
    Primary,
    Danger,
}

fn button(p: Paint, key: &'static str, label: &'static str, kind: Kind, enabled: bool, action: fn(&mut State, &mut rune::Tx)) -> El {
    let (fill, ink) = match kind {
        Kind::Plain => (p.t.control_track, p.t.text),
        Kind::Primary => (p.accent, Color::WHITE),
        Kind::Danger => (p.danger, Color::WHITE),
    };
    let b = el().key(key).role("button").label(label).disabled(!enabled).h(30.0).px(space::S3).center().radius(radius::MD)
        .fill(if enabled { fill } else { fill.alpha(0.4) })
        .child(text(label).font(type_::LABEL).color(if enabled { ink } else { ink.alpha(0.5) }).a11y_hidden());
    if enabled { b.focusable(true).hover(fill.alpha(0.85)).press(p.t.press).on_press(action) } else { b }
}

fn mib(bytes: u64) -> String {
    format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
}

type Scene = (&'static str, fn(&mut State));

/// Headless snapshot states with made-up port and device data.
pub const SCENES: &[Scene] = &[
    ("detected", |s| demo_device(s)),
    ("backing-up", |s| {
        demo_device(s);
        s.busy = Some(crate::Busy {
            what: "Backing up full flash",
            progress: Some(xteink_core::device::Progress { step: Step::Reading, done: 6 << 20, total: 16 << 20 }),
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
    ("no-backup", |s| {
        demo_device(s);
        s.guard = Some(Err("No verified backup of device AA:BB:CC:DD:EE:FF. Back up this device before flashing.".into()));
    }),
];

fn demo_device(s: &mut State) {
    use xteink_core::ports::UsbPortInfo;
    let usb = |vid, pid, product: &str| UsbPortInfo { vid, pid, serial_number: None, manufacturer: None, product: Some(product.into()) };
    s.ports = vec![
        Port { name: "/dev/cu.usbmodem1101".into(), usb: usb(0x303A, 0x1001, "USB JTAG/serial debug unit") },
        Port { name: "/dev/cu.usbserial-0001".into(), usb: usb(0x10C4, 0xEA60, "CP2102") },
    ];
    s.selected = Some(0);
    s.device = Some(DeviceInfo {
        port: "/dev/cu.usbmodem1101".into(),
        chip: "esp32c3".into(),
        revision: Some("v0.4".into()),
        mac: "AA:BB:CC:DD:EE:FF".into(),
        flash_size: 16 << 20,
    });
    s.guard = Some(Ok("x4-aabbccddeeff-1766200000.bin".into()));
    s.notice = None;
}

fn demo_backup(mac: &str) -> Backup {
    let stem = format!("x4-{}-1766200000", mac.replace(':', "").to_lowercase());
    Backup {
        manifest_path: format!("/tmp/{stem}.json").into(),
        manifest: xteink_core::backup::Manifest {
            format: xteink_core::backup::MANIFEST_FORMAT,
            tool: "xteink-desktop 0.1.0".into(),
            created_unix: 1_766_200_000,
            chip: "esp32c3".into(),
            chip_revision: Some("v0.4".into()),
            mac: mac.into(),
            flash_size: 16 << 20,
            image: format!("{stem}.bin"),
            sha256: "0".repeat(64),
            md5: "0".repeat(32),
        },
    }
}
