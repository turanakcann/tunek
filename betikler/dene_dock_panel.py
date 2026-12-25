"""Dock'un ses, takvim, güç panellerini ve sağ tık menüsünü dener (~60 sn).
Sessiz bir parça çalar. Ana sesi, o parçanın sesini ve güç kipini kısaca
değiştirip geri koyar; başka uygulamaların sesine ve ses aygıtına dokunmaz.
Güç sayfasında hiçbir satırı seçmez."""
from ortak import *
import json, wave
o = C.windll.ole32; o.CoInitializeEx(None, 0)
def guid(s): g = (C.c_byte * 16)(); o.CLSIDFromString(C.c_wchar_p(s), g); return g
def com(obj, i, *a):
    f = C.cast(obj, C.POINTER(C.POINTER(C.c_void_p)))[0][i]
    return C.WINFUNCTYPE(C.c_long, C.c_void_p, *[type(x) if isinstance(x, C._SimpleCData) else C.c_void_p for x in a])(f)(obj, *a)
def get(obj, i, *a): r = C.c_void_p(); assert com(obj, i, *a, C.byref(r)) == 0; return r
en = C.c_void_p(); o.CoCreateInstance(guid("{BCDE0395-E52F-467C-8E3D-C4579291692E}"), None, 1, guid("{A95664D2-9614-4F35-A746-DE8DB63617E6}"), C.byref(en))
dev = get(en, 4, C.c_uint(0), C.c_uint(0))
vol = get(dev, 3, guid("{5CDF2C82-841E-4546-9722-0CF74078229A}"), C.c_uint(1), None)
def level(): f = C.c_float(); com(vol, 9, C.byref(f)); return f.value
def session(pid):
    """Yalnızca kendi başlattığımız sürecin oturumu."""
    e = get(get(dev, 3, guid("{77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F}"), C.c_uint(1), None), 5); n = C.c_int(); com(e, 3, C.byref(n)); others = []; mine = None
    for i in range(n.value):
        c = get(get(e, 4, C.c_int(i)), 0, guid("{bfb7ff88-7239-4fc9-8fa2-07c950be9c6d}")); q = W.DWORD(); com(c, 14, C.byref(q)); st = C.c_int(); com(c, 3, C.byref(st))
        if q.value == pid: mine = get(c, 0, guid("{87CE5498-68D6-44E5-9215-6DA47EF883D8}"))
        elif st.value != 2 and com(c, 15) != 0: others.append(q.value)
    return mine, others
def title_of(pid):
    r = subprocess.run(["powershell", "-NoProfile", "-Command", f"(Get-Process -Id {pid}).MainModule.FileVersionInfo.FileDescription"], capture_output=True, text=True).stdout.strip(); return r.lower()
def sval(s): f = C.c_float(); com(s, 4, C.byref(f)); return f.value
def smute(s): b = C.c_int(); com(s, 6, C.byref(b)); return b.value
def mode(): g = (C.c_byte * 16)(); C.windll.powrprof.PowerGetActualOverlayScheme(g); return bytes(g)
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
def send(h, m, x, y): u.PostMessageW(W.HWND(h), m, 1, int(y) << 16 | int(x))
def tap(h, x, y, m=(0x201, 0x202)): [send(h, k, x, y) for k in m]; time.sleep(0.3)
def drag(h, a, b, y): send(h, 0x201, a, y); [(send(h, 0x200, a + (b - a) * i / 5, y), time.sleep(0.03)) for i in range(1, 6)]; send(h, 0x202, b, y); time.sleep(0.4)
def key(*v): [(u.PostMessageW(W.HWND(win("TunekArama")), 0x100, k, 0), time.sleep(0.12)) for k in v]
def pic(n): r = rect(win("TunekArama")); time.sleep(0.3); ImageGrab.grab((r.left, r.top, r.right, r.bottom)).save(out / n)

