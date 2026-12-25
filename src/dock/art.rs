//! Tünek'in kendi uygulama simgeleri: aynı karo, uygulamanın rengi, sade bir
//! işaret. Resmî logolar kopyalanmaz. Listede olmayanlar kendi simgesiyle çıkar.
//!
//! Çizimler 48'lik karede SVG'dir; Direct2D çizer, her boyda net kalır.

use super::apps::Id;
use crate::island::layout::Rect;
use crate::ui::painter::Painter;
use std::cell::RefCell;
use std::collections::HashMap;
use windows::Win32::Graphics::Direct2D::Common::D2D_SIZE_F;
use windows::Win32::Graphics::Direct2D::{ID2D1DeviceContext5, ID2D1SvgDocument};
use windows::Win32::UI::Shell::SHCreateMemStream;
use windows::core::{Error, Interface, Result};
use windows_numerics::Matrix3x2;

pub struct Art {
    /// Program dosyasının adı veya `~` ile başlıyorsa Windows kimliğinin parçası.
    keys: &'static [&'static str],
    /// Karonun üst ve alt rengi.
    tile: (&'static str, &'static str),
    /// `@w` beyaz, `@h` soluk beyaz dolgu; `@s` beyaz, `@t` soluk çizgi; `@k` karo rengi.
    mark: &'static str,
}

const fn art(keys: &'static [&'static str], top: &'static str, bottom: &'static str, mark: &'static str) -> Art {
    Art { keys, tile: (top, bottom), mark }
}

const PROMPT: &str = r##"<path @s d="M13 16l8 8-8 8"/><path @t d="M25 33h10"/>"##;
const PAD: &str = r##"<path @w fill-rule="evenodd" d="M17 15h14c5 0 7 7 7 13 0 4-1 6-3.5 6-3 0-4-5-6.5-5h-8c-2.5 0-3.5 5-6.5 5-2.5 0-3.5-2-3.5-6 0-6 2-13 7-13zM17 18.5v2h-2v3h2v2h3v-2h2v-3h-2v-2zM30 19.5a2.5 2.5 0 1 0 .01 5a2.5 2.5 0 1 0-.01-5z"/>"##;
const LAYERS: &str = r##"<path @w d="M17 9h14v5.5L26.5 20v2.5h-5V20L17 14.5z"/><rect @w x="17" y="25" width="14" height="3.6" rx="1.8"/><rect @h x="14" y="30" width="20" height="3.6" rx="1.8"/><rect @w x="11" y="35" width="26" height="3.6" rx="1.8"/>"##;
const NOTE: &str = r##"<path @s d="M20 32V16l14-3v16"/><circle @w cx="16.5" cy="32" r="4.5"/><circle @w cx="30.5" cy="29" r="4.5"/>"##;
const ENVELOPE: &str = r##"<rect @w x="10" y="14" width="28" height="20" rx="4"/><path fill="none" stroke="@k" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round" d="M14 19l10 7.5L34 19"/>"##;

