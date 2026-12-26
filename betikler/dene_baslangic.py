"""Kurulum seçenekleri, tanıtım turu, Bugün sekmesindeki planlar ve "Windows
açılınca başlat" (yaklaşık 45 sn). Sonda varsayılan kurulumu dener: Windows
görev çubuğu birkaç saniye gizlenir ve geri gelir."""
import datetime as D, json, tomllib, winreg
from ortak import *
RUN = r"Software\Microsoft\Windows\CurrentVersion\Run"
def run():
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, RUN) as h: return winreg.QueryValueEx(h, "Tunek")[0]
    except FileNotFoundError: return None
def win(name): return u.FindWindowW(name, None)
def rect(name): r = W.RECT(); u.GetWindowRect(W.HWND(win(name)), C.byref(r)); return r
def click(name, x, y, wait=0.6): u.PostMessageW(W.HWND(win(name)), 0x202, 0, y << 16 | x); time.sleep(wait)
def snap(r, name): ImageGrab.grab((max(r[0], 0), max(r[1], 0), r[2], r[3])).save(out / f"{name}.png")
def box(r): return r.left, r.top, r.right, r.bottom
def settings(): return tomllib.loads(conf.read_text(encoding="utf8"))
def bar(): return bool(u.IsWindowVisible(W.HWND(win("Shell_TrayWnd"))))
def next_(wait=0.9): click("TunekTur", 374, 164, wait)
def island_step(name, tall):
    r = rect("TunekTur"); check(f"{name}: ada açık, kart altında", is_open(200) and is_open(380) == tall and r.top >= (400 if tall else 262))
    snap((mid - 340, 0, mid + 340, r.bottom + 8), "71-" + name)
def dock_step(name):
    r, d = rect("TunekTur"), rect("TunekDock"); check(f"{name}: kart dock'un üstünde", 0 < r.bottom <= d.bottom - 44)
    snap((mid - 480, r.top - 8, mid + 480, d.bottom), "71-" + name)

before = run(); old = W.POINT(); u.GetCursorPos(C.byref(old)); u.SetCursorPos(mid, 640); had = bar()
p, exe, conf = start()
try:
    time.sleep(1.2); check("seçenekler açıldı, ada henüz yok", bool(win("TunekKurulum")) and not island()); snap(box(rect("TunekKurulum")), "70-secenek")
    click("TunekKurulum", 296, 523); check("vazgeçince çıktı, ayar yazmadı", p.wait(3) == 0 and not conf.exists())

    today = D.date.today().isoformat()
    (conf.parent / "hatirlatici.json").write_text(json.dumps([{"id": i, "at": f"{today} {h}", "text": s, "rung": h < "12"} for i, (h, s) in enumerate(
        [("00:01", "Geçen iş"), ("23:55", "Toplantı"), ("23:56", "Dişçi randevusu"), ("23:57", "Kargoyu al")], 1)]), encoding="utf8")
    p = subprocess.Popen([exe]); time.sleep(1.2)
    click("TunekKurulum", 240, 135, 0.3); click("TunekKurulum", 420, 347, 0.3); snap(box(rect("TunekKurulum")), "70-acik")
    click("TunekKurulum", 392, 523, 2); s = settings()
    check("seçimler yazıldı", (s["tema"], s["renk"], s["dock"], s["gorev_cubugunu_gizle"], s["windows_tusu_arama"], s["dock_gizlenir"], s["dock_yeri"]) == ("acik", "kehribar", True, False, True, False, "orta"))
    check("tur başladı", bool(win("TunekTur"))); snap(box(rect("TunekTur")), "71-merhaba"); check("görev çubuğuna dokunulmadı", bar() == had)
    next_(); island_step("bugun", False)
    # Pencere koordinatı: ada 30 birim içeride. Plana tıklamak takvimi açar.
    click("TunekAda", 30 + 430, 56 + 48); check("plana tıklayınca takvim açıldı", is_open(380))
    next_(); island_step("takvim", True)
    click("TunekTur", 300, 164, 0.9); check("Geri önceki adıma döndü", is_open(200) and not is_open(380))
    next_(); next_(); island_step("arama", True)
    next_(1.2); check("dock adımında ada kapandı", not is_open()); dock_step("dock")
    next_(); dock_step("windows-tusu")
    next_(); check("son adım ortada", rect("TunekTur").top > 200); next_()
    check("tur bitti, dock duruyor", not win("TunekTur") and bool(win("TunekDock")) and not is_open()); report("turdan sonra", p); stop(p)

    p = subprocess.Popen([exe]); time.sleep(1.5); check("ikinci açılışta ne seçenek ne tur", bool(island()) and not win("TunekKurulum") and not win("TunekTur"))
    subprocess.run([exe]); time.sleep(0.7); click("TunekAyarlar", 80, 83, 0.4)
    if before is None:
        click("TunekAyarlar", 622, 418, 0.4); check("açılışta başlama yazıldı", run() == f'"{exe}"')
        click("TunekAyarlar", 622, 418, 0.4); check("geri alındı", run() is None)
    click("TunekAyarlar", 560, 31); check("ayarlardan tur açıldı", bool(win("TunekTur")))
    click("TunekTur", 288, 164); check("Geç turu kapattı", not win("TunekTur")); stop(p)

    conf.unlink(); p = subprocess.Popen([exe]); time.sleep(1.2); click("TunekKurulum", 392, 523, 2.5); s = settings()
    check("varsayılan: dock görünür, çubuk gizli, koyu ve kehribar", (s["tema"], s["renk"], s["dock"], s["gorev_cubugunu_gizle"], s["windows_tusu_arama"], s["dock_tunek_simgeleri"]) == ("koyu", "kehribar", True, True, True, True))
    check("Windows çubuğu gizlendi", not bar() and bool(win("TunekDock")))
    for _ in range(6): next_(0.5)
    dock_step("gorev-cubugu"); stop(p); time.sleep(1); check("kapanınca çubuk geri geldi", bar() == had)
finally:
    if p.poll() is None: stop(p)
    u.SetCursorPos(old.x, old.y)
    if run() != before:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, RUN, 0, winreg.KEY_SET_VALUE) as h:
            winreg.DeleteValue(h, "Tunek") if before is None else winreg.SetValueEx(h, "Tunek", 0, 1, before)
sys.exit(bool(bad))
