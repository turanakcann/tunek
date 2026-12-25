"""Windows görev çubuğunu gizleme ve her koşulda geri getirme (yaklaşık 45 sn).
Ne olursa olsun sonda çubuk ilk haline döner."""
from ortak import *
SH = u.GetSystemMetrics(1)
class Bar(C.Structure):
    _fields_ = [("cb", W.DWORD), ("h", W.HWND), ("msg", W.UINT), ("edge", W.UINT), ("rc", W.RECT), ("lp", W.LPARAM)]
sh = C.windll.shell32; sh.SHAppBarMessage.restype = C.c_size_t; u.GetForegroundWindow.restype = W.HWND
def tray(): return u.FindWindowW("Shell_TrayWnd", None)
def state(new=None):
    b = Bar(); b.cb = C.sizeof(b); b.h = tray()
    if new is None: return sh.SHAppBarMessage(4, C.byref(b))
    b.lp = new; sh.SHAppBarMessage(10, C.byref(b))
u.MonitorFromWindow.restype = W.HANDLE; u.FindWindowExW.restype = W.HWND; u.FindWindowExW.argtypes = [W.HWND, W.HWND, W.LPCWSTR, W.LPCWSTR]
def others():
    l, h = [], None
    while h := u.FindWindowExW(None, h, "Shell_SecondaryTrayWnd", None): l.append(h)
    return l
def shown(): return [bool(u.IsWindowVisible(W.HWND(h))) for h in [tray(), *others()]]
def seen(): return any(shown())
def work():
    r = W.RECT(); u.SystemParametersInfoW(0x30, 0, C.byref(r), 0); return r.bottom
def cls(h): b = C.create_unicode_buffer(64); u.GetClassNameW(W.HWND(h), b, 64); return b.value
def back(name, wait=5):
    end = time.time() + wait
    while time.time() < end and not (all(shown()) and state() == first[0] and work() == first[1]): time.sleep(0.05)
    check(name, all(shown()) and state() == first[0] and work() == first[1]); print("   kalan süre", round(end - time.time(), 1))
def click(dx, down=2, up=4):
    r = W.RECT(); u.GetWindowRect(W.HWND(u.FindWindowW("TunekDock", None)), C.byref(r))
    put((r.right if dx < 0 else r.left) + dx, r.top + 25, 0.3); u.mouse_event(down, 0, 0, 0, 0); u.mouse_event(up, 0, 0, 0, 0)

conf_text = 'ekran = "ana"\ndock = true\ndock_gizlenir = false\ngorev_cubugunu_gizle = true\nwindows_tusu_arama = false\n'
first = (state(), work()); print("ilk durum", first, seen()); assert seen()
old = W.POINT(); u.GetCursorPos(C.byref(old)); u.SetCursorPos(mid, 500); procs = []
def go(text=conf_text):
    global conf
    p, exe, conf = start(text); procs.append(p); time.sleep(2.2); return p, exe
