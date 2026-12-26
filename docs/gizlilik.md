# Gizlilik

Tünek'in sunucusu, hesabı veya istatistiği yoktur. Kendiliğinden yaptığı tek bağlantı güncelleme denetimidir ve kapatılabilir.

- **Güncelleme denetimi:** açılıştan 45 saniye sonra ve günde bir kez GitHub'daki sürüm dosyası okunur (bağlantı yoksa bir saat sonra yeniden denenir). İstekte sürümün, bilgisayarın veya kullanımın hakkında bilgi yoktur; her web isteğinde olduğu gibi GitHub IP adresini görür. "Kendiliğinden kur" seçilmedikçe dosya yalnızca düğmeye basınca iner. Kurulum sırasında veya Ayarlar > Güncelleme'den kapatılır; kapalıyken hiç bağlanmaz.

- **Pano geçmişi:** son 100 kopya `data` klasöründe, Windows kullanıcına bağlı şifrelemeyle (DPAPI) durur. Parola yöneticilerinin "geçmişe alma" işareti koyduğu kopyalar hiç kaydedilmez. Ayarlar > Arama ve pano'dan kapatılır ve silinir.
- **Notlar, hatırlatıcılar, dosya rafı, dock:** `data` klasöründe düz dosya olarak durur; şifreli değildir. Raf dosyanın kendisini değil yolunu tutar.
- **Arama:** uygulama listesi ve Windows'un kendi dosya dizini sorgulanır. Aranan sözcük kaydedilmez.
- **Program simgeleri:** dock'taki ok açıkken saatin yanındaki simgelerin adı ve resmi Windows Gezgini'nden okunur; saklanmaz. Açılışta yalnızca Tünek'in kendi eski simgeleri silinir.
- **Klavye:** Caps Lock bildirimi için ham klavye girdisi dinlenir; Caps Lock dışındaki tuşlar okunduğu anda atılır, saklanmaz. Bildirimler kapatılınca dinleme de durur. Dock açıkken Windows tuşunun tek başına basıldığını anlamak için klavye kancası kullanılır: yalnızca "arada başka tuşa basıldı mı" bilgisi tutulur, hangi tuş olduğu saklanmaz. Ayarlar > Dock'tan kapatılınca kanca da kalkar.
- **Özel sekmeler:** yalnızca senin yazdığın adreslere, yalnızca o sekme açıkken istek atılır.
- **Kaldırma:** sorulduğunda "Evet" dersen `data` klasörü de silinir.

Bildirimler yalnızca panel açıkken okunur ve hiçbir yere yazılmaz. Wi-Fi parolası doğrudan Windows'a verilir; Tünek saklamaz, panoya kopyalanmasına da izin vermez. Bağlanma başarısız olursa o denemede yazılan ağ profili silinir.