pub static ALL: &[Art] = &[
    art(&["explorer", "~microsoft.windows.explorer"], "#FFD05A", "#F08C00",
        r##"<path @h d="M10 17a3 3 0 0 1 3-3h7l4 4h11a3 3 0 0 1 3 3v3H10z"/><path @w d="M10 22h28v10a3 3 0 0 1-3 3H13a3 3 0 0 1-3-3z"/>"##),
    art(&["firefox"], "#FF9F2E", "#D81E6B",
        r##"<path @w fill-rule="evenodd" d="M25 9c1 5 8 7 11 13 3.5 8-3 16-12 16S10.5 32 10.5 25c0-4 1.5-7 4-9.5 0 2.5 1 4 2.5 5C18 16 21 12 25 9zM17.5 26.5a6.5 6.5 0 1 0 13 0a6.5 6.5 0 1 0-13 0z"/><circle @h cx="24" cy="26.5" r="3.5"/>"##),
    art(&["claude", "~claude_"], "#EC9270", "#BD5233",
        r##"<path fill="none" stroke="#fff" stroke-width="3.6" stroke-linecap="round" d="M24 11v26M12.7 17.5l22.6 13M12.7 30.5l22.6-13"/><path @t d="M17.5 12.7l13 22.6M30.5 12.7l-13 22.6M11 24h26"/>"##),
    art(&["whatsapp", "whatsapp.root", "~whatsappdesktop"], "#56E389", "#0C9A4C",
        r##"<path @s d="M24 11.5a12.5 12.5 0 1 1-6.3 23.3L11.5 36.5l1.8-6A12.5 12.5 0 0 1 24 11.5z"/><path @w d="M20.3 17.5l2 3.7-1.5 1.9c.9 1.9 2.2 3.2 4.1 4.1l1.9-1.5 3.7 2c-.2 2.1-1.6 3.2-3.6 3.1-5.2-.6-9.1-4.5-9.7-9.7-.1-2 1-3.4 3.1-3.6z"/>"##),
    art(&["elegoo-slicer", "elegooslicer"], "#5C9BFF", "#1F3FD0", LAYERS),
    art(&["orca-slicer", "orcaslicer", "~orcaslicer"], "#3FD6C2", "#0B6E74", LAYERS),
    art(&["bambu-studio", "prusa-slicer", "ultimaker-cura", "creality_print"], "#5FD884", "#14803F", LAYERS),
    art(&["duckduckgo", "~duckduckgo"], "#FF8B5E", "#D2331A",
        r##"<path @w d="M22 10a9 9 0 0 1 9 9c0 3-1.5 4.5-1.5 7.5C29.5 31 33 32 33 38H14c0-6 1.5-9 .5-13-.8-2-1.5-4-1.5-6a9 9 0 0 1 9-9z"/><path fill="#FFC933" d="M28 19.5h8.5c1.5 0 2 1.8.8 2.6-2.3 1.5-5.3 2.2-9.3 2.2z"/><circle fill="#7A1D0C" cx="25" cy="18" r="1.9"/>"##),
    art(&["code", "vscodium", "~microsoft.visualstudiocode"], "#4DB8FF", "#0862BD",
        r##"<path @s d="M17.5 16l-7.5 8 7.5 8M30.5 16l7.5 8-7.5 8"/><path @t d="M27 13.5l-6 21"/>"##),
    art(&["cmd", "windowsterminal", "conhost", "wt", "~microsoft.windowsterminal"], "#5A6475", "#1B2029", PROMPT),
    art(&["powershell", "pwsh"], "#6A97F0", "#1D3C91", PROMPT),
    art(&["powershell_ise"], "#4FD3DA", "#0D6675", PROMPT),
    art(&["ubuntu", "wsl", "~canonicalgrouplimited"], "#FF8652", "#C2340F", PROMPT),
    art(&["git-bash", "mintty", "git-gui"], "#FF8A66", "#CE3A1D",
        r##"<path @s d="M17 17v14M17 27c0-4 14-1 14-7"/><circle @w cx="17" cy="14" r="4"/><circle @w cx="17" cy="34" r="4"/><circle @w cx="31" cy="17" r="4"/>"##),
    art(&["python", "pythonw", "py", "idle"], "#5FA4E0", "#23527F",
        r##"<path fill="none" stroke="#fff" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" d="M30 19v-3a4 4 0 0 0-4-4h-4a4 4 0 0 0-4 4v3.5h6M18 19.5h-2a4 4 0 0 0-4 4V27"/><path fill="none" stroke="#FFD43B" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" d="M18 29v3a4 4 0 0 0 4 4h4a4 4 0 0 0 4-4v-3.5h-6M30 28.5h2a4 4 0 0 0 4-4V21"/>"##),
    art(&["blender", "blender-launcher"], "#FFB04D", "#DB5F00",
        r##"<path @s d="M10.5 21H25M20 12l11 8.5M10.5 31.5L20 24"/><circle fill="none" stroke="#fff" stroke-width="4" cx="28" cy="27.5" r="8.5"/><circle @w cx="28" cy="27.5" r="3"/>"##),
    art(&["steam", "steamwebhelper"], "#4C86C2", "#101E33",
        r##"<path fill="none" stroke="#fff" stroke-width="5" stroke-linecap="round" d="M9 27l9 4 9-9"/><circle @w cx="18" cy="31" r="5"/><circle fill="none" stroke="#fff" stroke-width="3.5" cx="30" cy="18" r="6.5"/><circle @h cx="30" cy="18" r="2.5"/>"##),
    art(&["discord"], "#8B98FF", "#3D48CC",
        r##"<path @w fill-rule="evenodd" d="M15 14.5c6-2.5 12-2.5 18 0 3.5 5 5 10.5 4.5 16.5-2 2-4 3-6.5 3.5l-2-3.5H19l-2 3.5c-2.5-.5-4.5-1.5-6.5-3.5-.5-6 1-11.5 4.5-16.5zM19.5 20.5a3 3.3 0 1 0 .01 6.6a3 3.3 0 1 0-.01-6.6zM28.5 20.5a3 3.3 0 1 0 .01 6.6a3 3.3 0 1 0-.01-6.6z"/>"##),
    art(&["capcut"], "#4B515C", "#0D0F13",
        r##"<path fill="none" stroke="#fff" stroke-width="4" stroke-linecap="round" stroke-linejoin="round" d="M30 14H16a4 4 0 0 0-4 4l24 12M30 34H16a4 4 0 0 1-4-4l24-12"/>"##),
    art(&["fusion360", "fusionlauncher"], "#FFA04D", "#CF430B",
        r##"<path @w d="M24 10l12 6.5L24 23l-12-6.5z"/><path @h d="M11 19.5L22.5 26v12L11 31.5z"/><path fill="#fff" fill-opacity=".82" d="M37 19.5L25.5 26v12L37 31.5z"/>"##),
    art(&["msedge"], "#3FDCC0", "#0A55BF",
        r##"<path fill="none" stroke="#fff" stroke-width="4.5" stroke-linecap="round" d="M11.5 27C11 18 17 12 24.5 12 32 12 36.5 17 36.5 22c0 3.5-2.5 5.5-6 5.5H23"/><path fill="none" stroke="#fff" stroke-opacity=".6" stroke-width="4.5" stroke-linecap="round" d="M19.5 24c-2 7 4 13 12.5 10.5"/>"##),
    art(&["chrome"], "#5B6577", "#222833",
        r##"<g fill="none" stroke-width="7"><path stroke="#F2574B" d="M14 18.25A11.5 11.5 0 0 1 34 18.25"/><path stroke="#FFCB3D" d="M34 18.25A11.5 11.5 0 0 1 24 35.5"/><path stroke="#3DBB62" d="M24 35.5A11.5 11.5 0 0 1 14 18.25"/></g><circle @w cx="24" cy="24" r="7"/><circle fill="#3E86F5" cx="24" cy="24" r="4.8"/>"##),
    art(&["brave"], "#FF9558", "#D92D14",
        r##"<path @w fill-rule="evenodd" d="M24 9.5l5 2h5l2.5 5-1.5 11c-1 5-6 8-11 11-5-3-10-6-11-11l-1.5-11 2.5-5h5zM17 19l3 5 4 2 4-2 3-5-4.5 1.5h-5zM21 30l3 2.5 3-2.5z"/>"##),
    art(&["opera", "opera_gx"], "#FF6B6B", "#B80F24", r##"<ellipse fill="none" stroke="#fff" stroke-width="5" cx="24" cy="24" rx="9.5" ry="11.5"/>"##),
    art(&["spotify", "~spotifyab"], "#4BE886", "#0A8F42",
        r##"<g fill="none" stroke="#fff" stroke-linecap="round"><path stroke-width="4.4" d="M12 18.5c8.5-2.5 17-1.7 24 2.2"/><path stroke-width="3.8" d="M13.5 25.5c7-2 14-1.3 19.8 2"/><path stroke-width="3.2" d="M15 32c5.5-1.5 11-1 15.5 1.6"/></g>"##),
    art(&["notepad", "~windowsnotepad"], "#7DD0FF", "#1F72D6",
        r##"<path @w d="M16 10h12l7 7v18a3 3 0 0 1-3 3H16a3 3 0 0 1-3-3V13a3 3 0 0 1 3-3z"/><path fill="none" stroke="@k" stroke-width="2.8" stroke-linecap="round" d="M18.5 21h11M18.5 26.5h11M18.5 32h6"/>"##),
    art(&["photos", "~microsoft.windows.photos"], "#6CC4FF", "#3450D0",
        r##"<circle @h cx="32" cy="16.5" r="4"/><path @w d="M10 32.5l8.2-12c.8-1.2 2.4-1.2 3.2 0L27 28l2.8-3.5c.8-1 2.2-1 3 0L38 32c1 1.5 0 3.5-1.9 3.5H11.8c-1.9 0-2.9-1.5-1.8-3z"/>"##),
    art(&["~windowsstore"], "#58CBFF", "#0A5CB5",
        r##"<path @s d="M19 19v-3a5 5 0 0 1 10 0v3"/><path @w d="M12 18h24l-1.4 16a3 3 0 0 1-3 2.8H16.4a3 3 0 0 1-3-2.8z"/><g fill="@k"><rect x="18.5" y="22.5" width="4.8" height="4.8" rx=".8"/><rect x="24.7" y="22.5" width="4.8" height="4.8" rx=".8"/><rect x="18.5" y="28.7" width="4.8" height="4.8" rx=".8"/><rect x="24.7" y="28.7" width="4.8" height="4.8" rx=".8"/></g>"##),
    art(&["systemsettings", "~immersivecontrolpanel"], "#97A2B5", "#434B5A",
        r##"<g fill="none" stroke="#fff"><path stroke-width="5" stroke-linecap="round" d="M24 11.5v25M11.5 24h25M15.2 15.2l17.6 17.6M32.8 15.2L15.2 32.8"/></g><circle @w cx="24" cy="24" r="9.5"/><circle fill="@k" cx="24" cy="24" r="4.5"/>"##),
    art(&["calculatorapp", "calc", "~windowscalculator"], "#63D3C2", "#16707A",
        r##"<rect @w x="13" y="10" width="22" height="28" rx="4"/><g fill="@k"><rect x="17" y="14" width="14" height="6" rx="1.5"/><circle cx="19" cy="26" r="2"/><circle cx="24" cy="26" r="2"/><circle cx="29" cy="26" r="2"/><circle cx="19" cy="32" r="2"/><circle cx="24" cy="32" r="2"/><circle cx="29" cy="32" r="2"/></g>"##),
    art(&["winword"], "#68ABFF", "#1845AA", r##"<path fill="none" stroke="#fff" stroke-width="4" stroke-linecap="round" stroke-linejoin="round" d="M11 15l6 18 7-15 7 15 6-18"/>"##),
    art(&["excel"], "#55D48C", "#0B6B38",
        r##"<rect @s x="11.5" y="13" width="25" height="22" rx="3.5"/><path @t d="M12 20.5h24M12 27.7h24M21 13.5v21"/>"##),
    art(&["powerpnt"], "#FF9B70", "#B93616",
        r##"<path @w d="M22 14.5a11.5 11.5 0 1 0 11.5 11.5H22z"/><path @h d="M26 10a12 12 0 0 1 12 12H26z"/>"##),
    art(&["outlook", "olk", "~outlookforwindows"], "#5CBCFF", "#0956AB", ENVELOPE),
    art(&["thunderbird", "~windowslive.mail"], "#7FA7FF", "#2B49B8", ENVELOPE),
    art(&["onenote"], "#C79DFF", "#5F27A6",
        r##"<rect @w x="12" y="11" width="21" height="26" rx="3.5"/><g @h><rect x="34.5" y="13" width="4" height="6" rx="1.5"/><rect x="34.5" y="21" width="4" height="6" rx="1.5"/><rect x="34.5" y="29" width="4" height="6" rx="1.5"/></g><path fill="none" stroke="@k" stroke-width="3" stroke-linecap="round" stroke-linejoin="round" d="M18.5 29.5v-11l8 11v-11"/>"##),
    art(&["ms-teams", "teams", "~msteams"], "#8F96FF", "#3F3FA8",
        r##"<circle @w cx="20" cy="16" r="5"/><path @w d="M11 24h18v6a9 8 0 0 1-18 0z"/><circle @h cx="32" cy="18" r="3.8"/><path @h d="M31.5 24H38v5.5a6 6 0 0 1-7 6 11 11 0 0 0 .5-3z"/>"##),
    art(&["zoom"], "#64A8FF", "#1552D8", r##"<rect @w x="10" y="16" width="19" height="16" rx="4.5"/><path @h d="M31 22l7-4.5v13L31 26z"/>"##),
    art(&["slack"], "#7A4A80", "#33103A",
        r##"<g fill="none" stroke-width="5" stroke-linecap="round"><path stroke="#4CC9F0" d="M12.5 19.5H21"/><path stroke="#3DDC97" d="M28.5 12.5V21"/><path stroke="#FFC857" d="M27 28.5h8.5"/><path stroke="#FF5C8A" d="M19.5 27v8.5"/></g>"##),
    art(&["telegram", "~telegram"], "#6BD3FF", "#1576C6", r##"<path @w d="M10.5 23L36 12.5c1.2-.5 2.2.4 1.9 1.7L33.5 34c-.3 1.3-1.6 1.7-2.7 1l-7-5z"/><path @h d="M16 26l14-8.5-9 10.5-1 7.5z"/>"##),
    art(&["chatgpt", "codex", "~openai.codex", "~openai.chatgpt"], "#5FDDBB", "#0A6A55",
        r##"<g fill="none" stroke="#fff" stroke-width="3"><ellipse cx="24" cy="24" rx="13" ry="5.8"/><ellipse cx="24" cy="24" rx="13" ry="5.8" transform="rotate(60 24 24)"/><ellipse cx="24" cy="24" rx="13" ry="5.8" transform="rotate(120 24 24)"/></g>"##),
    art(&["copilot", "m365copilot", "~microsoftofficehub", "~microsoft.copilot"], "#5BC8FF", "#9A3FE0",
        r##"<path @w d="M22 11c1.5 8.5 5 12 13.5 13.5C27 26 23.5 29.5 22 38c-1.5-8.5-5-12-13.5-13.5C17 23 20.5 19.5 22 11z"/><path @h d="M34 9.5c.7 3.5 2 4.8 5.5 5.5-3.5.7-4.8 2-5.5 5.5-.7-3.5-2-4.8-5.5-5.5 3.5-.7 4.8-2 5.5-5.5z"/>"##),
    art(&["antigravity"], "#78B4FF", "#6D3FE0",
        r##"<path fill="none" stroke="#fff" stroke-width="5" stroke-linecap="round" stroke-linejoin="round" d="M11.5 35.5C18 32 19 13 24 13s6 19 12.5 22.5"/>"##),
    art(&["obs64", "obs32"], "#6B7384", "#1A1D24", r##"<circle fill="none" stroke="#fff" stroke-width="3.6" cx="24" cy="24" r="12"/><circle fill="#FF5A5A" cx="24" cy="24" r="6"/>"##),
    art(&["vlc"], "#FFB24A", "#E05A00",
        r##"<path @w d="M22 10h4l2.2 7h-8.4z"/><path @h d="M19.3 18.5h9.4l1.6 5.5H17.7z"/><path @w d="M17.2 25.5h13.6L32.5 31h-17zM12 32.5h24a2 2 0 0 1 2 2V36a2 2 0 0 1-2 2H12a2 2 0 0 1-2-2v-1.5a2 2 0 0 1 2-2z"/>"##),
    art(&["itunes", "applemusic", "~appleinc.applemusic"], "#FF86B0", "#C71F62", NOTE),
    art(&["wmplayer", "microsoft.media.player", "~zunemusic", "~zunevideo"], "#FFC061", "#EA5526",
        r##"<path @w d="M17 13.5c0-1.9 2-3 3.6-2L36 21.9c1.5 1 1.5 3.2 0 4.2L20.6 36.5c-1.6 1-3.6-.1-3.6-2z"/>"##),
    art(&["epicgameslauncher"], "#5C616C", "#121418", PAD),
    art(&["eadesktop", "ealauncher"], "#FF7A6B", "#B3152B", PAD),
    art(&["xboxpcapp", "~gamingapp", "~xboxapp"], "#6EDB6A", "#0D6B12", PAD),
    art(&["studio64"], "#6CE89A", "#167A4B",
        r##"<path @s d="M17 18l-3.5-5.5M31 18l3.5-5.5"/><path @w fill-rule="evenodd" d="M11 32a13 13 0 0 1 26 0c0 1.5-.8 2-2 2H13c-1.2 0-2-.5-2-2zM18.5 24.5a2.2 2.2 0 1 0 .01 4.4a2.2 2.2 0 1 0-.01-4.4zM29.5 24.5a2.2 2.2 0 1 0 .01 4.4a2.2 2.2 0 1 0-.01-4.4z"/>"##),
    art(&["arduino ide", "arduino", "~arduinoide"], "#3BD1CC", "#006A70",
        r##"<path fill="none" stroke="#fff" stroke-width="3.6" stroke-linejoin="round" d="M24 24c-3-5-5-7-8-7a7 7 0 0 0 0 14c3 0 5-2 8-7s5-7 8-7a7 7 0 0 1 0 14c-3 0-5-2-8-7z"/><path fill="none" stroke="#fff" stroke-width="2.2" stroke-linecap="round" d="M13.5 24h4.5M29.8 24h4.5M32 21.8v4.4"/>"##),
    art(&["mspaint", "~microsoft.paint", "~microsoft.mspaint"], "#FFA3C7", "#7A3FE0",
        r##"<path @w d="M24 10.5c8 0 14 5 14 12 0 5-3.5 7-7 7h-3c-2 0-2.8 1.5-2 3.2.9 2 .3 4.8-2.5 4.8C15.5 37.5 10 31.5 10 24s6-13.5 14-13.5z"/><circle fill="#FF5C7A" cx="17" cy="22" r="2.6"/><circle fill="#FFB52E" cx="23" cy="17" r="2.6"/><circle fill="#36B37E" cx="30.5" cy="19" r="2.6"/><circle fill="#4C7DFF" cx="17.5" cy="29" r="2.6"/>"##),
    art(&["snippingtool", "screenclippinghost", "~screensketch"], "#AFA2FF", "#4F35C4",
        r##"<path @s d="M12 18v-3a3 3 0 0 1 3-3h3M30 12h3a3 3 0 0 1 3 3v3M36 30v3a3 3 0 0 1-3 3h-3M18 36h-3a3 3 0 0 1-3-3v-3"/><rect @h x="18" y="18" width="12" height="12" rx="3"/>"##),
    art(&["taskmgr"], "#5FD9E3", "#12617F", r##"<path fill="none" stroke="#fff" stroke-width="3.8" stroke-linecap="round" stroke-linejoin="round" d="M10 25h6.5l4-11 6.5 20 4-9h7"/>"##),
    art(&["packettracer", "packettracer7"], "#4FC3E8", "#0B4F78",
        r##"<path @t d="M24 16L14.5 32h19z"/><circle @w cx="24" cy="15" r="5"/><circle @w cx="14.5" cy="32" r="5"/><circle @w cx="33.5" cy="32" r="5"/>"##),
    art(&["winrar", "7zfm"], "#B98BE8", "#4B2478",
        r##"<rect @w x="11" y="11" width="26" height="7.5" rx="2.5"/><rect @h x="11" y="20.3" width="26" height="7.5" rx="2.5"/><rect @w x="11" y="29.5" width="26" height="7.5" rx="2.5"/><rect fill="@k" x="21" y="14" width="6" height="20" rx="2"/><path @s d="M24 19v10"/>"##),
    art(&["figma"], "#4A4F5A", "#15171C",
        r##"<path fill="#FF6B4A" d="M24 10v9.3h-4.6a4.65 4.65 0 0 1 0-9.3z"/><path fill="#FF9A7A" d="M24 10h4.6a4.65 4.65 0 0 1 0 9.3H24z"/><path fill="#A66BFF" d="M24 19.3v9.3h-4.6a4.65 4.65 0 0 1 0-9.3z"/><circle fill="#35B8FF" cx="28.7" cy="24" r="4.65"/><path fill="#2FD48A" d="M19.4 28.7H24v4.6a4.65 4.65 0 1 1-4.6-4.6z"/>"##),
    art(&["photoshop"], "#59B8FF", "#0A3468",
        r##"<path @w d="M24 10l14 7.5L24 25l-14-7.5z"/><path @t d="M11.5 24.5L24 31l12.5-6.5M11.5 31L24 37.5 36.5 31"/>"##),
    art(&["notion"], "#7C8088", "#24262B",
        r##"<rect @s x="12" y="11.5" width="24" height="25" rx="4"/><path @s d="M19 31V18l10 13V18"/>"##),
    art(&["~windowscamera"], "#7C8798", "#262C38",
        r##"<path @w fill-rule="evenodd" d="M19 13h10l2.5 4H35a3.5 3.5 0 0 1 3.5 3.5v11A3.5 3.5 0 0 1 35 35H13a3.5 3.5 0 0 1-3.5-3.5v-11A3.5 3.5 0 0 1 13 17h3.5zM24 19.5a6 6 0 1 0 0 12 6 6 0 0 0 0-12z"/><circle @h cx="24" cy="25.5" r="3.2"/>"##),
    art(&["~windowsalarms"], "#5AB4FF", "#123F9C",
        r##"<circle @s cx="24" cy="24" r="12.5"/><path @s d="M24 17v7.5l5 3"/>"##),
    art(&["~windowslive.calendar"], "#66B6FF", "#1450B4",
        r##"<rect @w x="11" y="13" width="26" height="24" rx="4"/><path @s d="M18 10.5v4M30 10.5v4"/><path fill="none" stroke="@k" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round" d="M15 20.5h18"/><g fill="@k"><circle cx="18" cy="26" r="2"/><circle cx="24" cy="26" r="2"/><circle cx="30" cy="26" r="2"/><circle cx="18" cy="31.5" r="2"/><circle cx="24" cy="31.5" r="2"/></g>"##),
    art(&["~windowsmaps"], "#62D69A", "#137A6B",
        r##"<path @w fill-rule="evenodd" d="M24 9.5a10 10 0 0 1 10 10c0 7-7 12-10 18.5-3-6.5-10-11.5-10-18.5a10 10 0 0 1 10-10zM24 15.5a4.2 4.2 0 1 0 0 8.4 4.2 4.2 0 0 0 0-8.4z"/>"##),
    art(&["~bingweather"], "#6CCBFF", "#2263C9",
        r##"<circle fill="#FFD04A" cx="31" cy="17.5" r="6"/><path @w d="M17 34.5a6.5 6.5 0 0 1-.6-13 8.5 8.5 0 0 1 16-1 7 7 0 0 1-.4 14z"/>"##),
    art(&["~windowssoundrecorder"], "#FF8E8E", "#B4203C",
        r##"<rect @w x="19" y="10" width="10" height="17" rx="5"/><path @s d="M14 23.5a10 10 0 0 0 20 0M24 34v4"/>"##),
    art(&["~microsoftstickynotes"], "#FFD95C", "#D98E00",
        r##"<path @w d="M14 11h20a3 3 0 0 1 3 3v13L27 37H14a3 3 0 0 1-3-3V14a3 3 0 0 1 3-3z"/><path fill="@k" d="M27 37v-7a3 3 0 0 1 3-3h7z"/>"##),
    art(&["~sechealthui"], "#6AB0FF", "#1D4FB0",
        r##"<path @w d="M24 9.5l12 4.5v9c0 8-5 12.5-12 15.5-7-3-12-7.5-12-15.5v-9z"/><path fill="none" stroke="@k" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round" d="M18.5 24l4 4 7-8"/>"##),
    art(&["onedrive"], "#5DBBFF", "#0B55B8",
        r##"<path @h d="M22 30l10-12a7 7 0 0 1 6 7 5 5 0 0 1-3 9z"/><path @w d="M16 34a6.5 6.5 0 0 1-.5-13 9 9 0 0 1 16.5 1c4 0 6 3 6 6s-2.5 6-6 6z"/>"##),
    art(&["control", "~microsoft.windows.controlpanel"], "#6E9BD6", "#27447A",
        r##"<path @t d="M12 16h24M12 24h24M12 32h24"/><circle @w cx="19" cy="16" r="4"/><circle @w cx="30" cy="24" r="4"/><circle @w cx="17" cy="32" r="4"/>"##),
    art(&["~microsoft.windows.computer"], "#68B4F2", "#1C4F96",
        r##"<rect @w x="10" y="12" width="28" height="18" rx="3"/><path @s d="M24 31v5M17.5 36.5h13"/>"##),
    art(&["~shell.rundialog"], "#8592A8", "#39424F",
        r##"<rect @h x="10" y="13" width="28" height="22" rx="4"/><path @s d="M20 19.5l5 4.5-5 4.5"/>"##),
    art(&["regedit"], "#5CC9D8", "#14607C",
        r##"<path @h d="M24 9.5l12 6v14l-12 8-12-8v-14z"/><path @w d="M24 9.5l12 6-12 6.5-12-6.5z"/>"##),
    art(&["mstsc", "~remotedesktop"], "#5EA9F5", "#1B4CA6",
        r##"<rect @w x="10" y="12" width="28" height="20" rx="3"/><path @s d="M17.5 37h13"/><path fill="none" stroke="@k" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round" d="M21 17.5l-4 4.5 4 4.5M27 17.5l4 4.5-4 4.5"/>"##),
    art(&["msaccess"], "#F0708A", "#9A1B34",
        r##"<ellipse @w cx="24" cy="15" rx="11" ry="4.5"/><path @w d="M13 19.5c4 4 18 4 22 0v5.5c-4 4-18 4-22 0z"/><path @h d="M13 28.5c4 4 18 4 22 0V33c-4 5-18 5-22 0z"/>"##),
    art(&["node"], "#7FD67A", "#2B7A34",
        r##"<path @s d="M24 10.5l11.5 6.7v13.6L24 37.5l-11.5-6.7V17.2z"/><circle @h cx="24" cy="24" r="4"/>"##),
    art(&["~yourphone"], "#5FC4F5", "#1A5CB8",
        r##"<rect @w x="15.5" y="9.5" width="17" height="29" rx="4"/><path fill="none" stroke="@k" stroke-width="2.8" stroke-linecap="round" stroke-linejoin="round" d="M22 33.5h4"/>"##),
    art(&["tunek"], "#FFC25A", "#C97A08",
        r##"<rect @w x="10" y="14" width="28" height="9" rx="4.5"/><rect @h x="13" y="30" width="22" height="6" rx="3"/>"##),
];

/// Tarayıcıyla kurulmuş siteler aynı dosyadan çalışır; onların simgesi kalır.
const BROWSERS: [&str; 3] = ["chrome", "msedge", "brave"];

pub fn find(id: &Id) -> Option<&'static Art> {
    let (exe, aumid) = (id.exe.to_lowercase(), id.aumid.to_lowercase());
    let file = exe.rsplit(['\\', '/']).next().unwrap_or_default();
    let stem = file.strip_suffix(".exe").unwrap_or(file);
    if BROWSERS.contains(&stem) && (aumid.contains('.') || aumid.contains("_crx")) {
        return None;
    }
    ALL.iter().find(|a| {
        a.keys.iter().any(|k| match k.strip_prefix('~') {
            Some(part) => aumid.contains(part),
            None => *k == stem,
        })
    })
}

const LINE: &str = r##"fill="none" stroke="#fff" stroke-width="3.6" stroke-linecap="round" stroke-linejoin="round""##;

impl Art {
    fn svg(&self) -> String {
        let (top, bottom) = self.tile;
        let mark = self.mark.replace("@w", r##"fill="#fff""##).replace("@h", r##"fill="#fff" fill-opacity=".58""##)
            .replace("@s", LINE).replace("@t", &format!(r#"{LINE} stroke-opacity=".58""#)).replace("@k", bottom);
        format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48"><defs><linearGradient id="z" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="{top}"/><stop offset="1" stop-color="{bottom}"/></linearGradient></defs><rect x="1" y="1" width="46" height="46" rx="13" fill="url(#z)"/><rect x="1.8" y="1.8" width="44.4" height="44.4" rx="12.2" fill="none" stroke="#fff" stroke-opacity=".22" stroke-width="1.6"/>{mark}</svg>"##
        )
    }
}

/// Çözülmüş çizimler; yalnızca bir kez görünenler.
#[derive(Default)]
pub struct Shelf(RefCell<HashMap<*const Art, ID2D1SvgDocument>>);

impl Shelf {
    pub fn draw(&self, p: &Painter, a: &'static Art, r: Rect) -> Result<()> {
        unsafe {
            let dc: ID2D1DeviceContext5 = p.dc.cast()?;
            let mut known = self.0.borrow_mut();
            let doc = match known.get(&(&raw const *a)) {
                Some(d) => d.clone(),
                None => {
                    let stream = SHCreateMemStream(Some(a.svg().as_bytes())).ok_or_else(Error::from_thread)?;
                    let d = dc.CreateSvgDocument(&stream, D2D_SIZE_F { width: 48.0, height: 48.0 })?;
                    known.insert(a, d.clone());
                    d
                }
            };
            let mut old = Matrix3x2::default();
            dc.GetTransform(&mut old);
            let k = r.w / 48.0;
            dc.SetTransform(&(Matrix3x2 { m11: k, m12: 0.0, m21: 0.0, m22: k, m31: r.x, m32: r.y } * old));
            dc.DrawSvgDocument(&doc);
            dc.SetTransform(&old);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has(aumid: &str, exe: &str, key: &str) -> bool {
        find(&Id { aumid: aumid.into(), exe: exe.into() }).is_some_and(|a| a.keys.contains(&key))
    }

    #[test]
    fn uygulamalar_taninir() {
        assert!(has("Microsoft.Windows.Explorer", "", "explorer"));
        assert!(has("308046B0AF4A39CB", r"C:\Program Files\Mozilla Firefox\Firefox.exe", "firefox"));
        assert!(has("5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App", r"C:\Windows\System32\ApplicationFrameHost.exe", "whatsapp"));
        assert!(has("Microsoft.VisualStudioCode", "", "code"));
        assert!(has("Claude_pzs8sxrjxfjjc!Claude", "", "claude"));
        assert!(find(&Id { aumid: String::new(), exe: r"C:\x\bilinmeyen.exe".into() }).is_none());
        assert!(find(&Id::default()).is_none());
    }

    #[test]
    fn tarayiciyla_kurulan_site_kendi_simgesinde_kalir() {
        assert!(has("MSEdge", r"C:\e\msedge.exe", "msedge"));
        assert!(find(&Id { aumid: "MSEdge.127.0.0.1_/.pencere.Default".into(), exe: r"C:\e\msedge.exe".into() }).is_none());
    }

    #[test]
    fn anahtarlar_tek_ve_kucuk_harf() {
        let mut k: Vec<_> = ALL.iter().flat_map(|a| a.keys).collect();
        assert!(k.iter().all(|k| **k == k.to_lowercase()));
        let n = k.len();
        k.sort();
        k.dedup();
        assert_eq!(k.len(), n);
        assert!(ALL.iter().all(|a| !a.svg().contains('@')));
    }
}
