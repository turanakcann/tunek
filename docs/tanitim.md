# Tünek

**Windows'ta küçük işleri iki yerde toplar: ekranın üstünde bir ada, altında bir dock.**

[Son sürümü indir](https://github.com/turanakcann/tunek/releases/latest) · [English](#english)

![Açık ada, koyu ve açık temada](gorsel/ada.png)

<!-- Görüntü gerekli: 30 saniyelik demo kaydı. Senaryosu: demo-senaryosu.md -->

## Kime yarar?

Gün içinde sık kopyalayan, kısa plan yazan, uygulamalar arasında geçen ve görev çubuğunun daha az yer kaplamasını isteyen Windows kullanıcılarına.

## Neler yapar?

- **Yazarak hatırlatıcı.** "yarın 9:30 dişçi" yaz, Enter'a bas. Günün planları Bugün sekmesinde durur.
- **Pano geçmişi.** Son 100 kopyada ara, sık kullandığını sabitle. Yazı, resim (en çok 30) ve dosya tutar.
- **Arama.** Windows tuşu veya Alt+Boşluk ile uygulama, Windows ayarı ve dosya bul.
- **Dock.** Sabit ve açık uygulamalar, canlı pencere önizlemesi. İstersen Windows görev çubuğunun yerini alır.
- **Hızlı paneller.** Uygulama bazlı ses, Wi-Fi, Bluetooth, bildirimler, takvim ve güç kipi.
- **Kendi görünümün.** Koyu ve açık tema, beş renk, Türkçe ve İngilizce.

![Dock, koyu ve açık temada](gorsel/dock.png)

![Ses, bağlantı ve sağ tık panelleri](gorsel/paneller.png)

## Kurulum

Windows 10 (2004 ve sonrası) veya Windows 11, 64 bit.

1. [Sürüm sayfasından](https://github.com/turanakcann/tunek/releases/latest) `TunekKurulum.exe` dosyasını indir ve aç.
2. Tema, renk ve dock seçeneklerini belirle, **Kur**'a bas. Yönetici izni istemez.

**Dosya imzalı değildir.** Windows SmartScreen uyarabilir: **Ek bilgi > Yine de çalıştır**. Önce dosyayı sürüm sayfasındaki `SHA256SUMS.txt` ile karşılaştırabilirsin.

Yeni kurulumda dock açıktır ve Windows görev çubuğu gizlenir. Kurarken ikisini de kapatabilirsin. Tünek kapanınca çubuk geri gelir.

Kurmadan denemek için aynı sayfadaki zip'i bir klasöre çıkar ve `tunek.exe` dosyasını aç.

## Gizlilik

Hesap, sunucu veya istatistik yoktur. Verilerin kendi bilgisayarında, `data` klasöründe durur. Pano geçmişi şifrelidir; notlar ve planlar düz dosyadır.

Tünek internete iki şey için bağlanır: GitHub'da yeni sürüm aramak (kapatılabilir) ve senin eklediğin özel sekmeler. Güncelleme denetiminde GitHub, her web isteğinde olduğu gibi IP adresini görür. Ayrıntı: [gizlilik.md](gizlilik.md).

## Ölçüm

Windows 10 22H2, 1920x1080, dock açık: 1.6.0'da 13,4 MB, 1.7.0'da pencere önizlemesinden sonra 15,5 MB, 1.8.0'da turdan sonra 16,3 MB özel bellek. 1.6.0 ve 1.7.0'da boştayken 5 saniyede 0 ms işlemci süresi. Gözcü süreç bu sayılara dahil değildir. Arama gibi paneller açıkken bellek artar. Tamamı: [olcum.md](olcum.md).

## Bilinen sınırlar

- Ayrıntılı denemeler Windows 10 22H2'de yapıldı. Windows 11 desteklenir ama aynı ayrıntıda denenmedi.
- Dock yalnızca ana ekrandadır. Simge üstü rozet ve ilerleme çubuğu yoktur.
- Yönetici olarak çalışan bir pencere öndeyken Windows tuşu Windows'un Başlat'ını açar.
- Windows, Tünek açıkken kapatılırsa görev çubuğu "otomatik gizle" kipinde kalabilir. Tünek'i bir kez açıp kapatmak düzeltir.
- Pil paneli gerçek bir dizüstünde denenmedi.
- Harici monitörde parlaklık için DDC/CI açık olmalıdır.

## Lisans

Kaynağı açık, ücretsiz, satılamaz. Kullanabilir, değiştirebilir ve paylaşabilirsin. Lisans: [MIT + Commons Clause](../LICENSE).

**[Tünek'i indir](https://github.com/turanakcann/tunek/releases/latest)**

---

## English

**Small everyday Windows tasks in two places: an island at the top of the screen and a dock at the bottom.**

[Download the latest release](https://github.com/turanakcann/tunek/releases/latest)

### Who is it for?

Windows users who copy a lot, jot down short plans, switch between apps, and want the taskbar to take less space.

### What it does

- **Typed reminders.** Type "tomorrow 9:30 dentist" and press Enter. The day's plans show on the Today tab.
- **Clipboard history.** Search your last 100 copies and pin the ones you reuse. Keeps text, pictures (up to 30) and files.
- **Search.** Press the Windows key or Alt+Space to find apps, Windows settings and files.
- **Dock.** Pinned and open apps with live window previews. It can replace the Windows taskbar.
- **Quick panels.** Per-app volume, Wi-Fi, Bluetooth, notifications, calendar and power mode.
- **Your look.** Dark and light themes, five colours, Turkish and English.

### Install

Windows 10 (2004 or later) or Windows 11, 64-bit.

1. Download `TunekKurulum.exe` from the [release page](https://github.com/turanakcann/tunek/releases/latest) and open it.
2. Pick the theme, colour and dock options, then press **Install**. No administrator rights needed.

**The file is not signed.** Windows SmartScreen may warn you: choose **More info > Run anyway**. You can first compare the file with `SHA256SUMS.txt` on the release page.

On a new install the dock is on and the Windows taskbar is hidden. You can turn both off during setup. The taskbar returns when Tünek quits.

To try it without installing, extract the zip from the same page into a folder and open `tunek.exe`.

### Privacy

No account, server or analytics. Your data stays on your PC in the `data` folder. Clipboard history is encrypted; notes and plans are plain files.

Tünek goes online for two things: checking GitHub for a new version (you can turn this off) and custom tabs you add yourself. As with any web request, GitHub sees your IP address during the check. Details (Turkish): [gizlilik.md](gizlilik.md).

### Measurements

Windows 10 22H2, 1920x1080, dock on: 13.4 MB of private memory in 1.6.0, 15.5 MB in 1.7.0 after a window preview, and 16.3 MB in 1.8.0 after the guided tour. 1.6.0 and 1.7.0 used 0 ms of CPU time over 5 idle seconds. The separate watchdog process is not included. Memory rises while panels such as search are open. All results (Turkish): [olcum.md](olcum.md).

### Known limits

- Detailed testing was done on Windows 10 22H2. Windows 11 is supported but was not tested in the same detail.
- The dock appears on the main screen only, without icon badges or progress bars.
- When a window running as administrator is in front, the Windows key opens the Windows Start menu.
- If Windows shuts down while Tünek is running, the taskbar may stay on auto-hide. Opening and quitting Tünek once fixes it.
- The battery panel has not been tested on a real laptop.
- External monitors need DDC/CI turned on for brightness control.

### License

Source-available, free, not for sale. You may use, change and share it. License: [MIT + Commons Clause](../LICENSE).

**[Download Tünek](https://github.com/turanakcann/tunek/releases/latest)**
