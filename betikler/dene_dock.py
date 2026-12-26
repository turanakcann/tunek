"""Dock'u Windows görev çubuğuna dokunmadan dener (yaklaşık 40 sn)."""
from ortak import *
SH = u.GetSystemMetrics(1)
u.GetForegroundWindow.restype = W.HWND
def dock(cls="TunekDock"): return u.FindWindowW(cls, None)
def rect(h):
    r = W.RECT(); u.GetWindowRect(W.HWND(h), C.byref(r)); return r
def grab(name, h=300):
    ImageGrab.grab((mid - 600, SH - h, mid + 600, SH)).save(out / f"{name}.png")
def hits(x, y): return u.WindowFromPoint(W.POINT(x, y)) == dock()
def click(x, y, msg=0x202, wait=0.5):
    r = rect(dock()); u.PostMessageW(W.HWND(dock()), msg, 0, (y - r.top) << 16 | (x - r.left)); time.sleep(wait)

old = W.POINT(); u.GetCursorPos(C.byref(old)); u.SetCursorPos(mid, 500)
first = W.RECT(); u.SystemParametersInfoW(0x30, 0, C.byref(first), 0)
# Kendi deneme pencerelerimiz: sabitleme ve öne getirme bunlarla denenir.
code = "import tkinter as t;r=t.Tk();r.title('Tünek deneme %s');r.geometry('420x260+%s+300');r.after(90000,r.destroy);r.mainloop()"
mine = []
p, exe, conf = start('ekran = "ana"\ndock = true\ndock_gizlenir = false\n')
try:
    time.sleep(2)
    # Tünek'ten sonra açılan pencere dock'ta en sağa gelir; kullanıcınınkilerle karışmaz.
    mine += [subprocess.Popen([sys.executable, "-c", code % (i, 300 + i * 460)]) for i in (1, 2)]; time.sleep(1.8)
    h = dock(); r = rect(h); check("dock görünüyor", bool(u.IsWindowVisible(W.HWND(h)))); print("   yeri", r.left, r.top, r.right, r.bottom)
    work = W.RECT(); u.SystemParametersInfoW(0x30, 0, C.byref(work), 0); print("   çalışma alanı altı", work.bottom)
    check("yer ayırdı", work.bottom <= r.top); grab("50-dock")
    names = [x["name"] for x in __import__("json").loads((conf.parent / "dock.json").read_text(encoding="utf8"))]; print("   sabitler", names)
    # simgelerin üstünde gez, önizlemeler
    found = None
    for x in (r.right - 6 - 14 - 28 - 64 - 28 * 3 - 9 - 19,):
        put(x, r.top + 25, 0.6)
        v = dock("TunekOnizleme")
        if v and u.IsWindowVisible(W.HWND(v)):
            q = rect(v)
            if q.right - q.left > 400: found = x; break
    check("önizleme açıldı", found is not None); grab("51-onizleme")
    put(r.left + 25, r.top + 25, 0.7); grab("52-ipucu")
    if found:
        def real(x, down=2, up=4): put(x, r.top + 25, 0.2); u.mouse_event(down, 0, 0, 0, 0); u.mouse_event(up, 0, 0, 0, 0); time.sleep(0.8)
        def front():
            b = C.create_unicode_buffer(99); u.GetWindowTextW(W.HWND(u.GetForegroundWindow()), b, 99); return b.value
        real(found); a = front(); real(found); b = front(); print("   öndeki", a, "|", b)
        check("tıklama pencereleri dolaşıyor", "deneme" in a and "deneme" in b and a != b)
        mine[1].terminate(); time.sleep(1); real(found) if "1" not in front() else None; real(found); check("tek pencere simge durumuna indi", "deneme" not in front())
        real(found); check("geri geldi", "deneme 1" in front())
        real(found, 8, 16); time.sleep(0.3); grab("55-menu"); m = u.FindWindowW("TunekArama", "Tünek Menü"); check("menü açıldı", bool(m))
        for v in (0x28,) * 4 + (0x0D,): u.keybd_event(v, 0, 0, 0); u.keybd_event(v, 0, 2, 0); time.sleep(0.15)
        time.sleep(0.6); pins = __import__("json").loads((conf.parent / "dock.json").read_text(encoding="utf8")); print("   sabitler", [x["name"] for x in pins]); check("sabitlendi", len(pins) == 3)
        s = subprocess.run([exe]); time.sleep(0.8); w = u.FindWindowW("TunekAyarlar", None); u.PostMessageW(W.HWND(w), 0x202, 0, 215 << 16 | 80); time.sleep(0.5)
        q = rect(w); ImageGrab.grab((q.left, q.top, q.right, q.bottom)).save(out / "56-ayar.png"); u.PostMessageW(W.HWND(w), 0x10, 0, 0)
    put(mid, 500, 1); report("dock", p)
    a = usage(p)[2]; time.sleep(5); b = usage(p)[2]; print(f"   boşta 5 sn işlemci: {b - a:.0f} ms"); check("boşta sakin", b - a < 60)
    conf.write_text(conf.read_text(encoding="utf8").replace("dock_gizlenir = false", "dock_gizlenir = true"), encoding="utf8"); time.sleep(1.2)
    u.SystemParametersInfoW(0x30, 0, C.byref(work), 0); print("   çalışma alanı altı", work.bottom)
    r = rect(dock()); check("gizlendi, altı tıklanır", not hits(mid, r.top + 20)); grab("53-gizli")
    put(mid, r.bottom - 1, 0.9); check("kenara gelince açıldı", hits(mid, r.top + 20)); grab("54-acildi")
    put(mid, 500, 1.2); check("uzaklaşınca gizlendi", not hits(mid, r.top + 20))
    a = usage(p)[2]; time.sleep(4); b = usage(p)[2]; print(f"   gizliyken 4 sn işlemci: {b - a:.0f} ms"); report("dock gizli", p)
finally:
    u.SetCursorPos(old.x, old.y); stop(p); [m.terminate() for m in mine]
time.sleep(0.5); u.SystemParametersInfoW(0x30, 0, C.byref(work), 0); check("yer geri verildi", work.bottom == first.bottom)
sys.exit(bool(bad))
