"""Canlı deneme betiklerinin ortak yardımcıları."""
import atexit, ctypes as C, ctypes.wintypes as W, shutil, subprocess, sys, tempfile, threading, time, tkinter as tk
from pathlib import Path
from PIL import ImageGrab

sys.stdout.reconfigure(encoding="utf8")
C.windll.shcore.SetProcessDpiAwareness(2)
u, k, ps = C.windll.user32, C.windll.kernel32, C.windll.psapi
u.FindWindowW.restype = u.WindowFromPoint.restype = u.GetAncestor.restype = W.HWND
u.WindowFromPoint.argtypes = [W.POINT]
u.IsWindowVisible.argtypes = u.GetWindowThreadProcessId.argtypes = None
root = Path(__file__).parent.parent
out = root / ".tmp"; out.mkdir(exist_ok=True)
SW = u.GetSystemMetrics(0); mid = SW // 2
bad = []

def check(name, ok):
    print("TAMAM" if ok else "HATA ", name)
    if not ok: bad.append(name)

def shot(name, h=320):
    ImageGrab.grab((mid - 420, 0, mid + 420, h)).save(out / f"{name}.png")

class Mem(C.Structure):
    _fields_ = [("cb", W.DWORD), ("faults", W.DWORD)] + [(n, C.c_size_t) for n in
        "peak ws qpp qp qnp qn page peakpage private".split()]

def usage(p):
    h = int(p._handle); m = Mem(); m.cb = C.sizeof(m)
    ps.GetProcessMemoryInfo(W.HANDLE(h), C.byref(m), m.cb)
    t = [W.FILETIME() for _ in range(4)]
    k.GetProcessTimes(W.HANDLE(h), *[C.byref(x) for x in t])
    cpu = sum((x.dwHighDateTime << 32 | x.dwLowDateTime) for x in t[2:]) / 1e4
    return m.ws / 2**20, m.private / 2**20, cpu

def report(name, p):
    ws, pr, _ = usage(p); print(f"BELLEK {name}: çalışma kümesi {ws:.1f} MB, özel {pr:.1f} MB")

def put(x, y, wait, nudge=False):
    """İmleci koyup bekler; bu arada biri fareyi oynatırsa yeniden dener."""
    for _ in range(8):
        if nudge: u.SetCursorPos(mid, 700); time.sleep(0.7); u.SetCursorPos(x - 1, y); time.sleep(0.03)
        u.SetCursorPos(x, y); end = time.time() + wait
        at = W.POINT(); still = True
        while still and time.time() < end:
            time.sleep(0.02); u.GetCursorPos(C.byref(at)); still = (at.x, at.y) == (x, y)
        if still: return
    sys.exit("Fare sürekli kullanılıyor; deneme yarıda bırakıldı.")

def start(config=""):
    """Kendi klasöründe başlatır: kullanıcının ayarlarına dokunmaz."""
    if u.FindWindowW("TunekAda", None): sys.exit("Tünek zaten çalışıyor; önce kapatın.")
    # Her seferinde yeni klasör: eskisini kullanıcı gerçekten kullanıyor olabilir.
    home = Path(tempfile.mkdtemp(prefix="deneme-", dir=out)); (home / "data").mkdir()
    atexit.register(clean, home)
    exe = shutil.copy(root / "target/release/tunek.exe", home)
    # Denemeler GitHub'a bağlanmasın; denetim boşta ölçümüne de karışır.
    if config and "guncelleme" not in config: config = 'guncelleme = "kapali"\n' + config
    if config: (home / "data/config.toml").write_text(config, encoding="utf8")
    return subprocess.Popen([exe]), exe, home / "data/config.toml"

def clean(home):
    """Yalnızca bu çalışmanın açtığı klasörü siler."""
    for _ in range(20):
        if "--birak" in sys.argv: return
        shutil.rmtree(home, ignore_errors=True)
        if not home.exists(): return
        time.sleep(0.2)

def stop(p):
    if p.poll() is None and "--birak" not in sys.argv:
        u.PostMessageW(W.HWND(u.FindWindowW("TunekAda", None)), 0x10, 0, 0)
        try: check("temiz kapandı", p.wait(5) == 0)
        except subprocess.TimeoutExpired: check("temiz kapandı", False); p.kill()

