//! Bluetooth endpoints and driver battery readings belong to physical device containers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    Mouse,
    Keyboard,
    Phone,
    Audio,
    #[default]
    Other,
}

impl Kind {
    pub fn category(category: &str) -> Self {
        match category {
            "Input.Mouse" => Self::Mouse,
            "Input.Keyboard" => Self::Keyboard,
            "Communication.Phone" | "Communication.SmartPhone" => Self::Phone,
            s if s.starts_with("Audio.") || s.contains("Headset") => Self::Audio,
            _ => Self::Other,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Bluetooth {
    pub name: String,
    pub connected: bool,
    pub kind: Kind,
    pub battery: Option<u8>,
}

pub struct Reading {
    pub container: Option<u128>,
    pub name: String,
    pub percent: u8,
}

pub fn devices(endpoints: Vec<(Option<u128>, Bluetooth)>, readings: &[Reading]) -> Vec<Bluetooth> {
    let mut paired: Vec<(Option<u128>, Bluetooth)> = Vec::new();
    for (id, device) in endpoints.into_iter().filter(|(_, d)| !d.name.is_empty()) {
        // Classic and LE can describe one peripheral. Two keyboards can share a name.
        if let Some((_, d)) = paired.iter_mut().find(|(key, d)| *key == id && (id.is_some() || d.name == device.name)) {
            d.connected |= device.connected;
            if d.kind == Kind::Other {
                d.kind = device.kind;
            }
        } else {
            paired.push((id, device));
        }
    }
    paired.sort_by_key(|(_, d)| (!d.connected, d.name.to_lowercase()));
    let mut out = Vec::with_capacity(paired.len());
    for (id, device) in &paired {
        let mut d = device.clone();
        if d.connected {
            let unique = paired.iter().filter(|(_, other)| other.name == d.name).count() == 1;
            d.battery = level_for(*id, &d.name, unique, readings);
        }
        out.push(d);
    }
    out
}

// A phone's hands-free service can report a different level. Prefer the device itself.
// When a driver omits the container, only an unambiguous exact name is safe.
fn level_for(id: Option<u128>, name: &str, unique: bool, readings: &[Reading]) -> Option<u8> {
    let mut best = 0;
    let mut level = None;
    for r in readings.iter().filter(|r| r.percent <= 100) {
        let score = match (id, r.container) {
            (Some(a), Some(b)) if a == b && name == r.name => 3,
            (Some(a), Some(b)) if a == b => 2,
            (Some(_), Some(_)) => continue,
            _ if unique && name == r.name => 1,
            _ => continue,
        };
        if score > best {
            best = score;
            level = Some(r.percent);
        } else if score == best && level != Some(r.percent) {
            level = None;
        }
    }
    level
}

#[cfg(test)]
mod tests {
    use super::*;

    fn endpoint(id: u128, name: &str, connected: bool) -> (Option<u128>, Bluetooth) {
        (Some(id), Bluetooth { name: name.into(), connected, ..Default::default() })
    }
    fn level(id: u128, name: &str, percent: u8) -> Reading {
        Reading { container: Some(id), name: name.into(), percent }
    }

    #[test]
    fn phone_wins_over_its_hands_free_service_in_either_order() {
        let mut levels = [level(1, "Phone", 41), level(1, "Phone Hands-Free", 100)];
        for _ in 0..2 {
            let all = devices(vec![endpoint(1, "Phone", false), endpoint(1, "Phone", true)], &levels);
            assert_eq!(all.len(), 1);
            assert_eq!(all[0].battery, Some(41));
            levels.reverse();
        }
    }

    #[test]
    fn no_crossed_readings_for_identical_names_or_disconnected_devices() {
        let endpoints = vec![endpoint(1, "Keys", true), endpoint(2, "Keys", true), endpoint(3, "Mouse", false)];
        let readings = [level(1, "Keys", 0), level(2, "Keys", 255), level(3, "Mouse", 75), level(4, "Keys", 90)];
        let all = devices(endpoints, &readings);
        assert_eq!(all.iter().map(|d| d.battery).collect::<Vec<_>>(), [Some(0), None, None]);
    }
}
