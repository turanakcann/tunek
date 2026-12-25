# Tünek: tasarım ve aşamalar

"Tünek" (perch'in Türkçesi) çalışma adıdır. Ad tek bir sabitten gelir, sonradan değişebilir.

## Context

Kullanıcı PixelPerch ile aynı mantıkta çalışan, tamamen kendine ait bir araç istiyor.

- **Kararları:** çatallama yok, düşük bellek önemli. Kişisel özelleştirme ve başkalarıyla paylaşma eşit öncelikli. Dört özellik grubu da ilk sürümde: müzik/kontroller, arama/pano/raf, notlar/takvim/hatırlatıcı, dock.
- **Hedef:** Windows 10 (2004 / build 19041 ve sonrası) ve Windows 11, x64.

### Araştırmadan çıkanlar

Kaynak: [Rover1218/PixelPerch](https://github.com/Rover1218/PixelPerch) README, mimari notları, sürüm notları, issue başlıkları ve ekran görüntüleri. Bağımsız video veya rehber bulunamadı (proje 7 Aralık 2026'da açılmış); en iyi görsel kaynak README'deki film.

- **Mantığı:** üst ortada saat gösteren küçük hap. İmleç gelince yaylanarak açılır, sekmeler görünür, imleç gidince kapanır. Oyunda ve tam ekranda gizlenir, büyütülmüş pencerede ince çizgi olur. Dock isteğe bağlıdır ve başta kapalıdır.
- **Hafifliği:** Rust, web view yok, animasyonu Windows yürütüyor. README 15-40 MB bellek diyor.
- **Kullanıcıların takıldığı yerler, bizde baştan test edilecek:** görünmez alanın tıklamaları yutması, adanın tarayıcı sekmelerini örtmesi, tam ekran videoda gizlenmemesi, birden çok oynatıcı arasında geçiş, ikinci monitörde parlaklık, görev çubuğunun kendiliğinden geri gelmesi.
- **Windows 10:** pencere arkası bulanıklık yok sanılmıştı; 1.6.0'da var olduğu görüldü (aşağıda).

## Yaklaşım

**Sıfırdan Rust + `windows` crate; Win32, Windows.UI.Composition, Direct2D/DirectWrite.** WPF ve Electron bellek hedefiyle çelişiyor, çatal istenmiyor. MSVC 14.44 ve Windows SDK bu bilgisayarda zaten var; yalnızca Rust eksik.

- PixelPerch'ten kod, ikon, logo veya metin kopyalanmaz. Davranış ve genel fikir örnek alınır.
- **Bellek bütçesi:** ada kapalıyken 40 MB altı, işlemci kullanımı boşta yaklaşık %0. Her aşamanın sonunda ölçülür; aşılırsa sonraki aşamaya geçmeden düzeltilir.

**Onayla birlikte kurulacaklar:** Rust (`rustup-init.exe`, resmî kaynak `win.rustup.rs`; minimal profil + clippy + rustfmt, araç zinciriyle birkaç yüz MB) ve crates.io paketleri: `windows`, `serde`, `serde_json`, `toml`, `chrono`, `embed-resource`.

## İlk sürümde ne olacak

| Parça | Davranış |
|---|---|
| Ada | Üzerine gelince veya tıklayınca açılır (ayar). Tam ekranda gizli, büyütülmüş pencerede ince çizgi. Ana ekranda veya fareyi izler. Sekmeler sıralanır ve kapatılır |
| Müzik | Kapak, ad, ileri/geri/duraklat, zaman çubuğu, oynatıcılar arası geçiş, kapalı adada çalan parça |
| Kontroller | Ses, mikrofon, parlaklık (dahili ekran ve DDC/CI destekleyen monitör), Wi-Fi ve Bluetooth düğmesi. Ses, parlaklık ve Caps Lock değişince adada kısa bildirim |
| Arama | Alt+Space (değişebilir): uygulamalar, Windows ayarları, dizindeki dosyalar |
| Pano | Son 100 kayıt, sabitleme, arama. DPAPI ile şifreli. "Geçmişe alma" işaretli kopyalar (parola yöneticileri) hiç kaydedilmez |
| Dosya rafı | Adaya bırak, başka yere sürükle. Yalnızca yol tutar; dosyayı kendisi taşımaz veya silmez |
| Notlar, takvim | Otomatik kayıt, ay görünümü, "yarın 9:30 dişçi", "5 dk sonra çay" gibi Türkçe ve İngilizce hatırlatıcı |
| Dock | Başta kapalı. Sabitlenen ve açık uygulamalar, canlı pencere önizleme, Başlat, ses, ağ, pil, saat, otomatik gizleme |
| **Özel sekmeler** (bizim farkımız) | `data\sekmeler\*.toml` ile kod yazmadan sekme: düğmeler (site/program aç) ve bir JSON adresinden okunan değer kartları. Hava durumu ve yerel sunucu için örnek dosya. Yalnızca sekme açıkken istek atar |
| Ayarlar | Ayrı pencere: genel, görünüm (renk, saydamlık), sekmeler, kısayollar, dock. Türkçe ve İngilizce |

### Bilinen sınırlar

- Dock yalnızca ana ekrandadır; rozet, ilerleme çubuğu ve atlama listesi yoktur.
- Windows'un kendi ses göstergesi kapatılmaz, bizimkiyle birlikte görünür.
- **İlk sürümde yok:** Windows bildirimlerini okuma (imzalı paket ister), yapay zekâ sekmesi, duvar kâğıdı, dosya dönüştürme, görev yöneticisi, ekran süresi, şarkı sözleri, hava durumu, çevrimiçi takvim, ARM64.

## Yapı: `tunek`

- `src/app.rs`: tek arayüz iş parçacığı, pencere mesajları. Yavaş işler ayrı iş parçacığında, sonuç `AppEvent` ile döner.
- `src/island/`: pencere, durum makinesi (Gizli / İnce / Kapalı / Açık), yerleşim, tam ekran algılama.
- `src/render/`: composition görselleri, D2D çizici, Windows 10/11 cam farkı. Yalnızca içerik değişince çizim.
- `src/panels/mod.rs`: `Panel` arayüzü (`draw`, `on_open`, `on_close`, `on_action`, `on_event`). Her sekme kendi klasöründe; kapalıyken kaynak tüketmez.
- `src/dock/`, `src/settings/`, `src/popups/`, `src/setup/`, `src/i18n/`, `src/store.rs` (atomik JSON kaydı; bozuk dosya `.bad` olarak saklanır).
- `data\config.toml`: exe'nin yanında; değişiklik anında uygulanır.
- `README.md`, `AGENTS.md`, `docs/tasarim.md`.

Teknik kurallar:
- Pencere bölgesi yalnızca görünen şekil kadar olur, böylece çevresindeki tıklamalar alttaki uygulamaya gider.
- Dock, görev çubuğunun önceki durumunu gizlemeden **önce** diske yazar. İkinci bir gözcü süreç, uygulama çökerse görev çubuğunu geri getirir.
- Pencere önizlemeleri için DWM thumbnail kullanan ayrı bir pencere açılır.

## Aşamalar

Her aşama çalışan bir exe, geçen testler ve yerel bir git commit'i ile biter.

1. **İskelet:** Rust kurulumu, depo, ada penceresi, açılma animasyonu, saat, tepsi simgesi, tam ekranda gizlenme, bellek ölçüm betiği. **Burada durup görünümü kullanıcıya göstereceğim**; onaydan sonra devam.
2. **Sekme altyapısı:** `Panel`, ayar dosyası, TR/EN, Ayarlar penceresi, açık/koyu tema ve vurgu renkleri. (Metin kutusu ilk kullanıldığı 4. aşamaya, kısayol ve dock ayarları kendi aşamalarına kaydı.)
3. **Müzik, kontroller, kısa bildirimler.**
4. **Metin kutusu, arama, pano, dosya rafı.**
5. **Notlar, takvim, hatırlatıcı.**
6. **Özel sekmeler** ve iki örnek.
7. **Dock:** önce Windows görev çubuğunu gizlemeyen önizleme kipi, sonra gözcü ve geri yükleme, en son gizleme.
8. **Paylaşım:** özgün ikon, kullanıcı bazlı kurulum/kaldırma (yönetici izni istemez), taşınabilir zip, README ve gizlilik notu. GitHub'da yeni sürüm denetimi başta kapalı; yalnızca haber verir, kendisi kurmaz.

GitHub'a gönderme ve yayınlama bu plana dahil değil; ayrıca sorulur. Kurulum dosyası imzasız olacağı için SmartScreen uyarısı çıkar.

## Doğrulama

- **Birim testleri (önce test):** durum makinesi, yerleşim, Türkçe hatırlatıcı ayrıştırma, arama sıralaması, pano sınırları ve dışlama, ayar/sekme dosyası okuma, görev çubuğu durumunu kaydetme ve geri yükleme. `cargo test`, `cargo clippy -- -D warnings`.
- **Görsel:** sekmeler penceresiz PNG'ye çizilip %100 ve %150 ölçekte incelenir; ardından gerçek masaüstünde ekran görüntüsü.
- **Canlı, bu bilgisayarda (Windows 10 22H2):** aç/kapa, tam ekran video, oynatıcı değiştirme, sürükle-bırak, adanın çevresine tıklama, uyku sonrası, ikinci ekran varsa o da.
- **Dock güvenliği:** süreç zorla kapatılır, Windows görev çubuğunun geri geldiği görülür. Kullanıcının görev çubuğunu gizleyen ilk denemeden önce haber verilir.
- **Bellek/işlemci:** kapalı, açık ve kapandıktan 30 saniye sonra ölçülüp `docs/olcum.md` dosyasına yazılır.
- **Kurulum:** Claude uygulamasının `%LOCALAPPDATA%` yönlendirmesine takılmamak için kullanıcının terminal panelinden denenir.
- **Windows 11:** bu bilgisayarda denenemez. Sürüme bağlı kod yolları test edilir, ama gerçek bir Windows 11 PC'de denenene kadar "doğrulanmadı" diye belirtilir.

Bitince ortak hafızaya proje notu eklenir ve `_meta\kontrol.ps1` çalıştırılır.

## Vurgu renkleri (2026-12-23)

Kehribar varsayılan kaldı; dört ortak renk eklendi. Seçim ölçütleri: GNOME'un vurgu listesinde ve Apple'ın sistem renklerinde bulunmak, iki temada aynı ton olmak, iki zeminde de WCAG 1.4.11'in 3:1 eşiğini geçmek. Kırmızı hata anlamı taşıdığı için, sarı açık zeminde seçilmediği için alınmadı. Tonlar Radix Colors'tan (MIT): mavi `#0588F0`, yeşil `#2B9A66`, mor `#8E4EC6`, turuncu `#EF5F00`. Radix'in ana (9.) yeşil ve turuncusu açık zeminimizde 2,92 ve 2,75 kaldığı için 10. basamak kullanıldı.

## Durum (2026-12-23)

Sekiz aşama da bitti, sürüm 1.0.0. Tasarımdan farkı: GitHub'da yeni sürüm denetimi yok (yayınlanan bir depo yok). Windows 11, dizüstü ekranı ve %100 dışı gerçek ekran ölçeği denenmedi.

1.1.0: dock görev çubuğunun küçüğü oldu; Windows tuşu Başlat yerine dock'un üstünde aramayı açar (`src/winkey.rs`, `src/dock/launcher.rs`).

1.2.0: dock'taki ok program simgelerini açar (`src/services/tray_icons.rs`, `src/dock/tray.rs`); görev çubuğunun öteki düğmeleri, menüleri, boyut ve yer ayarı dock'a geldi; bütün ekranların çubuğu gizlenir.

1.3.0: Tünek simge takımı (`src/dock/art.rs`). Hepsi aynı karo (48'lik karede 46, köşe 13), uygulamanın rengi, beyaz ve %58 beyaz işaret. Mağaza uygulamaları dosya yoluyla değil kalıcı kimliğiyle tanınır.

1.4.0: Dock'un üstündeki pencere ortak (`src/dock/launcher.rs`, `What`): arama, bildirimler, bağlantılar. Aynı anda biri yaşar, kapanınca iş parçacığı da biter. Program görevleri `CustomDestinations` dosyasından okunur (`services/details.rs`).

1.4.1: Simge takımı aramada ve bildirimlerde de kullanılır (`View::own_icon`). Çoğu programın kimliği anlamsız olduğundan arama listesi kısayolun hedef dosyasını da okur (`find::known_as`). Hedefi `explorer.exe` olup parametre alan kısayollar Dosya Gezgini sayılmaz.

1.5.0: Ses, takvim, güç ve sağ tık menüsü de dock'un üstündeki ortak pencerede (`What`). İçeriğe göre boylanan panel `Panel::size` verir; pencerenin altı sabittir, yukarı uzar. Menüde seçili satır sondan sayılır: üste görev eklenince imlecin altındaki değişmez. Varsayılan ses aygıtı ve güç kipi belgesiz ama Windows'un kendisinin kullandığı çağrılarla değişir (`IPolicyConfig`, `PowerSetActiveOverlayScheme`).

1.6.0: Liquid Glass (`render/glass.rs`). Zemin `CreateHostBackdropBrush` + doygunluk efekti; bulanıklığı DWM yapar. Windows 10'da pencereye belgesiz `SetWindowCompositionAttribute` (`ACCENT_ENABLE_HOSTBACKDROP` = 5) uygulanmazsa zemin siyah kalır; Windows 11'de belgeli `DWMWA_USE_HOSTBACKDROPBRUSH`. Arka plan fırçası kaydırılamadığı için kırılma yok; kenar daha saydam bırakılıp ışık çizilir.

Renkler: ortak dört ton camda yetmedi (koyuda mor, açıkta mavi/yeşil/turuncu 3:1'in altında). Camda aynı renklerin koyu temada Radix 11. basamağı, açık temada onun koyultulmuşu kullanılır. En saydam hal (0,78 doluluk) renk testinden gelir: 125 zemin renginde yazı ve soluk yazı 4,5:1, vurgu 3:1. Tonu veya saydamlığı değiştirince `cargo test camda_her -- --nocapture` ve `betikler/dene_cam.py` koş.
