<h1 align="center">Tünek</h1>

<p align="center">
  Windows için hafif bir <b>ada</b> ve <b>dock</b>. Tek exe, Rust, yaklaşık 14 MB bellek.<br>
  <sub>A lightweight Dynamic Island–style panel and dock for Windows. <a href="#english">English summary below</a>.</sub>
</p>

<p align="center">
  <a href="https://github.com/turanakcann/tunek/releases/latest"><b>⬇ Son sürümü indir</b></a> ·
  <a href="#kurulum">Kurulum</a> · <a href="#nasıl-çalışır">Nasıl çalışır?</a> · <a href="docs/gizlilik.md">Gizlilik</a>
</p>

![Açık ada, koyu ve açık temada](docs/gorsel/ada.png)

## Neyi çözüyor?

Windows'ta küçük işler ayrı yerlere dağılmıştır: müzik bir pencerede, pano geçmişi bir kısayolda, takvim köşede, uygulama sesleri Ayarlar'ın içinde. Görev çubuğu da gerekmediğinde bile ekranı boydan boya kaplar.

Tünek bunları iki küçük yerde toplar:

- **Ada**, ekranın üst ortasında duran ince bir haptır. İmleci üstüne götürünce açılır, çekince kapanır. Tam ekran oyun ve videoda kendiliğinden gizlenir.
- **Dock**, ekranın altında duran, içindekiler kadar geniş küçük bir görev çubuğudur. İstersen Windows'unkinin yerini alır.

Bunu yaparken bilgisayarı yormaz: arka planda web görünümü, hizmet veya hesap yoktur.

## Neler yapar?

### Ada

| Sekme | Ne işe yarar |
|---|---|
| **Bugün** | Saat, tarih ve günün planları. Haftadan bir güne tıklayınca o günün planları görünür |
| **Müzik** | Çalan parça, ileri/geri/duraklat, zaman çubuğu, oynatıcılar arası geçiş |
| **Arama** | <kbd>Alt</kbd>+<kbd>Boşluk</kbd>: uygulamalar, Windows ayarları, dosyalar |
| **Pano** | Son 100 kopya; sabitleme ve arama. Diskte şifrelidir |
| **Dosya rafı** | Dosyayı adaya bırak, sonra istediğin yere sürükle |
| **Notlar** | Yazdıkça kaydedilir |
| **Takvim** | Ay görünümü ve yazarak hatırlatıcı: "yarın 9:30 dişçi", "5 dk sonra çay" |
| **Kontroller** | Ses, mikrofon, parlaklık, Wi-Fi, Bluetooth |
| **Kendi sekmen** | Kod yazmadan, küçük bir [`.toml` dosyasıyla](ornekler) düğme ve değer kartı ekle |

### Dock

![Dock](docs/gorsel/dock.png)

Yeni kurulumda açık gelir ve Windows görev çubuğunun yerini alır. Kurarken kapatabilir, sonradan **Ayarlar > Dock**'tan değiştirebilirsin.

- Sabitlediğin ve açık olan uygulamalar, canlı pencere önizlemeleri
- <kbd>Windows</kbd> tuşu dock'un üstünde aramayı açar. Win+E gibi kısayollar değişmez, Windows'un Başlat'ı <kbd>Ctrl</kbd>+<kbd>Esc</kbd> ile gelir
- Bildirimler, Wi-Fi ve Bluetooth, uygulama bazlı ses, takvim, güç kipi ve parlaklık panelleri
- Sağ tıkta "Yeni gizli pencere" gibi uygulamanın kendi görevleri, yönetici olarak çalıştır, dosya konumu
- Sık kullanılan uygulamalar için tek üslupta çizilmiş 78 simgelik [takım](docs/gorsel/simgeler.png)
- İstersen Windows görev çubuğunu bütün ekranlarda gizler. Tünek kapanırsa veya çökerse çubuk kendiliğinden geri gelir

![Ses, bağlantı ve sağ tık panelleri](docs/gorsel/paneller.png)

### Görünüm

Koyu ve açık tema, beş vurgu rengi, Türkçe ve İngilizce arayüz. **Liquid Glass** zemini arkadaki pencereyi bulanık gösterir. Renkler, arkada bembeyaz veya simsiyah bir pencere varken de yazı okunacak şekilde sınanmıştır. İstersen düz zemine geçebilirsin.