old = W.POINT(); u.GetCursorPos(C.byref(old)); v0, m0 = level(), mode()
wav = out / "sessiz.wav"
with wave.open(str(wav), "wb") as f: f.setparams((1, 2, 8000, 0, "NONE", "")); f.writeframes(bytes(16000 * 120))
player = subprocess.Popen([sys.executable, "-c", f"import winsound; winsound.PlaySound(r'{wav}', winsound.SND_FILENAME)"])
time.sleep(1.5); mine, others = session(player.pid); s0 = (sval(mine), smute(mine)) if mine else None
row = sum(title_of(q) < title_of(player.pid) for q in set(others)) if mine else 0
p, exe, conf = start('ekran = "ana"\ndock = true\ndock_gizlenir = false\n')
try:
    check("dock açıldı", until(lambda: win("TunekDock"))); time.sleep(1.5); report("dock", p)
    d = win("TunekDock"); r = rect(d); w, y = r.right - r.left, (r.bottom - r.top) // 2
    clock, sound = w - 6 - 14 - 28 - 32, w - 6 - 14 - 28 - 64 - 14
    tap(d, sound, y); check("ses paneli açıldı", until(lambda: "Ses" in title())); time.sleep(1); h = win("TunekArama"); report("ses", p)
    goal = min(v0, 0.3) / 2; drag(h, 68 + 222 * goal + 20, 68 + 222 * goal, 71); got = level(); com(vol, 7, C.c_float(v0), None)
    check(f"ana ses çubuğu ({got:.2f}, istenen {goal:.2f})", abs(got - goal) < 0.02)
    check("deneme sesi bulundu", bool(mine)); pic("70-ses.png")
    if mine:
        at = 258 + 54 * row; drag(h, 60 + 206 * 0.6, 60 + 206 * 0.4, at); time.sleep(0.3); print("   satır", row, "ses", round(sval(mine), 2)); check("uygulamanın sesi değişti", abs(sval(mine) - 0.4) < 0.03)
        tap(h, 328, at); time.sleep(0.4); check("uygulama susturuldu", smute(mine) == 1); pic("71-ses.png"); tap(h, 328, at); time.sleep(0.4); check("sesi açıldı", smute(mine) == 0)
    tap(h, 180, 166); time.sleep(0.4); pic("72-aygit.png"); key(0x1B); check("Esc önce aygıt listesini kapattı", "Ses" in title())
    a = usage(p)[2]; time.sleep(5); print(f"   ses paneli açıkken 5 sn işlemci: {usage(p)[2] - a:.0f} ms")

    tap(d, clock, y); check("saat takvime geçti", until(lambda: "Takvim" in title())); time.sleep(0.4)
    for c in "yarın 9:30 deneme": u.PostMessageW(W.HWND(win("TunekArama")), 0x102, ord(c), 0)
    time.sleep(0.4); pic("73-takvim.png"); key(0x0D); time.sleep(0.4)
    check("hatırlatıcı eklendi", any("deneme" in f.read_text(encoding="utf8", errors="ignore") for f in conf.parent.glob("*.json"))); report("takvim", p)
    tap(d, clock, y); check("aynı düğme kapattı", until(lambda: not title()))

    RIGHT = (0x204, 0x205)
    tap(d, 110, y, RIGHT); check("uygulama menüsü açıldı", until(lambda: "Menü" in title())); h0 = rect(win("TunekArama")); time.sleep(1); h1 = rect(win("TunekArama")); pic("74-menu.png")
    print("   menü boyu", h0.bottom - h0.top, "->", h1.bottom - h1.top); check("programın görevleri menüde", h1.bottom - h1.top > 260); check("menü dock'un üstünde, altı sabit", h0.bottom == h1.bottom <= rect(d).top + 4)
    tap(d, 110, y, RIGHT); check("yeniden sağ tık kapattı", until(lambda: not title()))
    tap(d, 20, y, RIGHT); until(lambda: "Menü" in title()); a = rect(win("TunekArama")); key(*[0x28] * 8); pic("75-baslat.png"); key(0x0D); time.sleep(0.3); b = rect(win("TunekArama")); pic("76-guc.png")
    check("Güç ayrı sayfada açıldı", b.bottom == a.bottom and b.bottom - b.top < a.bottom - a.top); key(0x1B); time.sleep(0.2); check("Esc menüye döndü", rect(win("TunekArama")).top == a.top)
    key(0x1B); check("Esc menüyü kapattı", until(lambda: not title()))
    tap(d, 20, y, RIGHT); until(lambda: "Menü" in title()); key(*[0x28] * 7, 0x0D); check("güç paneli açıldı", until(lambda: "Güç" in title())); time.sleep(1.5); g = win("TunekArama"); pic("77-guc-panel.png"); report("güç", p)
    q = rect(g); high = q.bottom - q.top > 340  # pil varsa kip aşağıdadır
    tap(g, 12 + 53, 92 + (96 if high else 0)); now = mode(); C.windll.powrprof.PowerSetActiveOverlayScheme((C.c_byte * 16).from_buffer_copy(m0))
    check("güç kipi değişti", now != m0 or m0[:2] == bytes.fromhex("77c7")); check("güç kipi geri kondu", mode() == m0)
    key(0x1B); until(lambda: not title())
    sizes = []
    for i in range(8):
        for x in (sound, clock): tap(d, x, y)
        tap(d, 110, y, RIGHT); key(0x1B); time.sleep(0.15)
        if i in (2, 7): sizes.append(usage(p)[1])
    print("   3. ve 8. turda özel MB:", [round(s, 1) for s in sizes]); check("aç kapa bellek biriktirmiyor", sizes[1] - sizes[0] < 2.5)
    time.sleep(12); report("hepsi kapandıktan sonra", p); a = usage(p)[2]; time.sleep(5); print(f"   boşta 5 sn işlemci: {usage(p)[2] - a:.0f} ms"); check("boşta sakin", usage(p)[2] - a < 80)
finally:
    com(vol, 7, C.c_float(v0), None)
    if mode() != m0: C.windll.powrprof.PowerSetActiveOverlayScheme((C.c_byte * 16).from_buffer_copy(m0))
    if mine: com(mine, 3, C.c_float(s0[0]), None); com(mine, 5, C.c_int(s0[1]), None)
    player.kill(); stop(p); u.SetCursorPos(old.x, old.y)
sys.exit(bool(bad))
