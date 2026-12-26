# Ölçümler

Windows 10 22H2, 1920x1080 %100, release derlemesi, `betikler/dene.py`.

| Tarih | Aşama | Kapalı (özel) | Açık (özel) | Kapandıktan 20+ sn sonra | Boşta işlemci (20 sn) |
|---|---|---|---|---|---|
| 2026-12-23 | 1, ilk hali (donanım D3D, yay) | 36,2 MB | 36,5 MB | 36,6 MB | 859 ms |
| 2026-12-23 | 1 (WARP, bezier) | 6,5 MB | 8,4 MB | 8,0 MB | 0 ms |
| 2026-12-23 | 2 (sekmeler, ayarlar) | 6,5 MB | 8,4 MB (ayarlar açık 9,7) | 9,2 MB | 0 ms (15 sn) |
| 2026-12-23 | 3 (müzik, kontroller, bildirim) | 7,1 MB | 9,1 MB (müzik 10,8, kontroller 12,5) | 9,6 MB, medya denemesinden sonra 11,0 | 0 ms (15 sn) |
| 2026-12-23 | 4-8, sürüm 1.0.0 | 7,6 MB | 9,4 MB (müzik 9,9, kontroller 11,7, özel sekme 12,8, arama 15,8, pano 17,6) | 9,7 MB, aramadan sonra 14,8 | 0 ms (15 sn) |
| 2026-12-23 | 7, dock açık | 12,2 MB (gizli), 14,4 MB (önizlemeden sonra) | | | 0-16 ms (4-5 sn) |
| 2026-12-23 | 1.1.0, ince dock ve Windows tuşu | 13,3 MB (dock açık), 12,2 MB (gizli) | dock araması 18,7 MB | 15,7 MB | 0 ms (4 sn) |
| 2026-12-23 | 1.2.0, simgeler ve yeni düğmeler | 15,3 MB (dock açık), 13,0 MB (gizli) | dock araması 20,1 MB | 14,6 MB | 0 ms (8 sn) |
| 2026-12-23 | 1.3.0, Tünek simgeleri | 12,2 MB (dock açık), 13,0 MB (gizli, önizlemeden sonra) | dock araması 16,0 MB | 13,8 MB | 0 ms (8 sn) |
| 2026-12-23 | 1.4.0, işlem bölmesi ve paneller | 11,9 MB (dock açık) | arama 22,9, bildirimler 22,4, bağlantılar 22,9 MB | 17,4 MB (paneller kapandıktan sonra) | panel açmadan ve açıp kapattıktan sonra aynı: 24 sn'de 126 ms |
| 2026-12-23 | 1.4.1, aramada Tünek simgeleri | 12,2 MB (dock açık) | arama 21,2 MB (aynı koşulda 1.4.0: 20,3) | ölçülmedi | arama başına işlemci 786 ms (1.4.0: 880) |
| 2026-12-23 | 1.6.0, Liquid Glass | 13,4 MB (dock açık; düz zeminde 11,7) | ses 13,8, ada 13,7 MB | ölçülmedi | boşta 5 sn'de 0 ms; arkada hareket varken DWM ortalama %14 (düz %9, Tünek kapalı %13; tek çekirdek, 6 örnek, oynak) |
| 2026-12-23 | 1.5.0, ses, takvim, güç, menü | 11,4 MB (dock açık) | ses 12,6, takvim 16,6, güç 18,8 MB (art arda açılınca) | 17,0 MB (paneller kapandıktan sonra) | ses paneli açıkken 5 sn'de 31 ms, boşta 0 ms |
| 2026-12-26 | 1.7.0, planlar, kurulum seçenekleri, tur | 8,6 MB (dock kapalı), 15,5 MB (dock açık, önizlemeden sonra) | ada 10,1, arama 16,2, pano 17,8 MB | 10,0 MB; turdan sonra 16,0 MB (dock açık) | dock açıkken 5 sn'de 0 ms |
| 2026-12-26 | 1.8.0, güncelleme | 8,6 MB (dock kapalı), güncelleme denetiminden sonra 9,3 | ada 10,1 MB; turdan sonra 16,3 MB (dock açık) | 11,5 MB | denetim kapalıyken 54 sn'de 0 ms; denetim günde bir kez 31 ms |

Parça çalarken ada kapalıysa işlemci 6 saniyede 0 ms.

Çalışma kümesi 26-58 MB (en çok arama ve pano açıkken; simgeler ve Windows kabuğu yüklenir). İşlemci süresi 15,6 ms'lik adımlarla ölçülür; tek adım gürültüdür. Görev çubuğu gizliyken ayrıca küçük bir gözcü süreç çalışır; belleği bu tabloda yoktur.

1.1.0 ve 1.2.0 aynı koşulda art arda (`betikler/olc_hiz.py`, bilgisayar kullanımdayken): dock aramasının listesi 343-367 ms → 120-177 ms (ilk açılış 356 → 347 ms), açılış başına işlemci 271 → 109 ms. Uygulama listesi artık bellekte tutuluyor. Özel bellek aynı (15,2 / 15,6 MB). Ölçümler yalnızca aynı koşulda karşılaştırılmalı: boştaki bilgisayarda 1.1.0 28-51 ms vermişti.
