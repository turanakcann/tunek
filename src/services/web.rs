//! Özel sekmelerin okuduğu adresler (yalnızca sekme açıkken) ve güncelleme.

use super::Bell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::Win32::Networking::WinHttp::*;
use windows::core::{HSTRING, PCWSTR, w};

#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Json(Arc<serde_json::Value>),
    /// Kimse dinlemiyor.
    Closed,
    /// Sunucu başka bir kod döndü.
    Status(u32),
    /// JSON değil veya çok büyük.
    Unreadable,
}

/// Bundan büyük yanıt okunmaz.
const LARGEST: usize = 1024 * 1024;

pub struct Web {
    answers: Arc<Mutex<HashMap<String, Answer>>>,
    /// Bırakılınca iş parçacığı uyanıp biter.
    _stop: Sender<()>,
}

impl Web {
    pub fn start(mut addresses: Vec<String>, every: Duration, bell: Bell) -> Self {
        addresses.sort();
        addresses.dedup();
        let answers = Arc::new(Mutex::new(HashMap::new()));
        let (stop, inbox) = channel::<()>();
        let out = answers.clone();
        let _ = std::thread::Builder::new().name("adresler".into()).stack_size(512 * 1024).spawn(move || {
            loop {
                for a in &addresses {
                    let r = get(a);
                    let new = out.lock().map(|mut o| o.insert(a.clone(), r.clone()) != Some(r)).unwrap_or(false);
                    if !matches!(inbox.try_recv(), Err(std::sync::mpsc::TryRecvError::Empty)) {
                        return;
                    }
                    if new {
                        bell.ring(0);
                    }
                }
                if inbox.recv_timeout(every) != Err(RecvTimeoutError::Timeout) {
                    return;
                }
            }
        });
        Self { answers, _stop: stop }
    }

    pub fn answer(&self, address: &str) -> Option<Answer> {
        self.answers.lock().ok()?.get(address).cloned()
    }
}

/// WinHTTP tutamacı; bırakılınca kapanır.
struct Handle(*mut c_void);

impl Handle {
    fn new(h: *mut c_void) -> Option<Self> {
        (!h.is_null()).then_some(Self(h))
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

pub fn get(address: &str) -> Answer {
    match bytes(address, LARGEST, |_| {}) {
        Some((200..=299, body)) => match serde_json::from_slice(&body) {
            Ok(v) => Answer::Json(Arc::new(v)),
            Err(_) => Answer::Unreadable,
        },
        Some((code, _)) => Answer::Status(code),
        None => Answer::Closed,
    }
}

/// Durum kodu ve gövde. `largest`'tan uzun gövde boş döner; `step` inen baytı söyler.
pub fn bytes(address: &str, largest: usize, step: impl FnMut(usize)) -> Option<(u32, Vec<u8>)> {
    unsafe { fetch(address, largest, step) }
}

unsafe fn fetch(address: &str, largest: usize, mut step: impl FnMut(usize)) -> Option<(u32, Vec<u8>)> {
    unsafe {
        let wide: Vec<u16> = address.encode_utf16().collect();
        let mut parts = URL_COMPONENTS {
            dwStructSize: size_of::<URL_COMPONENTS>() as u32,
            dwHostNameLength: u32::MAX, dwUrlPathLength: u32::MAX, dwExtraInfoLength: u32::MAX,
            ..Default::default()
        };
        WinHttpCrackUrl(&wide, 0, &mut parts).ok()?;
        let text = |p: windows::core::PWSTR, n: u32| if p.is_null() { String::new() } else { String::from_utf16_lossy(std::slice::from_raw_parts(p.0, n as usize)) };
        let host = text(parts.lpszHostName, parts.dwHostNameLength);
        let path = text(parts.lpszUrlPath, parts.dwUrlPathLength) + &text(parts.lpszExtraInfo, parts.dwExtraInfoLength);
        // Bu bilgisayar için ara sunucu aranmaz; arama saniyeler sürebilir.
        let here = matches!(host.as_str(), "localhost" | "127.0.0.1" | "[::1]");
        let access = if here { WINHTTP_ACCESS_TYPE_NO_PROXY } else { WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY };
        let session = Handle::new(WinHttpOpen(w!("Tunek"), access, PCWSTR::null(), PCWSTR::null(), 0))?;
        WinHttpSetTimeouts(session.0, 3000, 3000, 3000, 5000).ok()?;
        let connection = Handle::new(WinHttpConnect(session.0, &HSTRING::from(host), parts.nPort, 0))?;
        let flags = if parts.nScheme == WINHTTP_INTERNET_SCHEME_HTTPS { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
        let request = Handle::new(WinHttpOpenRequest(
            connection.0, w!("GET"), &HSTRING::from(path), PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags,
        ))?;
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).ok()?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(
            request.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, PCWSTR::null(),
            Some((&raw mut code).cast()), &mut n, std::ptr::null_mut(),
        ).ok()?;
        let mut body = Vec::new();
        let mut part = vec![0u8; 16 * 1024];
        loop {
            let mut got = 0;
            WinHttpReadData(request.0, part.as_mut_ptr().cast(), part.len() as u32, &mut got).ok()?;
            if got == 0 {
                return Some((code, body));
            }
            body.extend_from_slice(&part[..got as usize]);
            if body.len() > largest {
                return Some((code, Vec::new()));
            }
            step(body.len());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn yanitlar_ayrilir() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let mut paths = Vec::new();
            for body in ["HTTP/1.1 200 OK\r\nContent-Length: 8\r\n\r\n{\"a\": 1}", "HTTP/1.1 404 X\r\nContent-Length: 0\r\n\r\n", "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nhi"] {
                let (mut s, _) = l.accept().unwrap();
                // İstek parça parça gelebilir; okunmadan kapatılırsa yanıt da düşer.
                let (mut b, mut n) = ([0; 2048], 0);
                while !b[..n].ends_with(b"\r\n\r\n") {
                    n += s.read(&mut b[n..]).unwrap();
                }
                paths.push(String::from_utf8_lossy(&b[..n]).lines().next().unwrap().to_string());
                s.write_all(body.as_bytes()).unwrap();
            }
            paths
        });
        let at = |p: &str| get(&format!("http://127.0.0.1:{port}{p}"));
        assert_eq!(at("/x?y=1"), Answer::Json(Arc::new(serde_json::json!({"a": 1}))));
        assert_eq!(at("/"), Answer::Status(404));
        assert_eq!(at("/"), Answer::Unreadable);
        assert_eq!(server.join().unwrap()[0], "GET /x?y=1 HTTP/1.1");
        assert_eq!(get("bu adres değil"), Answer::Closed);
    }
}
