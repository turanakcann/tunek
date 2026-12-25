"""Dock'un yeni düğmeleri: simge penceresi, bildirimler, masaüstü, sıralama, boyut (yaklaşık 50 sn).
Windows görev çubuğunu kısa süre gizler ve geri getirir. Kendi simgesini ekleyip tıklamaları sayar."""
from ortak import *
import json, re
SH = u.GetSystemMetrics(1); u.GetForegroundWindow.restype = W.HWND
def win(c): return u.FindWindowW(c, None)
def seen(c): return bool(win(c)) and bool(u.IsWindowVisible(W.HWND(win(c))))
def rect(h): r = W.RECT(); u.GetWindowRect(W.HWND(h), C.byref(r)); return r
def cls(): b = C.create_unicode_buffer(64); u.GetClassNameW(W.HWND(u.GetForegroundWindow()), b, 64); return b.value
def click(x, y, wait=0.8, down=2, up=4): put(x, y, 0.2); u.mouse_event(down, 0, 0, 0, 0); u.mouse_event(up, 0, 0, 0, 0); time.sleep(wait)
def ours():
    a = W.DWORD(); u.GetWindowThreadProcessId(W.HWND(u.GetForegroundWindow()), C.byref(a)); return a.value == p.pid
def esc(name=None):
    """Esc yalnızca deneme penceresine basılır; başka programa giderse onun işini keser."""
    ok = ours() or cls() == "Windows.UI.Core.CoreWindow"
    if name: check(name, ok)
    if ok: u.keybd_event(0x1B, 0, 0, 0); u.keybd_event(0x1B, 0, 2, 0)
    else: u.PostMessageW(W.HWND(island()), 0x1F, 0, 0)
    time.sleep(0.6)
def grab(n): ImageGrab.grab((mid - 300, SH - 180, mid + 300, SH)).save(out / f"{n}.png")
def edit(key, value):
    """Ayar satırını değiştirir, yoksa ekler; Tünek dosyayı kendisi izler."""
    lines = [l for l in conf.read_text(encoding="utf8").splitlines() if not l.startswith(key + " ")]
    conf.write_text("\n".join([f"{key} = {value}", *lines]) + "\n", encoding="utf8"); time.sleep(1.2)
# Deneme simgesi: aldığı mesajları dosyaya yazar.
log = out / "simge.txt"; log.unlink(missing_ok=True); done = out / "simge.txt.dur"; done.unlink(missing_ok=True)
helper = out / "simge.ps1"; helper.write_text("""Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$n = New-Object Windows.Forms.NotifyIcon; $n.Icon = [Drawing.SystemIcons]::Shield; $n.Text = 'Tunek deneme simgesi'; $n.Visible = $true
$n.add_MouseClick({ Add-Content $args[0] $_.Button }.GetNewClosure()) 
$log = '%s'; $n.add_MouseClick({ param($s, $e) Add-Content $log ([string]$e.Button) }); $n.add_MouseDoubleClick({ param($s, $e) Add-Content $log 'Cift' })
$end = (Get-Date).AddSeconds(100); $t = New-Object Windows.Forms.Timer; $t.Interval = 200; $t.add_Tick({ if ((Test-Path ($log + '.dur')) -or (Get-Date) -gt $end) { $n.Visible = $false; $n.Dispose(); [Windows.Forms.Application]::Exit() } }); $t.Start(); [Windows.Forms.Application]::Run()""".replace("$n.add_MouseClick({ Add-Content $args[0] $_.Button }.GetNewClosure()) \n", "") % log, encoding="utf-8-sig")
ps = subprocess.Popen(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(helper)], creationflags=0x08000000)
def icons(*a): return json.loads(subprocess.run([sys.executable, str(Path(__file__).parent / "tepsi_oku.py"), *a], capture_output=True, text=True, encoding="utf8").stdout)
for _ in range(30):
    if any("Tunek deneme" in x for x in icons()): break
    time.sleep(0.3)
