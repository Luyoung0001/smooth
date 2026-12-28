//! The battery dock and the list behind it share the same order and levels.
use super::bar::battery_glyph;
use crate::state::{Act, Quick, State, What};
use crate::ui::{g, Ui};
use smooth_core::battery::Kind;
use smooth_core::color::{Color, Palette};
use smooth_core::i18n::{percent, span, tr};
use smooth_core::Rect;
use smooth_platform::power::Battery;

const SLOTS: usize = 4;
const SLOT: f32 = 40.0;
const HEADER: f32 = 36.0;
const ROW: f32 = 66.0;

struct Entry<'a> {
    name: &'a str,
    glyph: char,
    level: Option<u8>,
    pc: Option<Battery>,
}

impl Entry<'_> {
    fn color(&self, c: &Palette) -> Color {
        match self.level {
            None => c.dim,
            _ if self.pc.is_some_and(|b| b.plugged) => c.good,
            Some(0..=10) => c.bad,
            Some(11..=20) => c.warn,
            _ => c.accent,
        }
    }
    fn value(&self) -> String {
        self.level.map_or_else(|| "—".into(), percent)
    }
    fn status(&self) -> String {
        match self.pc {
            Some(b) if b.charging => tr("Charging").into(),
            Some(b) if b.plugged => tr("Plugged in").into(),
            Some(b) => b.minutes.map_or_else(|| tr("On battery").into(), |m| tr("{} left").replace("{}", &span(m as i64 * 60))),
            None if self.level.is_none() => "Battery unavailable".into(),
            None => "Bluetooth".into(),
        }
    }
}

fn entries(st: &State) -> impl Iterator<Item = Entry<'_>> {
    let pc = st.battery.map(|b| Entry { name: "This PC", glyph: battery_glyph(&b), level: Some(b.percent), pc: Some(b) });
    let devices = st.net.devices.iter().filter(|d| d.connected && st.net.bluetooth == Some(true)).map(|d| {
        let glyph = match d.kind {
            Kind::Mouse => g::MOUSE,
            Kind::Keyboard => g::KEYBOARD,
            Kind::Phone => g::PHONE,
            Kind::Audio => g::HEADPHONES,
            Kind::Other => g::BLUETOOTH,
        };
        Entry { name: &d.name, glyph, level: d.battery, pc: None }
    });
    pc.into_iter().chain(devices)
}

pub fn summary(st: &State) -> String {
    let items: Vec<_> = entries(st).map(|e| format!("{} {}", e.name, e.value())).collect();
    if items.is_empty() {
        "No batteries detected".into()
    } else {
        items.join(" · ")
    }
}

pub fn width(st: &State) -> f32 {
    let n = entries(st).count();
    12.0 + SLOT * n.clamp(1, SLOTS) as f32 + if n > SLOTS { 30.0 } else { 0.0 }
}

pub fn dock(ui: &mut Ui, r: Rect) {
    let mut area = r.inset(6.0, 0.0);
    let n = entries(ui.st).count();
    if n == 0 {
        ui.p.icon(g::BATTERY[0], area, 18.0, ui.c.dim);
        return;
    }
    for e in entries(ui.st).take(SLOTS) {
        let a = area.cut_left(SLOT);
        ui.p.icon(e.glyph, a.center(SLOT, 17.0).offset(0.0, -7.0), 15.0, e.color(&ui.c));
        ui.center(&e.value(), a.center(SLOT, 16.0).offset(0.0, 8.0), 11.5, 600, ui.c.text);
    }
    if n > SLOTS {
        ui.center(&format!("+{}", n - SLOTS), area, 12.0, 600, ui.c.dim);
    }
}

pub fn height(st: &State) -> f32 {
    let n = entries(st).count();
    HEADER + if n == 0 { 112.0 } else { ROW * n as f32 - 6.0 }
}

pub fn panel(ui: &mut Ui, mut a: Rect) {
    let mut header = a.cut_top(HEADER);
    header.h = 26.0;
    ui.icon_button(header.cut_right(28.0), g::BLUETOOTH, "Bluetooth", Act::Open(What::Quick(Quick::Bluetooth)));
    ui.text("Battery Dock", header, 16.0, 600, ui.c.text);
    let n = entries(ui.st).count();
    if n == 0 {
        let sub = if ui.st.net.bluetooth == Some(false) { tr("Bluetooth is off") } else { "Connect a Bluetooth device to see its charge." };
        ui.empty(a, g::BATTERY[0], "No batteries detected", sub);
    } else {
        ui.out.body = Some((a, ROW * n as f32 - 6.0));
    }
}

pub fn list(ui: &mut Ui, mut a: Rect) {
    let c = ui.c;
    for e in entries(ui.st) {
        let r = a.cut_top(ROW - 6.0);
        a.cut_top(6.0);
        ui.card(r);
        let mut q = r.inset(13.0, 0.0);
        let icon = q.cut_left(38.0);
        let col = e.color(&c);
        ui.p.ring(icon.cx(), icon.cy(), 17.0, 3.0, e.level.unwrap_or(0) as f32 / 100.0, col, c.track);
        ui.p.icon(e.glyph, icon, 17.0, c.text);
        q.cut_left(12.0);
        ui.right(&e.value(), q.cut_right(62.0), 17.0, 600, if e.level.is_some_and(|n| n <= 20) { col } else { c.text });
        let status = e.status();
        ui.text(e.name, q.center(q.w, 20.0).offset(0.0, -9.0), 13.5, 600, c.text);
        ui.text(&status, q.center(q.w, 18.0).offset(0.0, 10.0), 12.0, 400, c.dim);
        let to = if e.pc.is_some() { Quick::Power } else { Quick::Bluetooth };
        ui.spot(r, e.name, 16.0, Act::Open(What::Quick(to))).detail = format!("{status} {}", e.value());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_core::battery::Bluetooth;

    #[test]
    fn dock_limits_width_but_keeps_all_connected_devices_in_details() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.net.bluetooth = Some(true);
        assert_eq!(entries(&st).count(), 0);
        st.battery = Some(Battery { percent: 97, charging: false, plugged: true, saver: false, minutes: None });
        st.net.devices = vec![Bluetooth { name: "Mouse".into(), connected: true, kind: Kind::Mouse, battery: None }; 6];
        st.net.devices[0].connected = false;
        st.net.devices[1].battery = Some(0);
        let all: Vec<_> = entries(&st).collect();
        assert_eq!(all.len(), 6);
        assert!(all[0].pc.is_some());
        assert_eq!((all[1].glyph, all[1].level), (g::MOUSE, Some(0)));
        assert_eq!(all[2].value(), "—");
        assert!(width(&st) < 210.0);
        assert!(height(&st) > ROW * 6.0);
        st.net.bluetooth = Some(false);
        assert_eq!(entries(&st).count(), 1);
    }
}
