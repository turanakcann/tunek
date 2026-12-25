"""Windows tuşuyla dock aramasını dener (yaklaşık 45 sn). Görev çubuğuna
dokunmaz; Windows tuşuna gerçekten basar. Harfler yalnızca arama penceresine gider."""
from ortak import *
SH = u.GetSystemMetrics(1); u.GetForegroundWindow.restype = W.HWND
WIN, CTRL, ESC, D = 0x5B, 0x11, 0x1B, 0x44
def find(): return u.FindWindowW("TunekArama", None)
def cls():
    b = C.create_unicode_buffer(64); u.GetClassNameW(W.HWND(u.GetForegroundWindow()), b, 64); return b.value
def key(v, up): u.keybd_event(v, 0, (2 if up else 0) | (1 if v == WIN else 0), 0)
def tap(*keys, wait=0.7):
    for x in keys: key(x, 0); time.sleep(0.03)
    for x in reversed(keys): key(x, 1); time.sleep(0.03)
    time.sleep(wait)
def msg(m, w=0, l=0, wait=0.05): u.PostMessageW(W.HWND(find()), m, w, l); time.sleep(wait)
def write_(s, wait=1.0):
    for c in s: msg(0x102, ord(c), 0, 0.02)
    time.sleep(wait)
def start_open(): return cls() == "Windows.UI.Core.CoreWindow"
def grab(name): ImageGrab.grab((mid - 600, SH - 520, mid + 600, SH)).save(out / f"{name}.png")
def rect(h): r = W.RECT(); u.GetWindowRect(W.HWND(h), C.byref(r)); return r
def set_(a, b): conf.write_text(conf.read_text(encoding="utf8").replace(a, b), encoding="utf8"); time.sleep(1)

old = W.POINT(); u.GetCursorPos(C.byref(old)); u.SetCursorPos(mid, 400)
print("basılı tuşlar:", [hex(v) for v in range(8, 255) if u.GetAsyncKeyState(v) & 0x8000])
mine = subprocess.Popen([sys.executable, "-c", "import tkinter as t;r=t.Tk();r.title('Tünek deneme');r.geometry('400x200+200+200');r.after(80000,r.destroy);r.mainloop()"])
p, exe, conf = start('ekran = "ana"\ndock = true\ndock_gizlenir = false\n'); full = None
try:
    time.sleep(2); u.SetCursorPos(400, 300); u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0); time.sleep(0.4); u.SetCursorPos(mid, 400)
    before = u.GetForegroundWindow(); report("dock", p)
    ok = 0
    for _ in range(5):
        tap(WIN); a = bool(find()) and u.GetForegroundWindow() == find(); tap(WIN); ok += a and not find()
    check(f"Windows tuşu 5 kez açıp kapattı ({ok}/5)", ok == 5); check("önceki pencere öne döndü", u.GetForegroundWindow() == before)
    check("Windows tuşu takılı kalmadı", not u.GetAsyncKeyState(WIN) & 0x8000)
    tap(WIN, wait=1.6); check("Başlat açılmadı", not start_open()); grab("70-arama-bos"); r = rect(find()); d = rect(u.FindWindowW("TunekDock", None))
    print("   arama", r.left, r.top, r.right, r.bottom, "dock", d.left, d.top, d.right, d.bottom); check("dock'un hemen üstünde", 0 < d.top - r.bottom < 16)
    msg(0x20A, (-360 & 0xFFFF) << 16, 0, 0.8); grab("71-kaydi")
    write_("not"); grab("72-arama"); report("arama açık", p); msg(0x100, ESC, 0, 0.4); check("Esc kapattı", not find())
    tap(WIN, D, wait=1.2); check("Win+D aramayı açmadı", not find()); tap(WIN, D, wait=1.2)
    tap(CTRL, WIN); check("Ctrl+Win aramayı açmadı", not find())
    tap(CTRL, ESC, wait=1.2); check("Ctrl+Esc Başlat'ı açtı", start_open()); tap(ESC)
    x, y = d.left + 25, d.top + 20
    def click(x, y): put(x, y, 0.2); u.mouse_event(2, 0, 0, 0, 0); u.mouse_event(4, 0, 0, 0, 0); time.sleep(0.8)
    click(x, y); check("Başlat düğmesi aramayı açtı", bool(find()))
    click(x, y); check("yeniden basınca kapandı", not find())
    click(x, y); click(300, 330); check("dışarı tıklayınca kapandı", not find())
    tap(WIN); r = rect(find()); click(r.right - 32, r.bottom - 32); time.sleep(0.6); check("köşedeki düğme Windows Başlat'ını açtı", start_open() and not find()); tap(ESC)
    put(mid, 400, 0.1)
    def pads(): return set(subprocess.run(["tasklist", "/fo", "csv", "/nh", "/fi", "imagename eq notepad.exe"], capture_output=True, text=True, errors="replace").stdout.split('","')[1::4])
    had = pads(); tap(WIN); write_("notepad", 1.0); grab("73-notepad"); msg(0x100, 0x0D, 0, 2); new = pads() - had
    check("Enter uygulamayı açtı ve arama kapandı", len(new) == 1 and not find())
    for n in new: subprocess.run(["taskkill", "/f", "/pid", n], capture_output=True)
    # Müzik çalıyorsa ada zaten geniştir; bu yüzden eni değil içi karşılaştırılır.
    def face(): return ImageGrab.grab((mid - 110, 4, mid + 60, 26)).tobytes()
    a = face(); time.sleep(0.4); same = a == face(); tap(0x14, wait=0.5); b = face(); tap(0x14, wait=0.3); check("Caps Lock bildirimi kancayla da geliyor", same and a != b)
    set_("dock_gizlenir = false", "dock_gizlenir = true") if "dock_gizlenir = false" in conf.read_text(encoding="utf8") else None
    def up(): return u.WindowFromPoint(W.POINT(mid, rect(u.FindWindowW("TunekDock", None)).top + 20)) == u.FindWindowW("TunekDock", None)
    time.sleep(0.6); check("dock gizli", not up()); tap(WIN, wait=0.9); check("Windows tuşu dock'u da getirdi", up() and bool(find())); time.sleep(1); check("ararken gizlenmedi", up())
    tap(WIN, wait=1.2); check("kapanınca yine gizlendi", not up())
    full = subprocess.Popen([sys.executable, "-c", "import tkinter as t;r=t.Tk();r.attributes('-fullscreen',1);r.attributes('-topmost',1);r.after(300,r.focus_force);r.after(9000,r.destroy);r.mainloop()"])
    time.sleep(2.2); click(300, 330); tap(WIN, wait=1.2); check("tam ekranda tuş Windows'un", not find()); print("   öndeki", cls()); tap(ESC) if start_open() else None; full.kill(); time.sleep(2)
    set_("windows_tusu_arama = true", "windows_tusu_arama = false") if "windows_tusu" in conf.read_text(encoding="utf8") else conf.write_text(conf.read_text(encoding="utf8") + "windows_tusu_arama = false\n", encoding="utf8"); time.sleep(1)
    tap(WIN, wait=1.2); check("ayar kapalıyken Başlat açılır", start_open() and not find()); tap(ESC)
    a = usage(p)[2]; time.sleep(4); b = usage(p)[2]; print(f"   boşta 4 sn işlemci: {b - a:.0f} ms"); check("boşta sakin", b - a < 60); report("sonunda", p)
finally:
    key(WIN, 1) if u.GetAsyncKeyState(WIN) & 0x8000 else None
    u.SetCursorPos(old.x, old.y); mine.kill(); full and full.kill(); stop(p)
sys.exit(bool(bad))
