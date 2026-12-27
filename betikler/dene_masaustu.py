"""Masaüstünü gösteren kısayollar Tünek'i de götürüyor mu? (yaklaşık 45 sn)

Pencereleri kısa süre indirip geri getirir. `--explorer` ayrıca Explorer'ı yeniden
başlatır; açık klasör pencereleri kapanacağı için istenmedikçe yapılmaz.
Yalnızca bir bölüm: `kisayol`, `ortu`, `iyiles`. `goz` (Win+virgül) da istenince
koşar, hep tek başına: taklit tuşla açılan göz atma Tünek'siz de kapanmayabiliyor
ve sonraki bölümlerin üstünü örter."""
from ortak import *
WIN, CTRL, ALT, TAB, D, M, F4, COMMA = 0x5B, 0x11, 0x12, 0x09, 0x44, 0x4D, 0x73, 0xBC
SH = u.GetSystemMetrics(1)
u.GetForegroundWindow.restype = W.HWND
u.GetWindowLongPtrW.restype = C.c_ssize_t
u.SetWindowPos.argtypes = [W.HWND, W.HWND, C.c_int, C.c_int, C.c_int, C.c_int, W.UINT]

if "--pencere" in sys.argv:
    # Çerçevesiz tam ekran pencere; küçültme düğmesi olmayanı Win+D indiremez.
    style = int(sys.argv[-1], 16)
    u.CreateWindowExW.restype = W.HWND
    u.CreateWindowExW(0, "STATIC", "Tünek tam ekran", 0x90000000 | style, 0, 0, SW, SH, None, None, None, None)
    m = W.MSG()
    while u.GetMessageW(C.byref(m), None, 0, 0) > 0: u.DispatchMessageW(C.byref(m))
    sys.exit()

def dock(): return u.FindWindowW("TunekDock", None)
def top(h): return bool(u.GetWindowLongPtrW(W.HWND(h), -20) & 8)
def cloaked(h):
    c = W.DWORD(); C.windll.dwmapi.DwmGetWindowAttribute(W.HWND(h), 14, C.byref(c), 4); return c.value
def name(h):
    b = C.create_unicode_buffer(99); u.GetClassNameW(W.HWND(h), b, 99); return b.value
