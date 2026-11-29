//! Keyboard shortcuts from `[keys]`: "Ctrl+Shift+T" → virtual-key combos.

use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq)]
struct Combo {
    ctrl: bool,
    shift: bool,
    alt: bool,
    vk: u32,
}

#[derive(Default)]
pub struct Keymap(Vec<(Combo, String)>);

impl Keymap {
    pub fn from_config(keys: &BTreeMap<String, String>) -> Keymap {
        Keymap(keys.iter().filter_map(|(action, spec)| Some((parse(spec)?, action.clone()))).collect())
    }

    pub fn lookup(&self, ctrl: bool, shift: bool, alt: bool, vk: u32) -> Option<String> {
        let c = Combo { ctrl, shift, alt, vk };
        self.0.iter().find(|(k, _)| *k == c).map(|(_, a)| a.clone())
    }
}

fn parse(spec: &str) -> Option<Combo> {
    let mut c = Combo { ctrl: false, shift: false, alt: false, vk: 0 };
    for part in spec.split('+').map(str::trim) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => c.ctrl = true,
            "shift" => c.shift = true,
            "alt" => c.alt = true,
            key => c.vk = vk(key)?,
        }
    }
    (c.vk != 0).then_some(c)
}

fn vk(key: &str) -> Option<u32> {
    let b = key.as_bytes();
    if b.len() == 1 && (b[0].is_ascii_alphanumeric()) {
        return Some(b[0].to_ascii_uppercase() as u32);
    }
    if let Some(n) = key.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()) {
        if (1..=24).contains(&n) {
            return Some(0x6F + n);
        }
    }
    Some(match key {
        "tab" => 0x09,
        "enter" => 0x0D,
        "esc" | "escape" => 0x1B,
        "space" => 0x20,
        "pageup" => 0x21,
        "pagedown" => 0x22,
        "end" => 0x23,
        "home" => 0x24,
        "left" => 0x25,
        "up" => 0x26,
        "right" => 0x27,
        "down" => 0x28,
        "delete" => 0x2E,
        "comma" | "," => 0xBC,
        "period" | "." => 0xBE,
        "minus" | "-" => 0xBD,
        "equal" | "plus" | "=" => 0xBB,
        "slash" | "/" => 0xBF,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_combos() {
        let mut m = BTreeMap::new();
        m.insert("new_tab".to_string(), "Ctrl+T".to_string());
        m.insert("reopen".to_string(), "ctrl+shift+t".to_string());
        m.insert("settings".to_string(), "Ctrl+Comma".to_string());
        m.insert("fs".to_string(), "F11".to_string());
        m.insert("off".to_string(), String::new());
        let k = Keymap::from_config(&m);
        assert_eq!(k.lookup(true, false, false, 'T' as u32).as_deref(), Some("new_tab"));
        assert_eq!(k.lookup(true, true, false, 'T' as u32).as_deref(), Some("reopen"));
        assert_eq!(k.lookup(true, false, false, 0xBC).as_deref(), Some("settings"));
        assert_eq!(k.lookup(false, false, false, 0x7A).as_deref(), Some("fs"));
        assert_eq!(k.lookup(false, false, false, 'T' as u32), None);
    }
}