old = W.POINT(); u.GetCursorPos(C.byref(old)); u.SetCursorPos(mid, 400)
# Zorla kapatılanlar Windows'un listesinde simge biriktirmemeli.
for hide in ("false", "true"):
    p, exe, conf = start(f'ekran = "ana"\ndock = true\ngorev_cubugunu_gizle = {hide}\n'); time.sleep(1.8); p.kill(); p.wait(); time.sleep(1.5)
    left = icons("--olu").count("Tünek"); print("   zorla kapatınca kalan:", left)
check("gözcü kalan simgeyi sildi", left == 0)
p, exe, conf = start('ekran = "ana"\ndock = true\ndock_gizlenir = false\ngorev_cubugunu_gizle = true\n')
try:
    time.sleep(2.5); d = rect(win("TunekDock")); y = d.top + 20; grab("80-dock"); report("dock", p); check("listede tek Tünek var", icons("--olu").count("Tünek") == 1)
    # sağdan: 6 pay, 14 masaüstü, 28 bildirim, 64 saat, 28 ses, 28 ağ, 28 ok
    desk, note, clock, arrow = d.right - 13, d.right - 34, d.right - 80, d.right - 6 - 14 - 28 - 64 - 28 * 3 + 14
    click(arrow, y, 0.6); check("ok simge penceresini açtı", seen("TunekSimgeler")); check("Windows çubuğu gizli kaldı", not seen("Shell_TrayWnd"))
    b = rect(win("TunekSimgeler")); n = (b.bottom - b.top - 46) // 40 * 6; print("   pencere", b.left, b.top, b.right, b.bottom); report("simgeler açık", p)
    put(b.left + 30, b.top + 30, 0.4); grab("81-simgeler")
    # Deneme simgesinin yerini adından değil sırasından buluruz: listeyi betik de okur.
    names = icons(); print("   ", names)
    i = next(i for i, x in enumerate(names) if "Tunek deneme" in x); x, yy = b.left + 30 + i % 6 * 40, b.top + 30 + i // 6 * 40
    click(x, yy, 0.8); check("sol tık simgeye gitti", log.read_text().split() == ["Left"])
    if not seen("TunekSimgeler"): click(arrow, y, 0.6)
    log.write_text(""); click(x, yy, 0.8, 8, 16); check("sağ tık simgeye gitti", log.read_text().split() == ["Right"])
    if not seen("TunekSimgeler"): click(arrow, y, 0.6)
    log.write_text(""); put(x, yy, 0.2); [u.mouse_event(f, 0, 0, 0, 0) for f in (2, 4, 2, 4)]; time.sleep(0.8); print("   çift:", log.read_text().split()); check("çift tık simgeye gitti", "Cift" in log.read_text())
    if not seen("TunekSimgeler"): click(arrow, y, 0.6)
    i = next(i for i, x in enumerate(names) if x.startswith("Tünek")); click(b.left + 30 + i % 6 * 40, b.top + 30 + i // 6 * 40, 0.8, 8, 16); check("sağ tık programın kendi menüsünü açtı", seen("#32768")); grab("82-menu"); esc("menü klavyeyi aldı"); check("Esc menüyü kapattı", not seen("#32768"))
    if seen("TunekSimgeler"): esc()
    click(arrow, y, 0.5); a = seen("TunekSimgeler"); click(arrow, y, 0.5); check("ok yeniden kapattı", a and not seen("TunekSimgeler"))
    click(arrow, y, 0.5); click(200, 300, 0.5); check("dışarı tıklayınca kapandı", not seen("TunekSimgeler"))
    click(note, y, 1.5); print("   bildirim:", cls()); check("zil Tünek panelini açtı", cls() == "TunekArama"); click(200, 300, 0.6); check("dışarı tıklayınca panel kapandı", not seen("TunekArama"))
    mine = subprocess.Popen([sys.executable, "-c", "import tkinter as t;r=t.Tk();r.title('Tünek deneme');r.geometry('400x200+200+200');r.after(30000,r.destroy);r.mainloop()"]); time.sleep(1.2)
    h = u.FindWindowW("TkTopLevel", "Tünek deneme"); desk = rect(win("TunekDock")).right - 13; click(desk, y, 1.2); print("   masaüstü:", cls(), u.IsIconic(W.HWND(h)), desk, y); check("masaüstü düğmesi küçülttü", bool(u.IsIconic(W.HWND(h))) or cls() in ("WorkerW", "Progman")); desk = rect(win("TunekDock")).right - 13; click(desk, y, 1.2); check("yeniden basınca geri geldi", not u.IsIconic(W.HWND(h)) and cls() not in ("WorkerW", "Progman")); mine.kill(); time.sleep(0.6)
    d = rect(win("TunekDock")); pins = [q["name"] for q in json.loads((conf.parent / "dock.json").read_text(encoding="utf8"))]; a = d.left + 6 + 38 + 9 + 19
    put(a, y, 0.2); u.mouse_event(2, 0, 0, 0, 0); [(u.SetCursorPos(a + k, y), time.sleep(0.02)) for k in range(0, 44, 4)]; u.mouse_event(4, 0, 0, 0, 0); time.sleep(0.4)
    new = [q["name"] for q in json.loads((conf.parent / "dock.json").read_text(encoding="utf8"))]; print("   ", pins, "->", new); check("sürükleyince yer değiştirdi", new == pins[1::-1] + pins[2:])
    put(mid, 400, 0.2); w = d.right - d.left; edit("dock_boyu", '"buyuk"'); q = rect(win("TunekDock")); check("büyük boy", q.bottom - q.top > d.bottom - d.top); grab("83-buyuk")
    edit("dock_boyu", '"kucuk"'); edit("dock_yeri", '"sol"'); q = rect(win("TunekDock")); check("küçük ve solda", q.left < 20 and q.bottom - q.top < d.bottom - d.top); ImageGrab.grab((0, SH - 60, 600, SH)).save(out / "84-sol.png")
    edit("dock_gizli_dugmeler", '["bildirimler", "masaustu", "simgeler"]'); q2 = rect(win("TunekDock")); check("düğmeler kapandı", q2.right - q2.left != q.right - q.left)
    click(q2.left + 10, q2.top + 15, 1, 8, 16); check("Başlat menüsü açıldı", bool(u.FindWindowW("TunekArama", "Tünek Menü"))); ImageGrab.grab((0, SH - 460, 600, SH)).save(out / "85-baslat-menu.png"); esc("dock menüsü klavyeyi aldı")
    click(q2.left + 10, q2.top + 15, 0.8, 8, 16)
    if ours():
        for v in (0x28,) * 4 + (0x0D,): u.keybd_event(v, 0, 1, 0); u.keybd_event(v, 0, 3, 0); time.sleep(0.08)
        time.sleep(1.5)
    box = u.FindWindowW("#32770", "Çalıştır"); check("menüden Çalıştır açıldı", bool(box)); u.PostMessageW(W.HWND(box), 0x10, 0, 0); time.sleep(0.4)
    # Windows, çubuğu yeni gizlenmişken (~7 sn) Win+Tab'a da yanıt vermez; o süre geçene kadar yeniden dene.
    for i in range(6):
        click(q2.left + 54, q2.top + 15, 2)
        if cls() == "Windows.UI.Core.CoreWindow": break
    print("   görev görünümü:", cls(), "deneme", i + 1); check("görev görünümü açıldı", cls() == "Windows.UI.Core.CoreWindow"); esc()
    a = usage(p)[2]; time.sleep(4); b = usage(p)[2]; print(f"   boşta 4 sn işlemci: {b - a:.0f} ms"); check("boşta sakin", b - a < 60); report("sonunda", p)
finally:
    u.mouse_event(4, 0, 0, 0, 0); u.SetCursorPos(old.x, old.y); stop(p); done.write_text(""); ps.wait(5); time.sleep(0.5); check("Windows çubuğu geri geldi", seen("Shell_TrayWnd"))
sys.exit(bool(bad))
