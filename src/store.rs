//! Verilerin diske yazılması: ya tamamı ya hiçbiri. Okunamayan dosya silinmez,
//! `.bad` adıyla kenara konur.

use serde::{Serialize, de::DeserializeOwned};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::{fs, io};
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Cryptography::*;

fn beside(path: &Path, end: &str) -> PathBuf {
    let mut s = OsString::from(path);
    s.push(end);
    s.into()
}

pub fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let part = beside(path, ".part");
    fs::write(&part, bytes)?;
    fs::rename(part, path)
}

pub fn set_aside(path: &Path) {
    let _ = fs::rename(path, beside(path, ".bad"));
}

pub fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    let Ok(bytes) = fs::read(path) else { return T::default() };
    serde_json::from_slice(&bytes).unwrap_or_else(|_| {
        set_aside(path);
        T::default()
    })
}

pub fn save<T: Serialize>(path: &Path, value: &T) {
    let done = serde_json::to_vec_pretty(value).map_err(io::Error::from).and_then(|b| write(path, &b));
    if let Err(e) = done {
        eprintln!("{} yazılamadı: {e}", path.display());
    }
}

/// Yalnızca bu Windows kullanıcısının açabileceği şekilde şifreler (DPAPI).
pub fn seal(bytes: &[u8]) -> Option<Vec<u8>> {
    crypt(bytes, true)
}

pub fn unseal(bytes: &[u8]) -> Option<Vec<u8>> {
    crypt(bytes, false)
}

fn crypt(bytes: &[u8], seal: bool) -> Option<Vec<u8>> {
    let from = CRYPT_INTEGER_BLOB { cbData: bytes.len().try_into().ok()?, pbData: bytes.as_ptr().cast_mut() };
    let mut to = CRYPT_INTEGER_BLOB::default();
    unsafe {
        if seal {
            CryptProtectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to).ok()?;
        } else {
            CryptUnprotectData(&from, None, None, None, None, CRYPTPROTECT_UI_FORBIDDEN, &mut to).ok()?;
        }
        let out = std::slice::from_raw_parts(to.pbData, to.cbData as usize).to_vec();
        LocalFree(Some(HLOCAL(to.pbData.cast())));
        Some(out)
    }
}

/// Testlerin kendi boş klasörü; bırakılınca silinir.
#[cfg(test)]
pub struct Temp(pub PathBuf);

#[cfg(test)]
impl Temp {
    pub fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("tunek-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Self(d)
    }
}

#[cfg(test)]
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bozuk_dosya_kenara_konur() {
        let t = Temp::new("store");
        let f = t.0.join("a.json");
        save(&f, &vec![1, 2]);
        assert_eq!(load::<Vec<i32>>(&f), [1, 2]);
        fs::write(&f, "{yarım").unwrap();
        assert!(load::<Vec<i32>>(&f).is_empty());
        assert_eq!(fs::read_to_string(t.0.join("a.json.bad")).unwrap(), "{yarım");
    }

    #[test]
    fn sifreli_veri_yalniz_acilinca_okunur() {
        let s = seal("gizli söz".as_bytes()).unwrap();
        assert!(!s.windows(5).any(|w| w == b"gizli"));
        assert_eq!(unseal(&s).unwrap(), "gizli söz".as_bytes());
        assert!(unseal(b"bozuk").is_none());
    }
}