def island():
    return u.FindWindowW("TunekAda", None)

def is_open(y=200):
    return u.WindowFromPoint(W.POINT(mid, y)) == island()

def post(msg, wp=0, lp=0, wait=0.05):
    u.PostMessageW(W.HWND(island()), msg, wp, lp); time.sleep(wait)

def write(text, wait=0.05):
    """Harfleri yalnızca adaya yollar; kullanıcının penceresine yazılmaz."""
    raw = text.encode("utf-16-le")
    for i in range(0, len(raw), 2): post(0x102, raw[i] | raw[i + 1] << 8, 0, 0.01)
    time.sleep(wait)

def press(vk, wait=0.15):
    post(0x100, vk, 0, wait)

def chord(*keys):
    """Gerçek tuşlar: genel kısayolu denemek için."""
    for x in keys: u.keybd_event(x, 0, 0, 0)
    for x in reversed(keys): u.keybd_event(x, 0, 2, 0)
    time.sleep(0.4)

class Clipboard:
    """Panoyu denemeden önce saklar, sonra geri koyar."""
    def __init__(self):
        for f in (u.GetClipboardData, k.GlobalLock, k.GlobalAlloc): f.restype = C.c_void_p
        k.GlobalLock.argtypes = k.GlobalUnlock.argtypes = k.GlobalSize.argtypes = [C.c_void_p]
        k.GlobalSize.restype = C.c_size_t; k.GlobalAlloc.argtypes = [W.UINT, C.c_size_t]
        u.SetClipboardData.argtypes = [W.UINT, C.c_void_p]
        self.old = {f: b for f in (13, 8, 15) if (b := self.get(f))}
    def open(self):
        for _ in range(40):
            if u.OpenClipboard(None): return True
            time.sleep(0.02)
        return False
    def get(self, f=13):
        if not self.open(): return None
        try:
            h = u.GetClipboardData(f) if u.IsClipboardFormatAvailable(f) else None
            if not h: return None
            b = C.string_at(k.GlobalLock(h), k.GlobalSize(h)); k.GlobalUnlock(h); return b
        finally: u.CloseClipboard()
    def text(self):
        return (self.get() or b"").decode("utf-16-le", "replace").split("\0")[0]
    def put(self, parts, wait=0.4):
        assert self.open(); u.EmptyClipboard()
        for f, b in parts.items():
            h = k.GlobalAlloc(2, len(b)); C.memmove(k.GlobalLock(h), b, len(b)); k.GlobalUnlock(h); u.SetClipboardData(f, h)
        u.CloseClipboard(); time.sleep(wait)
    def say(self, s): self.put({13: (s + "\0").encode("utf-16-le")})
    def restore(self): self.put(self.old)

def ignore_held():
    """Başlarken zaten basılı olan tuşlar (klavyenin üstünde duran bir şey)
    denemeyi bozmasın: yalnızca ada öndeyken yutulur."""
    held = {v for v in range(8, 255) if u.GetAsyncKeyState(v) & 0x8000}
    if not held: return
    print("    basılı tuşlar yok sayılıyor:", [hex(v) for v in held])
    proc = C.WINFUNCTYPE(C.c_ssize_t, C.c_int, W.WPARAM, W.LPARAM)
    u.CallNextHookEx.argtypes = [W.HHOOK, C.c_int, W.WPARAM, W.LPARAM]; u.CallNextHookEx.restype = C.c_ssize_t
    u.SetWindowsHookExW.argtypes = [C.c_int, proc, W.HINSTANCE, W.DWORD]
    k.GetModuleHandleW.restype = W.HMODULE; u.GetForegroundWindow.restype = W.HWND
    def hook(n, wp, lp):
        if n >= 0 and C.cast(lp, C.POINTER(W.DWORD))[0] in held and u.GetForegroundWindow() == island(): return 1
        return u.CallNextHookEx(None, n, wp, lp)
    ignore_held.keep = proc(hook)
    def loop():
        u.SetWindowsHookExW(13, ignore_held.keep, k.GetModuleHandleW(None), 0); m = W.MSG()
        while u.GetMessageW(C.byref(m), None, 0, 0) > 0: pass
    threading.Thread(target=loop, daemon=True).start()
