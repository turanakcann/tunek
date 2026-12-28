//! Exe'nin içine giren başkalarının kodunun lisans metinleri. Bu lisanslar
//! metnin dağıtılan kopyayla gitmesini ister; tek dosyalık kurucu onu içinde
//! taşır ve kurulum klasörüne yazar.

use std::path::Path;
use std::{fs, io};

const FILE: &str = "UCUNCU-TARAF-LISANSLARI.txt";
const TEXT: &str = include_str!("../UCUNCU-TARAF-LISANSLARI.txt");

/// Güncellemede eskisinin üstüne yazar: bağımlılıklar değişmiş olabilir.
pub fn write(dir: &Path) -> io::Result<()> {
    fs::write(dir.join(FILE), TEXT)
}

/// Eski sürümden kalan kurulumda dosya hiç olmayabilir; bu hata değildir.
pub fn erase(dir: &Path) -> io::Result<()> {
    match fs::remove_file(dir.join(FILE)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// Kilit dosyasındaki `ad sürüm` çiftleri; Tünek'in kendisi sayılmaz.
    fn locked(lock: &str) -> Vec<String> {
        let value = |line: &str, key: &str| Some(line.strip_prefix(key)?.strip_prefix(" = \"")?.strip_suffix('"')?.to_string());
        let (mut name, mut all) = (String::new(), Vec::new());
        // `lines` satır sonundaki CR'yi de atar: Windows'ta git ekleyebilir.
        for line in lock.lines() {
            if let Some(n) = value(line, "name") {
                name = n;
            } else if let Some(v) = value(line, "version") && !name.is_empty() && name != "tunek" {
                all.push(format!("{name} {v}"));
            }
        }
        all
    }

    /// Lisans dosyasında maddesi olmayanlar. Satırın tamamı karşılaştırılır:
    /// `serde 1.0.23`, `serde 1.0.230` maddesiyle karışmasın.
    fn missing(lock: &str, text: &str) -> Vec<String> {
        let items: HashSet<&str> = text.lines().filter_map(|l| l.strip_prefix("- ")).collect();
        locked(lock).into_iter().filter(|p| !items.contains(p.as_str())).collect()
    }

    /// Cargo.lock'un özeti (FNV-1a); `betikler/lisanslar.py` aynısını hesaplar.
    /// Kilitte zaten duran bir paket exe'ye girmeye başlayınca adı dosyada
    /// bulunur ama metni eksik kalır; bunu özet yakalar. Kilidi değiştirmeyen
    /// bir özellik açmayı bu da yakalamaz. Tünek'in kendi sürümü sayılmaz.
    fn seal(lock: &str) -> String {
        let (mut h, mut own) = (0xcbf2_9ce4_8422_2325_u64, false);
        for line in lock.lines() {
            if line.starts_with("name = ") {
                own = line == "name = \"tunek\"";
            }
            if own && line.starts_with("version = ") {
                continue;
            }
            for b in line.bytes().chain(*b"\n") {
                h = (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
            }
        }
        format!("{h:016x}")
    }

    #[test]
    fn her_bagimlilik_lisans_dosyasinda() {
        let lock = include_str!("../Cargo.lock");
        assert!(!locked(lock).is_empty(), "Cargo.lock okunamadı");
        let left = missing(lock, TEXT);
        assert!(left.is_empty(), "{FILE} eski; eksik: {}. Çalıştır: python betikler/lisanslar.py", left.join(", "));
        let line = format!("Cargo.lock özeti: {}", seal(lock));
        assert!(TEXT.lines().any(|l| l == line), "{FILE} eski: Cargo.lock değişmiş. Çalıştır: python betikler/lisanslar.py");
    }
    #[test]
    fn ozet_bagimlilikla_degisir_surumle_degismez() {
        let lock = "[[package]]\nname = \"tunek\"\nversion = \"1.0.0\"\ndependencies = [\n \"serde\",\n]\n";
        assert_eq!(seal(lock), seal(&lock.replace("1.0.0", "1.0.1")));
        assert_eq!(seal(lock), seal(&lock.replace('\n', "\r\n")));
        assert_ne!(seal(lock), seal(&lock.replace(" \"serde\"", " \"cfg-if\",\n \"serde\"")));
    }
    #[test]
    fn eksik_bagimlilik_adiyla_bulunur() {
        let lock = "version = 4\n\n[[package]]\nname = \"serde\"\nversion = \"1.0.23\"\n\n[[package]]\nname = \"tunek\"\nversion = \"1.0.0\"\n";
        let none: [&str; 0] = [];
        assert_eq!(missing(lock, ""), ["serde 1.0.23"]);
        assert_eq!(missing(lock, "- serde 1.0.230\n- xserde 1.0.23\nserde 1.0.23\n"), ["serde 1.0.23"]);
        assert_eq!(missing(lock, "- serde 1.0.23\n"), none);
        // İki dosya da CRLF ile gelmiş olabilir.
        let crlf = lock.replace('\n', "\r\n");
        assert_eq!(missing(&crlf, "- serde 1.0.23\r\n"), none);
        assert_eq!(missing(&crlf, "- serde 1.0.230\r\n"), ["serde 1.0.23"]);
    }
    #[test]
    fn kurulum_yazar_kaldirma_siler() {
        let dir = std::env::temp_dir().join(format!("tunek-lisans-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        assert!(write(&dir).is_err(), "klasör yokken hata dönmeli");
        fs::create_dir_all(&dir).unwrap();
        erase(&dir).unwrap();
        fs::write(dir.join(FILE), "eski sürümün metni").unwrap();
        write(&dir).unwrap();
        assert_eq!(fs::read_to_string(dir.join(FILE)).unwrap(), TEXT);
        erase(&dir).unwrap();
        // Boş klasör silinebilmeli: kaldırmanın sonundaki rmdir buna dayanır.
        fs::remove_dir(&dir).unwrap();
    }
}
