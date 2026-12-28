//! Tünek: ekranın üstünde duran hafif bir ada.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod action;
mod app;
mod config;
mod dock;
mod drag;
mod hotkey;
mod i18n;
mod island;
mod licenses;
mod panels;
mod render;
mod services;
mod settings;
mod setup;
mod shell;
mod store;
mod tour;
mod tray;
mod ui;
mod watch;
mod welcome;
mod winkey;
mod winver;

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
use windows::core::{HSTRING, w};

/// Çalışma adı; görünen her yer buradan alır.
pub const APP_NAME: &str = "Tünek";

fn main() {
    let mut args = std::env::args_os().skip(1);
    if args.next().is_some_and(|a| a == dock::taskbar::WATCHDOG) {
        let pid = args.next().and_then(|p| p.to_str()?.parse().ok());
        if let (Some(pid), Some(dir)) = (pid, args.next()) {
            dock::taskbar::watch(pid, dir.as_ref());
        }
        return;
    }
    unsafe {
        let _ = SetCurrentProcessExplicitAppUserModelID(setup::APP_ID);
    }
    if winver::build() < winver::OLDEST {
        return fail("Windows 10 sürüm 2004 veya daha yenisi gerekiyor.");
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Some(task) = setup::task(&std::env::current_exe().unwrap_or_default(), &args) {
        i18n::set_english(!i18n::windows_is_turkish());
        return setup::run(task);
    }
    // Program bitene kadar tutulur: aynı anda tek kopya çalışır.
    let _one = unsafe { CreateMutexW(None, false, w!("Local\\Tunek.Tek")) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        // İkinci açılış, çalışan kopyanın ayarlarını öne getirir.
        return app::show_running();
    }
    if let Err(e) = app::run(args.iter().any(|a| a == setup::TOUR)) {
        fail(&format!("Tünek başlatılamadı.\n{e}"));
    }
}

fn fail(text: &str) {
    unsafe {
        MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(APP_NAME), MB_ICONERROR);
    }
}