try:
    p, exe = go(); f = conf.parent / "gorev-cubugu.json"
    check("çubuk gizlendi", not seen()); check("eski durum yazılı", f.exists()); print("  ", f.read_text().split(), "çalışma alanı", work())
    ImageGrab.grab((0, SH - 60, SW, SH)).save(out / "60-yalniz.png")
    a = usage(p)[2]; time.sleep(4); print(f"   boşta 4 sn işlemci: {usage(p)[2] - a:.0f} ms"); report("dock tek başına", p)
    for i, h in enumerate(others()):
        m = W.RECT(); mi = (W.DWORD * 10)(40); C.windll.user32.GetMonitorInfoW(W.HANDLE(u.MonitorFromWindow(W.HWND(h), 2)), mi); m.left, m.top, m.right, m.bottom = [C.c_long(v).value for v in mi[1:5]]
        put((m.left + m.right) // 2, m.bottom - 200, 0.2); put((m.left + m.right) // 2, m.bottom - 1, 1.5); check(f"{i + 2}. ekranda imleç alta inince çubuk çıkmadı", not seen())
        ImageGrab.grab((m.left, m.bottom - 60, m.right, m.bottom), all_screens=True).save(out / f"6{4 + i}-ekran{i + 2}.png")
    # Sağ tık menüsünün üçüncü satırı: saat ayarları, masaüstü, görev çubuğu.
    click(-6 - 14 - 28 - 32, 8, 16); time.sleep(0.6)
    for v in (0x28, 0x28, 0x28, 0x0D): u.keybd_event(v, 0, 1, 0); u.keybd_event(v, 0, 3, 0); time.sleep(0.1)
    time.sleep(0.8); check("menü çubukları getirdi", all(shown())); ImageGrab.grab((0, SH - 60, SW, SH)).save(out / "61-ok.png")
    put(mid, 400, 0.2)
    fore = u.GetForegroundWindow(); print("   öndeki", cls(fore))
    u.keybd_event(0x1B, 0, 0, 0); u.keybd_event(0x1B, 0, 2, 0); time.sleep(1.5); check("çubuk hemen kaçmadı", seen()); time.sleep(3.6); check("kullanılmayınca gitti", not seen())
    time.sleep(1); click(25); time.sleep(1.2)
    if cls(u.GetForegroundWindow()) != "Windows.UI.Core.CoreWindow": click(25); time.sleep(1.2)  # Windows ilk isteği arada bir yutar
    print("   Başlat:", cls(u.GetForegroundWindow()));
    check("Başlat açıldı", cls(u.GetForegroundWindow()) == "Windows.UI.Core.CoreWindow")
    u.keybd_event(0x1B, 0, 0, 0); u.keybd_event(0x1B, 0, 2, 0); time.sleep(1.5); check("Başlat'tan sonra çubuk gizli", not seen())
    u.PostMessageW(W.HWND(island()), u.RegisterWindowMessageW("TaskbarCreated"), 0, 0); time.sleep(0.6); check("Explorer yenilenince gizli kaldı", not seen())
    p.kill(); back("çökünce geri geldi"); time.sleep(1); check("kayıt silindi", not f.exists())
    p, exe = go(); check("yeniden gizlendi", not seen())
    kids = subprocess.run(["powershell", "-NoProfile", "-c", f"(Get-CimInstance Win32_Process -Filter 'ParentProcessId={p.pid}').ProcessId"], capture_output=True, text=True).stdout.split()
    check("gözcü ayakta", len(kids) == 1)
    for x in kids: subprocess.run(["taskkill", "/f", "/pid", x], capture_output=True)
    p.kill(); time.sleep(1); check("gözcü de ölünce çubuk gizli kalır", not seen())
    conf.write_text('dock = false\n', encoding="utf8"); p = subprocess.Popen([exe]); procs.append(p); back("sonraki açılışta düzeldi"); stop(p); time.sleep(1)
    p, exe = go(conf_text.replace("windows_tusu_arama = false", "windows_tusu_arama = true")); check("gizlendi", not seen())
    u.keybd_event(0x5B, 0, 1, 0); u.keybd_event(0x5B, 0, 3, 0); time.sleep(1); check("Windows tuşu dock aramasını açtı, çubuk gizli kaldı", bool(u.FindWindowW("TunekArama", None)) and not seen());
    stop(p); back("normal çıkışta geri geldi", 2)
finally:
    for p in procs:
        if p.poll() is None: p.kill()
    time.sleep(1); u.SetCursorPos(old.x, old.y)
    if state() != first[0]: print("ELLE geri yükleme: durum"); state(first[0])
    if not seen(): print("ELLE geri yükleme: görünürlük"); u.ShowWindow(W.HWND(tray()), 8)
    time.sleep(0.5); print("son durum", (state(), work()), seen())
sys.exit(bool(bad))