def up(h): return bool(u.IsWindowVisible(W.HWND(h))) and not cloaked(h) and top(h)
def here(what):
    """Ada ve dock gerçekten ekranda ve üstte mi?"""
    r = W.RECT(); u.GetWindowRect(W.HWND(dock()), C.byref(r))
    for n, h, x, y in (("ada", island(), mid, 8), ("dock", dock(), mid, (r.top + r.bottom) // 2)):
        over = u.WindowFromPoint(W.POINT(x, y)); ok = up(h) and over == h
        check(f"{what}: {n} duruyor", ok)
        if not ok: print(f"    görünür {u.IsWindowVisible(W.HWND(h))}, gizlenmiş {cloaked(h)}, üstte {top(h)}, noktadaki {name(over)}, öndeki {name(u.GetForegroundWindow() or 0)}")
def pixels():
    a = ImageGrab.grab((mid - 60, 4, mid + 60, 24)).convert("RGB"); return list(a.getdata())
def differ(a, b): return sum(sum(abs(x - y) for x, y in zip(p, q)) > 60 for p, q in zip(a, b)) / len(a)
def gone(sec, act):
    """`act` sürerken ve sonrasında kaybolan süre, sn."""
    out_ = {"ada": 0.0, "dock": 0.0}; run = [True]
    def look():
        while run[0]:
            for n, h in (("ada", island()), ("dock", dock())): out_[n] += 0.02 * (not u.IsWindowVisible(W.HWND(h)))
            time.sleep(0.02)
    t = threading.Thread(target=look); t.start(); act(); time.sleep(sec); run[0] = False; t.join(); return out_

kids = []
def full(style):
    kids.append(subprocess.Popen([sys.executable, __file__, "--pencere", style])); time.sleep(1)
def normal():
    code = "import tkinter as t;r=t.Tk();r.title('Tünek deneme');r.geometry('420x260+300+300');r.lift();r.focus_force();r.after(90000,r.destroy);r.mainloop()"
    kids.append(subprocess.Popen([sys.executable, "-c", code])); time.sleep(1.6)
def end():
    while kids: kids.pop().terminate()
    time.sleep(1)

def kisayol():
    normal(); here("pencere açık")
    for n, keys in (("Win+D", (WIN, D)), ("Win+D geri", (WIN, D)), ("Win+M", (WIN, M))):
        chord(*keys); time.sleep(0.8); here(n)
    chord(WIN, CTRL, D); time.sleep(1.2); here("yeni masaüstü")
    chord(WIN, CTRL, F4); time.sleep(1.2); here("masaüstü kapandı")
    print("    Alt+Tab sırasında kaybolma", gone(1.5, lambda: chord(ALT, TAB))); here("Alt+Tab")
    print("    görev görünümünde kaybolma", gone(1.2, lambda: chord(WIN, TAB))); chord(0x1B); time.sleep(2); here("görev görünümü kapandı")
    end()

def goz():
    normal(); under = lambda: list(ImageGrab.grab((400, 420, 520, 440)).convert("RGB").getdata()); a, w = pixels(), under()
    u.keybd_event(WIN, 0, 0, 0); u.keybd_event(COMMA, 0, 0, 0); time.sleep(1.2); a, w = differ(a, pixels()), differ(w, under())
    u.keybd_event(COMMA, 0, 2, 0); u.keybd_event(WIN, 0, 2, 0); time.sleep(0.6)
    print(f"    göz atma: adanın yerinde değişen %{100 * a:.0f}, pencerede %{100 * w:.0f}, bitince öndeki {name(u.GetForegroundWindow() or 0)}")
    # Göz atma Windows ayarlarında kapalı olabilir; o zaman ada da denenmiş olmaz.
    check("Win+virgül: ada duruyor", a < 0.4) if w > 0.2 else print("    göz atma açılmadı, denenemedi")
    end()

def ortu():
    for n, style in (("küçültülemeyen", "0"), ("küçültülebilen", "20000")):
        full(style)
        check(f"{n} tam ekran öndeyken gizlendi", not u.IsWindowVisible(W.HWND(island())))
        normal(); time.sleep(1.6); here(f"{n} tam ekranın üstünde pencere")
        chord(WIN, D); time.sleep(1); here(f"{n} tam ekran, Win+D"); shot(f"61-ortu-{style}", SH); time.sleep(2); here(f"{n} tam ekran, Win+D 3 sn")
        chord(WIN, D); time.sleep(1); end(); time.sleep(1.6); here(f"{n} tam ekran kapandı")

def iyiles():
    normal()
    for n, h in (("ada", island()), ("dock", dock())):
        u.ShowWindow(W.HWND(h), 0); time.sleep(0.1); chord(WIN, D); time.sleep(0.8); check(f"dışarıdan gizlenen {n} geri geldi", up(h))
        u.SetWindowPos(h, 1, 0, 0, 0, 0, 0x13); time.sleep(0.1); chord(WIN, D); time.sleep(0.8); check(f"alta atılan {n} geri geldi", up(h))
    end()

def explorer():
    w = W.RECT(); area = lambda: (u.SystemParametersInfoW(0x30, 0, C.byref(w), 0), w.bottom)[1]
    r = W.RECT(); wide = lambda: (u.GetWindowRect(W.HWND(dock()), C.byref(r)), r.right - r.left)[1]
    x = wide(); normal(); print("    dock eni", x, "->", wide()); check("önce: dock yeni pencereyi duyuyor", wide() > x); end()
    a = area(); subprocess.run(["taskkill", "/f", "/im", "explorer.exe"], capture_output=True)
    for _ in range(40):
        time.sleep(0.25)
        if u.FindWindowW("Shell_TrayWnd", None): break
    else: subprocess.Popen(["explorer.exe"])
    time.sleep(6); here("Explorer yeniden başladı"); b = area(); print("    çalışma alanı altı", a, "->", b); check("dock'un yeri korundu", b == a)
    x = wide(); normal(); print("    dock eni", x, "->", wide()); check("sonra: dock yeni pencereyi duyuyor", wide() > x)
    chord(WIN, D); time.sleep(1); here("sonra Win+D"); chord(WIN, D); time.sleep(0.6)

old = W.POINT(); u.GetCursorPos(C.byref(old)); u.SetCursorPos(mid, SH // 2)
parts = {"kisayol": kisayol, "goz": goz, "ortu": ortu, "iyiles": iyiles}
want = [a for a in sys.argv[1:] if a in parts] or ([] if "--explorer" in sys.argv else [x for x in parts if x != "goz"])
p, exe, conf = start('ekran = "ana"\ndock = true\ndock_gizlenir = false\n')
try:
    time.sleep(2.5)
    for a in want: print("==", a); parts[a]()
    if "--explorer" in sys.argv: print("== explorer"); explorer()
finally:
    end(); u.SetCursorPos(old.x, old.y); stop(p)
sys.exit(bool(bad))
