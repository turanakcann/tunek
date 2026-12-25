//! Genel kısayollar: "Ctrl+Alt+V" gibi yazılır ve Windows'a kaydedilir.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    pub key: u16,
}

/// Adı harf ve rakam olmayan tuşlar.
const NAMED: [(&str, VIRTUAL_KEY); 14] = [
    ("Space", VK_SPACE), ("Tab", VK_TAB), ("Enter", VK_RETURN), ("Insert", VK_INSERT), ("Home", VK_HOME),
    ("End", VK_END), ("PageUp", VK_PRIOR), ("PageDown", VK_NEXT), ("Left", VK_LEFT), ("Right", VK_RIGHT),
    ("Up", VK_UP), ("Down", VK_DOWN), ("<", VK_OEM_102), ("Pause", VK_PAUSE),
];

impl Hotkey {
    pub fn parse(s: &str) -> Option<Self> {
        let mut h = Self { ctrl: false, alt: false, shift: false, win: false, key: 0 };
        for part in s.split('+').map(str::trim) {
            match part.to_ascii_lowercase().as_str() {
                "ctrl" => h.ctrl = true,
                "alt" => h.alt = true,
                "shift" => h.shift = true,
                "win" => h.win = true,
                _ if h.key == 0 => h.key = key(part)?,
                _ => return None,
            }
        }
        h.valid().then_some(h)
    }

    /// Yalnız başına bir harf kısayol olamaz: yazı yazmayı bozar.
    pub fn valid(&self) -> bool {
        self.key != 0 && (self.ctrl || self.alt || self.win || (0x70..=0x87).contains(&self.key))
    }

    pub fn name(&self) -> String {
        let mut s = String::new();
        for (on, n) in [(self.ctrl, "Ctrl+"), (self.alt, "Alt+"), (self.shift, "Shift+"), (self.win, "Win+")] {
            if on {
                s += n;
            }
        }
        match self.key {
            k @ (0x30..=0x39 | 0x41..=0x5A) => s.push(k as u8 as char),
            k @ 0x70..=0x87 => s += &format!("F{}", k - 0x6F),
            k => s += NAMED.iter().find(|(_, v)| v.0 == k).map_or("?", |(n, _)| n),
        }
        s
    }

    /// Basılan tuş ve o an basılı duran değiştiricilerden.
    pub fn pressed(vk: u16) -> Option<Self> {
        let held = |k: VIRTUAL_KEY| unsafe { GetKeyState(k.0.into()) } < 0;
        let h = Self {
            ctrl: held(VK_CONTROL), alt: held(VK_MENU), shift: held(VK_SHIFT),
            win: held(VK_LWIN) || held(VK_RWIN), key: vk,
        };
        (h.valid() && h.name() != format!("{}?", h.name().trim_end_matches('?'))).then_some(h)
    }

    /// Başka bir program aynı kısayolu almışsa `false`.
    pub fn register(&self, hwnd: HWND, id: i32) -> bool {
        let mut m = MOD_NOREPEAT;
        for (on, f) in [(self.ctrl, MOD_CONTROL), (self.alt, MOD_ALT), (self.shift, MOD_SHIFT), (self.win, MOD_WIN)] {
            if on {
                m |= f;
            }
        }
        unsafe { RegisterHotKey(Some(hwnd), id, m, self.key.into()).is_ok() }
    }
}

fn key(s: &str) -> Option<u16> {
    let up = s.to_ascii_uppercase();
    if let [c @ (b'0'..=b'9' | b'A'..=b'Z')] = up.as_bytes() {
        return Some(u16::from(*c));
    }
    if let Some(n) = up.strip_prefix('F').and_then(|n| n.parse::<u16>().ok()) {
        return (1..=24).contains(&n).then_some(0x6F + n);
    }
    NAMED.iter().find(|(n, _)| n.eq_ignore_ascii_case(s)).map(|(_, v)| v.0)
}

pub fn unregister(hwnd: HWND, id: i32) {
    unsafe {
        let _ = UnregisterHotKey(Some(hwnd), id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yazilan_kisayol_aynen_doner() {
        for s in ["Alt+Space", "Ctrl+Shift+K", "Ctrl+Alt+F12", "Win+3", "F9"] {
            assert_eq!(Hotkey::parse(s).unwrap().name(), s);
        }
        assert_eq!(Hotkey::parse(" alt + space ").unwrap().name(), "Alt+Space");
    }

    #[test]
    fn yazmayi_bozacak_kisayol_olmaz() {
        for s in ["K", "Shift+K", "Ctrl", "", "Ctrl+Yok", "Ctrl+A+B"] {
            assert!(Hotkey::parse(s).is_none(), "{s}");
        }
    }
}
