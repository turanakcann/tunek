# Tünek: ajan notları

- `cargo test`, `cargo clippy -- -D warnings`, `python betikler/dene.py` (gerçek masaüstünde dener; imleci oynatır ve geri koyar, yaklaşık 60 sn; çalışan Tünek önce kapatılmalı).
- `python betikler/dene_medya.py`: müzik, ses, bildirim ve ayar çubuğu (yaklaşık 60 sn). Sessiz parça çalar, sesi ve Caps Lock'u geri koyar; radyolara dokunmaz.
- Öteki canlı denemeler (hepsi `betikler/`, teker teker koşulur, kendi klasöründe başlar): `dene_arama.py`, `dene_takvim.py`, `dene_ozel.py`, `dene_dock.py`, `dene_windows.py` (Windows tuşu), `dene_panel.py` (aramanın işlem bölmesi, bildirimler, bağlantılar; ağa ve bildirimlere dokunmaz), `dene_dock_panel.py` (ses, takvim, güç, sağ tık menüsü; ana sesi ve güç kipini kısaca değiştirip geri koyar), `dene_cam.py` (Liquid Glass; on renk/tema birleşiminin kontrastını ekrandan ölçer), `dene_simge.py` (dock düğmeleri ve simge penceresi; Windows çubuğunu da kısa süre gizler), `olc_hiz.py` (hız), `dene_baslangic.py` (kurulum seçenekleri, tur, Bugün'deki planlar; sonda Windows çubuğunu birkaç saniye gizler). `dene_masaustu.py` (Win+D ve benzerleri Tünek'i götürmesin; pencereleri kısa süre indirir, `--explorer` Explorer'ı da yeniden başlatır, `goz` Win+virgülü dener). `dene_cubuk.py` Windows görev çubuğunu gerçekten gizler ve geri getirir; kullanıcıya önce haber ver.
- `dene_guncelleme.py`: güncellemeyi yerel sunucu ve tek kullanımlık anahtarla uçtan uca dener; GitHub'a ve kurulu Tünek'e dokunmaz.
- **Bağımlılık veya Rust sürümü değişince:** `python betikler/lisanslar.py` (`UCUNCU-TARAF-LISANSLARI.txt` yeniden üretilir; elle yazılmaz).
- **Yayın:** `yenilikler.txt`'yi yaz, `Cargo.toml` ve `res/app.rc` sürümünü artır, `paketle.ps1`'i koş, `v<sürüm>` etiketiyle yayınla ve `dist` içindeki dört dosyayı da yükle. `guncelleme.txt` yüklenmezse kimse yeni sürümü görmez; dosya adları değişmez. Taslak veya "pre-release" son sürüm sayılmaz.
- **İmza anahtarı:** `%USERPROFILE%\.tunek\guncelleme-anahtari.txt`. Depoya, sohbete veya bulut hizmetine konmaz, içeriği yazdırılmaz. `res/guncelleme-acik.txt` değişirse eski sürümler güncellenemez.
- `betikler/paketle.ps1`: `dist` içine kurucu ve zip. `betikler/dene_kurulum.ps1`: kur/kaldır döngüsü; Claude uygulamasının AppData yönlendirmesi yüzünden normal terminalde koşulmalı.
- `cargo test ekranlar -- --ignored --nocapture`: gerçek monitörün parlaklığını kısaca dener.
- Görünümü penceresiz görmek: `TUNEK_RESIM=<klasör> cargo test her_gorunum`, sonra `python betikler/resim.py`. `TUNEK_SADE=1` renkli şeritler yerine tek renk zemin çizer (README görselleri).
- Yeni dock simgesi: `src/dock/art.rs` içindeki listeye bir satır; `TUNEK_RESIM=<klasör> cargo test simge_takimi` hepsini iki temada, büyük ve dock boyunda çizer. Resmî logo kopyalanmaz.
- Yeni sekme: `PanelId`, `glyph`, `name`, `panels::make`.
- Vurgu renkleri iki zeminde de en az 3:1 kontrast vermeli; `ui/theme.rs` testleri korur.
- Tek arayüz iş parçacığı (`src/app.rs`; klavye ve sürükleme `app/input.rs`, dock `app/bar.rs`, dock araması `app/launch.rs`). Yavaş iş orada yapılmaz.
- Kararlar saf fonksiyonlarda ve testli (`island/state.rs`, `layout.rs`, `cover.rs`); Win32 kısmı ince kalır.
- Bütçe: ada kapalıyken özel bellek 40 MB altı, boşta işlemci ~0. Her aşamada ölç, `docs/olcum.md`'ye yaz.
- PixelPerch'ten (MIT) kod, simge, logo veya metin alınmaz; yalnızca davranış fikri.
- Kod içi yorumlar ve arayüz Türkçe; yorum nedeni anlatır.

## Zaman kaybettiren tuzaklar

- PowerShell `$null`'ı .NET'e boş yazı olarak geçirir: `CngKey.Create(alg, $null, …)` anahtarı "" adıyla Windows deposuna kaydeder. `[NullString]::Value` ver.
- Kurulumu deneyen betik `Run` ve `Uninstall` kayıtlarını saklayıp geri koymalı; kurulum açılış kaydını kendine çevirir.
- `Config::default()` eksik anahtarlar içindir ve temkinli kalır; yeni kurulumun değerleri `Config::fresh()`. Karıştırılırsa güncelleme birinin görev çubuğunu gizler.
- Denemeler her seferinde yeni bir `.tmp/deneme-*` klasöründe koşar. Sabit klasör silinirken kullanıcının açılışta başlayan kopyasının verisi gitmişti: canlı denemeden önce çalışan Tünek'in yoluna ve `Run` kaydına bak.
- Windows kapanırken Explorer çubuğun durumunu geri almayabilir; kayıt dosyası kalır ve sonraki açılış-kapanışta düzelir. Deneme çalışma alanını sabit 1040 sanmasın.

- Composition'ın yay (NaturalMotion) animasyonu geometri üzerinde hiç bitmiyor: saniyede ~150 mesaj, boşta %4 işlemci. Bezier eğrili anahtar kare kullan.
- Donanım Direct3D aygıtı AMD sürücüsünü yükler (+22 MB). WARP kullan; animasyonu zaten DWM yapıyor.
- Önde olmayan tam ekran pencere kapanınca olay gelmez; ada gizliyken 1,5 sn'de bir bakılır.
- Oynatıcı ileri sarıldıktan sonra Windows birkaç saniye eski zamanı bildirebilir; `Track::hear` aynı bildirimde kendi saatini sürdürür.
- Bir oynatıcı duraklatılınca Windows'un "geçerli" oturumu ötekine kayar; `Pin` kullanıcının dokunduğunu tutar.
- Monitör `SetMonitorBrightness`'a başarı deyip uygulamayabilir (VG278QF); değer geri okunmadan inanma.
- Büyütülmüş pencerenin üstünde ada ince kalır, çalan parça genişletmez. Canlı denemede öne normal bir pencere al.
- `App` ödünçteyken menü açma: menü kendi mesaj döngüsünü çalıştırır.
- Kullanıcının klavyesinde bir tuş basılı kalmış olabilir; `ortak.ignore_held` onu yalnızca ada öndeyken yutar. Windows tuşunu taklit etme: basılı tuşla kısayola döner, Başlat için `SC_TASKLIST` gönder.
- Görev çubuğuna dokunmadan önce eski durum `data/gorev-cubugu.json`'a yazılır ve gözcü başlatılır; bu sırayı bozma.
- `SetForegroundWindow(Shell_TrayWnd)` bazen reddedilir; öndeki pencere değişmediyse "kullanıcı ayrıldı" sayma.
- Ham girdi (`RegisterRawInputDevices`) dinleyen sürecin kendi penceresi öndeyken Windows o sürecin klavye kancasını çağırmaz. `winkey` çalışırken `caps::listen` kapalı olmalı.
- `RegisterHotKey` ile alınan tuş, Windows tuşunu "kısayol" yapmaya yetmeyebilir; `winkey` ondan önce kayıtsız bir boş tuş da gönderir.
- Zorla kapatılan süreç tepsi simgesini silemez; her seferinde bir tane birikir. `tray_icons::sweep` yalnızca Tünek'in ölü simgelerini siler (açılışta ve gözcüde).
- Explorer yeni simgeyi bir süre üçüncü bir `ToolbarWindow32`'de tutar (doğrudan `TrayNotifyWnd` altında); üç çubuk da okunmalı.
- Öteki ekranların çubuğu `Shell_SecondaryTrayWnd`'dir; otomatik gizleme yetmez, hepsi gizlenmeli.
- Etkinliğini yitirirken (`WA_INACTIVE`) kendini yok eden pencere, öne gelecek menünün klavyesini çalar; kapatmayı mesajla ertele.
- Masaüstünü göster ve görev görünümü `shell:::{...}` ile açılmıyor: `Shell_TrayWnd`'ye 407 komutu ve Win+Tab.
- Deneme betiği Esc'i yalnızca deneme penceresi öndeyken basmalı; yoksa Claude'a gider ve çalışmayı keser. Tam ekran görüntü alma: kullanıcının özel pencereleri girer.
- Mağaza uygulamasının dosya yolunda sürüm numarası vardır; güncellenince değişir. Sabitlerken ve karşılaştırırken `GetApplicationUserModelId` kimliği kullanılır.
- Mağaza uygulamasının görev parametresi kısayolda değil `ActivationContext` özelliğindedir (9F4C2855…, 20) ve `ShellExecute` ile iletilmez; `ActivateApplication` gerekir.
- Bildirim ve ağ panelinin gerçek görüntüsünü alma: kişisel bilgi vardır; `her_gorunum` örnek veriyle çizer.
- Betikten Görev Yöneticisi açma: yönetici haklarıyla çalışır, betik onu kapatamaz; öndeyken taklit girdiyi de engeller.
- Canlı denemeler fareyi paylaşır; kullanıcı o sırada fareyi oynatırsa "Fare sürekli kullanılıyor" der veya yanlış yere HATA verir. Önce yeniden koş.
- Windows çubuğu gizlendikten sonraki ~7 sn boyunca Explorer görev görünümünü açmaz (gerçek Win+Tab da). Düğme bozuk sanma.
- "Fare sürekli kullanılıyor" yönetici haklı pencere öndeyken de çıkar: o zaman `SetCursorPos` işlemez. Önce öndeki pencerenin sınıfına bak.
- Composition: `GaussianBlur` efektini kendi `IGraphicsEffect`'imizle kurmak süreci çökertti; host backdrop zaten bulanık gelir. `Transform2D` arka plan fırçasında reddedilir.
- Win+D pencereleri kapatmaz, masaüstünü (yeni sürümlerde `Progman`, eskilerinde `WorkerW`) üstlerine çıkarır; küçültülemeyen tam ekran pencere altında "görünür" kalır. Masaüstü `WS_EX_TOOLWINDOW` taşır ve bütün ekranlara yayılır: pencere elemelerinden önce tanınmazsa ada ve dock kendini gizler.
- Explorer yeniden başlayınca ayrılan ekran yerini (`ABM_NEW`) unutur; dock yeniden istemeli.
- Ekrandan ölçen deneme, ekranın gerçekten değiştiğini de denetlesin: açık panel yeniden çizilmeyince on renk aynı değeri verip hepsi TAMAM demişti.
- PostMessage ile gönderilen tık gerçek girdi değildir: başka pencereyi öne alma denemesi için `mouse_event` gerekir.
