//! Türkçe ve İngilizce. İki dil olduğu için metinler yan yana, yerinde durur.

use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Globalization::GetUserDefaultUILanguage;

static ENGLISH: AtomicBool = AtomicBool::new(false);

pub fn set_english(on: bool) {
    ENGLISH.store(on, Ordering::Relaxed);
}

pub fn english() -> bool {
    ENGLISH.load(Ordering::Relaxed)
}

pub fn t<T>(tr: T, en: T) -> T {
    if english() { en } else { tr }
}

pub fn windows_is_turkish() -> bool {
    const TURKISH: u16 = 0x1f;
    unsafe { GetUserDefaultUILanguage() & 0x3ff == TURKISH }
}