![Liquid Glass üstünde beş renk, iki tema](docs/gorsel/renkler.png)

## Kurulum

Windows 10 (2004 ve sonrası) veya Windows 11, 64 bit.

1. [Son sürümden](https://github.com/turanakcann/tunek/releases/latest) **`TunekKurulum.exe`** dosyasını indir ve aç.
2. Temayı, rengi ve dock'u seç, **Kur**'a bas. Yönetici izni istemez, Başlat menüsüne eklenir.
3. İlk kurulumda Tünek kısa bir turla açılır: **Tura başla** adayı ve dock'u yerinde gösterir, **Turu atla** tek tıkla kapatır. Tur sonradan tepsi simgesinden veya **Ayarlar > Genel**'den yeniden açılır.

![Kurulum seçenekleri, tanıtım turu ve güncelleme sayfası](docs/gorsel/kurulum.png)

| Kurulum seçeneği | Başta |
|---|---|
| Tema ve renk | Koyu, kehribar |
| Ekranın altında dock göster | Açık, ortada |
| Windows görev çubuğunu otomatik gizle | Açık |
| Windows tuşu dock'ta arama açsın | Açık |
| Uygulamalarda Tünek simgeleri | Açık |
| Yeni sürüm çıkınca haber ver | Açık |

Eski bir sürümün üstüne kurarken bu ekran senin şimdiki ayarlarınla gelir.

> [!NOTE]
> Dosya imzalı olmadığı için Windows SmartScreen uyarabilir: **Ek bilgi > Yine de çalıştır**. İndirdiğin dosyayı sürüm sayfasındaki `SHA256SUMS.txt` ile karşılaştırabilirsin.

**Kurmadan denemek için** aynı sayfadaki zip'i bir klasöre çıkar ve `tunek.exe` dosyasını aç; aynı seçenekler ilk açılışta sorulur.

**Kaldırmak için** Windows Ayarları > Uygulamalar > Tünek. Ayarlar, duraklatma ve çıkış, saatin yanındaki Tünek simgesindedir.

### Güncelleme

1.8.0'dan başlayarak yeni sürümler Tünek'in içinden kurulur. Daha eski bir sürüm kullanıyorsan 1.8.0'ı bir kez elle, üstüne kur.

Tünek açılışta ve günde bir kez GitHub'daki son sürüme bakar. Yenisi varsa bir kez bildirim gösterir; **Ayarlar > Güncelleme** sayfasında yenilikleri okuyup **Şimdi güncelle**'ye basarsın. Dosya iner, doğrulanır, kurulur ve Tünek yeniden açılır. Ayarların, notların ve planların kalır. Aynı sayfadan "Kendiliğinden kur" veya "Bakma" seçilebilir.

Her sürüm imzalanır ve imzası tutmayan dosya kurulmaz. Kurmadan kullanılan (zip) kopya yalnızca haber verir ve indirme sayfasını açar.

## Nasıl çalışır?

Tünek, Rust ile sıfırdan yazıldı ve doğrudan Windows'un kendi parçalarını kullanır:

| Parça | Nasıl |
|---|---|
| Çizim | Direct2D ve DirectWrite. Yalnızca içerik değişince çizilir |
| Animasyon ve bulanıklık | Windows Composition. İşi Windows'un masaüstü yöneticisi yapar, Tünek kare başına çalışmaz |
| Müzik, ses, bildirim, ağ | Windows'un kendi arayüzleri; olay gelince uyanır |
| Güncelleme | İmzalı bildirim (ECDSA P-256) ve SHA-256; ağ ve şifreleme Windows'un kendi arayüzleriyle |
| Yavaş işler | Ayrı iş parçacıklarında; arayüz beklemez |
| Görev çubuğu | Eski durum gizlenmeden önce diske yazılır, ayrı bir gözcü süreç çökmede geri getirir |

Bu bilgisayarda ölçülen: dock açıkken yaklaşık **13–14 MB** özel bellek, boştayken **%0** işlemci. Bütün ölçümler [docs/olcum.md](docs/olcum.md) içinde, tasarım kararları [docs/tasarim.md](docs/tasarim.md) içinde.

```text
src/app      pencere iletileri, klavye, sürükleme
src/island   adanın durum makinesi ve yerleşimi
src/dock     dock, önizlemeler, görev çubuğu, simge takımı
src/panels   sekmeler ve paneller
src/services müzik, ses, pano, arama, ağ, bildirim...
src/render   Composition ve Direct2D
```

## Gizlilik

Sunucu, hesap veya istatistik yoktur. Her şey `tunek.exe` dosyasının yanındaki `data` klasöründe durur. İnternete iki şey için bağlanır: yeni sürüm var mı diye GitHub'a bakmak (kapatılabilir) ve senin eklediğin özel sekmeler (yalnızca açıkken). Ayrıntısı: [docs/gizlilik.md](docs/gizlilik.md).

## Bilinen sınırlar

- Windows 10 ve Windows 11'de çalışır. Ayrıntılı denemeler Windows 10 22H2'de yapıldı; Windows 11'de bir sorun görürsen [bildir](https://github.com/turanakcann/tunek/issues).
- Windows, Tünek açıkken kapatılırsa görev çubuğu "otomatik gizle" kipinde kalabilir; Tünek'i bir kez açıp kapatmak eski haline getirir.
- Pil paneli gerçek bir dizüstünde denenmedi.
- Dock yalnızca ana ekrandadır. Simge üstü rozetler ve ilerleme çubukları gösterilmez.
- Yönetici olarak çalışan bir pencere öndeyken Windows tuşu Windows'un kendi Başlat'ını açar.
- Harici monitörün parlaklığı için monitör menüsünde DDC/CI açık olmalıdır.

## Kaynaktan derleme

[Rust](https://rustup.rs) ve Visual Studio C++ derleme araçları gerekir.

```powershell
cargo test
powershell -ExecutionPolicy Bypass -File betikler\paketle.ps1
```

Kurucu ve zip `dist` klasörüne çıkar. Güncelleme bildirimi yalnızca imza anahtarı olan bilgisayarda üretilir; kendi derlemeni dağıtacaksan `betikler/imzala.ps1 -Uret` ile kendi anahtarını oluştur ve `src/services/update.rs` içindeki adresi değiştir. `betikler/dene*.py` betikleri uygulamayı gerçek masaüstünde dener (Python, Pillow).

## Lisans

Kaynağı açık ve ücretsizdir: kullanabilir, inceleyebilir, değiştirebilir ve paylaşabilirsin. **Satamazsın.** Hukuki metin [LICENSE](LICENSE) dosyasındadır (MIT + Commons Clause).

Ada fikri [PixelPerch](https://github.com/Rover1218/PixelPerch)'ten esinlenmiştir; kod, simge veya görsel alınmamıştır. Renk tonlarının çoğu [Radix Colors](https://www.radix-ui.com/colors)'tandır (MIT). Dock simgeleri resmî logo değildir; adı geçen ürünler sahiplerinin markalarıdır. Tünek'in içindeki açık kaynak kodun telif ve lisans metinleri [UCUNCU-TARAF-LISANSLARI.txt](UCUNCU-TARAF-LISANSLARI.txt) dosyasındadır.

---

## English

**Tünek** ("perch" in Turkish) gathers small everyday tools in two places: an *island* at the top centre of the screen that opens on hover (music, search, clipboard history, file shelf, notes, calendar with reminders, quick controls), and a *dock* that can replace the Windows taskbar (pinned and open apps, live previews, search on the Windows key, notifications, Wi-Fi, per-app volume). It is a single native Rust executable with no web view, account or telemetry, and uses about 14 MB of private memory with the dock on.

**Install:** download `TunekKurulum.exe` from [Releases](https://github.com/turanakcann/tunek/releases/latest). It is unsigned, so SmartScreen may warn you. Setup lets you pick the theme, colour and dock options (by default the dock is on and the Windows taskbar is hidden; it returns when Tünek quits), then a short guided tour shows you around (you can skip it in one click). The interface follows your Windows language (Turkish or English). Works on Windows 10 and Windows 11; detailed testing was done on Windows 10 22H2.

**Updates:** from 1.8.0 on, Tünek asks GitHub once a day whether a newer version exists, tells you, and installs it in one click from Settings > Updates. Updates are signed and verified before they run. You can switch to automatic installs or turn the check off.

**License:** source-available, free to use, modify and share, **not for sale** (MIT + Commons Clause). Third-party notices: [UCUNCU-TARAF-LISANSLARI.txt](UCUNCU-TARAF-LISANSLARI.txt).
