"""Dock'un üstünde açılan panelleri dener: aramanın işlem bölmesi, bildirimler,
bağlantılar (yaklaşık 75 sn; Gezgin ve Hesap Makinesi'ni kısaca açıp kapatır). Bağlantıya, bildirimlere ve radyolara dokunmaz;
bildirim ve ağ panelinin görüntüsünü almaz, içlerinde kişisel bilgi vardır."""
from ortak import *
import json
SH = u.GetSystemMetrics(1)
u.FindWindowExW.restype = W.HWND; u.FindWindowExW.argtypes = [W.HWND, W.HWND, W.LPCWSTR, W.LPCWSTR]
u.GetWindowTextW.argtypes = [W.HWND, W.LPWSTR, C.c_int]
win = lambda c: u.FindWindowW(c, None)
def rect(h): r = W.RECT(); u.GetWindowRect(W.HWND(h), C.byref(r)); return r
def title():
    h = win("TunekArama"); b = C.create_unicode_buffer(80)
    if h: u.GetWindowTextW(W.HWND(h), b, 80)
    return b.value
def until(f, s=4):
    end = time.time() + s
    while time.time() < end:
        if f(): return True
        time.sleep(0.05)
    return False
def tap(h, x, y, m=(0x201, 0x202)):
    for k in m: u.PostMessageW(W.HWND(h), k, 1, (int(y) << 16) | int(x) & 0xFFFF)
    time.sleep(0.25)
def send(msg, wp): u.PostMessageW(W.HWND(win("TunekArama")), msg, wp, 0)
def key(v, wait=0.2): send(0x100, v); time.sleep(wait)
def text(s):
    for c in s: send(0x102, ord(c))
    time.sleep(1.2)
def pic(name):
    r = rect(win("TunekArama")); time.sleep(0.3); ImageGrab.grab((r.left, r.top, r.right, r.bottom)).save(out / name)

old = W.POINT(); u.GetCursorPos(C.byref(old))
front = u.GetForegroundWindow
p, exe, conf = start('ekran = "ana"\ndock = true\ndock_gizlenir = false\n')
pins = conf.parent / "dock.json"
try:
    check("dock açıldı", until(lambda: win("TunekDock"))); time.sleep(1.5); report("dock", p)
    a = usage(p)[2]; time.sleep(5); base = usage(p)[2] - a
    d = win("TunekDock"); r = rect(d); w, y = r.right - r.left, (r.bottom - r.top) // 2
    tap(d, 20, y); check("arama açıldı", until(lambda: "Arama" in title())); time.sleep(0.8)
    text("powershell"); time.sleep(1); pic("60-powershell.png"); report("arama", p)
    before = len(json.loads(pins.read_text(encoding="utf8")))
    key(0x09); key(0x28); key(0x28); key(0x28); pic("61-sabitle.png"); key(0x0D, 0.6)
    now = json.loads(pins.read_text(encoding="utf8"))
    check("işlem bölmesinden sabitlendi", len(now) == before + 1 and "PowerShell" in now[-1]["name"])
    key(0x0D, 0.6); check("aynı satır geri çıkardı", len(json.loads(pins.read_text(encoding="utf8"))) == before)
    key(0x1B); check("Esc önce listeye döndü", "Arama" in title())
    key(0x1B, 0.5); check("Esc sonra kapattı", not title())

    r = rect(d); w = r.right - r.left
    # Sağdan sola: masaüstü ucu, zil, saat, ses, ağ.
    bell, net = w - 6 - 14 - 14, w - 6 - 14 - 28 - 64 - 28 - 14
    tap(d, bell, y); check("zil bildirimleri açtı", until(lambda: "Bildirim" in title())); time.sleep(1.5)
    b = rect(win("TunekArama")); check("panel ekranın içinde ve dock'un üstünde", b.right <= SW and b.top >= 0 and b.bottom <= rect(d).top + 4)
    report("bildirimler", p)
    tap(d, net, y); check("ağ simgesi bağlantılara geçti", until(lambda: "Bağlantı" in title())); time.sleep(3); report("bağlantılar", p)
    a = usage(p)[2]; time.sleep(6); print(f"   panel açıkken 6 sn işlemci: {usage(p)[2] - a:.0f} ms")
    b = win("TunekArama"); rb = rect(b); tap(b, (rb.right - rb.left) * 3 // 4, 65); time.sleep(0.4)
    check("Bluetooth bölümüne geçince ayakta", p.poll() is None and "Bağlantı" in title())
    tap(d, net, y); check("aynı simge kapattı", until(lambda: not title()))
    tap(d, 20, y); check("arama yeniden açıldı", until(lambda: "Arama" in title())); key(0x1B, 0.6)
    def fresh(cls, had): return [h for h in tops(cls) if h not in had]
    def tops(cls):
        l = []; h = None
        while h := u.FindWindowExW(None, h, cls, None): l.append(h)
        return l
    had = tops("CabinetWClass"); tap(d, 20, y); time.sleep(0.8); text("windows powershell"); time.sleep(1)
    key(0x09); key(0x28); key(0x28); key(0x0D)
    check("dosya konumu Gezgin'de açıldı", until(lambda: fresh("CabinetWClass", had), 8)); check("açınca arama kapandı", not title())
    time.sleep(1)
    for h in fresh("CabinetWClass", had): u.PostMessageW(W.HWND(h), 0x10, 0, 0)
    def calc():
        l = []
        for h in tops("ApplicationFrameWindow"):
            b = C.create_unicode_buffer(60); u.GetWindowTextW(W.HWND(h), b, 60)
            if b.value in ("Hesap Makinesi", "Calculator") and u.IsWindowVisible(W.HWND(h)): l.append(h)
        return l
    had = calc(); tap(d, 20, y); time.sleep(0.8); text("hesap makinesi"); time.sleep(1); pic("62-hesap.png")
    key(0x09); key(0x28); key(0x28); key(0x28); key(0x0D)
    check("mağaza uygulamasının görevi açıldı", until(lambda: set(calc()) - set(had), 10)); time.sleep(1.5)
    for h in set(calc()) - set(had): u.PostMessageW(W.HWND(h), 0x10, 0, 0)
    sizes = []
    for i in range(12):
        for x in (20, bell, net): tap(d, x, y); time.sleep(0.25)
        key(0x1B, 0.3)
        if i in (3, 11): sizes.append(usage(p)[1])
    print("   4. ve 12. turda özel MB:", [round(s, 1) for s in sizes]); check("aç kapa bellek biriktirmiyor", sizes[1] - sizes[0] < 2.5)
    time.sleep(13); report("hepsi kapandıktan sonra", p)
    a = usage(p)[2]; time.sleep(5); ms = usage(p)[2] - a; print(f"   boşta 5 sn işlemci: {ms:.0f} ms"); check("paneller arkada iş bırakmıyor", ms < base + 60)
finally:
    stop(p); u.SetCursorPos(old.x, old.y)
sys.exit(bool(bad))
