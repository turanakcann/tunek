"""Müzik, ses, bildirim ve ayar çubuğunu gerçek masaüstünde dener (~35 sn).
Sessiz bir parça çalar; ses düzeyini ve Caps Lock'u eski haline döndürür.
Wi-Fi, Bluetooth ve parlaklığı değiştirmez, yalnızca okunduğunu gösterir."""
import threading, wave
from ortak import *
from PIL import Image

# --- Windows ses düzeyi (IAudioEndpointVolume), Tünek'ten bağımsız ---
o = C.windll.ole32; o.CoInitializeEx(None, 0)
def guid(s): g = (C.c_byte * 16)(); o.CLSIDFromString(C.c_wchar_p(s), g); return g
def com(obj, i, *a):
    t = C.cast(obj, C.POINTER(C.POINTER(C.c_void_p)))[0][i]
    return C.WINFUNCTYPE(C.c_long, C.c_void_p, *[type(x) if isinstance(x, C._SimpleCData) else C.c_void_p for x in a])(t)(obj, *a)
def get(obj, i, *a): r = C.c_void_p(); assert com(obj, i, *a, C.byref(r)) == 0; return r
en = C.c_void_p()
o.CoCreateInstance(guid("{BCDE0395-E52F-467C-8E3D-C4579291692E}"), None, 1, guid("{A95664D2-9614-4F35-A746-DE8DB63617E6}"), C.byref(en))
vol = get(get(en, 4, C.c_uint(0), C.c_uint(0)), 3, guid("{5CDF2C82-841E-4546-9722-0CF74078229A}"), C.c_uint(1), None)
def level(): f = C.c_float(); com(vol, 9, C.byref(f)); return f.value
def muted(): b = C.c_int(); com(vol, 15, C.byref(b)); return b.value
def set_level(v): com(vol, 7, C.c_float(v), None)

def send(w, msg, x, y, wait=0.05): u.PostMessageW(W.HWND(w), msg, 0, y << 16 | x); time.sleep(wait)
def click(w, x, y): send(w, 0x201, x, y); send(w, 0x202, x, y, 0.35)
def drag(w, x0, x1, y):
    send(w, 0x201, x0, y)
    for i in range(1, 6): send(w, 0x200, x0 + (x1 - x0) * i // 5, y, 0.03)
    send(w, 0x202, x1, y, 0.3)
def caps(): u.keybd_event(0x14, 0x3A, 0, 0); u.keybd_event(0x14, 0x3A, 2, 0)
wide = lambda: mine(mid + 120, 10)

wav, cover = out / "sessiz.wav", out / "kapak.png"
with wave.open(str(wav), "wb") as f: f.setparams((1, 2, 8000, 0, "NONE", "")); f.writeframes(bytes(16000 * 120))
Image.linear_gradient("L").resize((300, 300)).convert("RGB").save(cover)
old = W.POINT(); u.GetCursorPos(C.byref(old)); v0, m0 = level(), muted()
# Büyütülmüş pencerenin üstünde ada ince kalır; öne küçük bir pencere gelsin.
front = subprocess.Popen([sys.executable, "-c", "import tkinter as t; w=t.Tk(); w.title('Deneme'); w.geometry('300x80+40+600'); w.after(300, w.focus_force); w.after(100000, w.destroy); w.mainloop()"])
time.sleep(1)
u.SetCursorPos(mid, 700)
p, exe, conf = start('cam = "duz"\nsekmeler = ["muzik", "kontroller"]\n'); players = []
try:
    time.sleep(1.5); h = u.FindWindowW("TunekAda", None)
    mine = lambda x, y: u.WindowFromPoint(W.POINT(x, y)) == h
    def play(title):
        q = subprocess.Popen(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(root / "betikler/calar.ps1"),
            str(wav), str(cover), "60", title], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
        players.append(q); said = []
        threading.Thread(target=lambda: [said.append(l.strip()) for l in q.stdout], daemon=True).start()
        return said
    lines = play("Sessiz deneme")
    def until(ok, sec):
        end = time.time() + sec
        while time.time() < end:
            if ok(): return True
            time.sleep(0.05)
        return False
    state = lambda l=lines: (l[-1].split() + [""])[:2] if l else ["", ""]
    alone = until(lambda: bool(lines), 15) and lines[0] == "baska 0"
    was = wide()
    playing = until(lambda: state()[0] == "Playing", 10); check("deneme parçası çalıyor", playing)
    if not playing: print(lines[:12])
    if alone:
        check("çalan parça kapalı adayı genişletti", not was and until(wide, 3)); time.sleep(0.5); shot("7-kapali-muzik")
        a = usage(p)[2]; time.sleep(6); print(f"İŞLEMCİ parça çalarken kapalı: 6 saniyede {usage(p)[2] - a:.0f} ms")
    put(mid + 1, 2, 1.0, nudge=True); check("ada açıldı", mine(mid, 200))
    time.sleep(0.3); shot("8-muzik"); report("müzik sekmesi", p)
    if alone:
        click(h, 30 + 393, 56 + 103); check("duraklattı", until(lambda: state()[0] == "Paused", 2))
        click(h, 30 + 393, 56 + 103); check("sürdürdü", until(lambda: state()[0] == "Playing", 2))
        x = 30 + 78 + 242; drag(h, 30 + 90, x, 56 + 167)
        check("zaman çubuğu ortaya götürdü", until(lambda: state()[1].isdigit() and 58 <= int(state()[1]) <= 64, 3))
        shot("9-muzik-orta")
        second = play("İkinci parça"); until(lambda: state(second)[0] == "Playing", 10); time.sleep(1)
        paused = lambda: [state(l)[0] == "Paused" for l in (lines, second)]
        toggle = lambda: (click(h, 30 + 393, 56 + 103), time.sleep(0.4))
        toggle(); one = paused(); toggle(); click(h, 30 + 553, 56 + 25); time.sleep(0.6); toggle(); two = paused(); shot("9b-ikinci"); toggle()
        check(f"oynatıcılar arasında geçti {one} {two}", sorted([one, two]) == [[False, True], [True, False]])
    else: print("ATLANDI: başka bir oynatıcı açık, düğmelere basılmadı:", lines[:1])

    click(h, 30 + 397, 28); time.sleep(1.5); shot("10-kontroller"); report("kontroller", p)
    goal = min(v0, 0.3) / 2; at = 30 + 82 + round(274 * goal)
    drag(h, at + 20, at, 107); got = level()  # tek ekran satırı
    if got == v0: drag(h, at + 20, at, 84); got = level()  # iki ekran satırı
    check(f"ses çubuğu Windows sesini değiştirdi ({got:.2f}, istenen {goal:.2f})", abs(got - goal) < 0.02)
    com(vol, 14, C.c_int(m0), None); set_level(v0)
    put(mid, 700, 1.0); [(q.kill(), q.wait()) for q in players]
    check("parça bitince ada daraldı", until(lambda: not wide(), 4))

    set_level(max(v0 - 0.04, 0)); check("ses bildirimi göründü", until(wide, 1)); time.sleep(0.3); shot("11-ses")
    check("ses bildirimi kapandı", until(lambda: not wide(), 3)); set_level(v0); until(lambda: False, 2)
    on = u.GetKeyState(0x14) & 1
    caps(); check("Caps Lock bildirimi göründü", until(wide, 1)); time.sleep(0.3); shot("12-caps")
    caps(); time.sleep(0.3); shot("13-caps-geri"); time.sleep(2)

    subprocess.run([exe]); time.sleep(0.6); s = u.FindWindowW("TunekAyarlar", None)
    key = lambda k, m=0x100: (u.PostMessageW(W.HWND(s), m, k, 0), time.sleep(0.05))
    has = lambda n: f"opaklik = {n}" in conf.read_text(encoding="utf8")
    drag(s, 240, 208 + 175, 379); check("saydamlık çubuğu ortada %35", until(lambda: has(65), 1))
    click(s, 615, 379); [key(ord(c), 0x102) for c in "4x2"]
    r = W.RECT(); u.GetWindowRect(W.HWND(s), C.byref(r)); ImageGrab.grab((r.left, r.top, r.right, r.bottom)).save(out / "14-yazma.png")
    key(0x0D); check("kutuya yazılan 42 uygulandı", until(lambda: has(58), 1))
    click(s, 615, 379); key(ord("9"), 0x102); key(0x1B); check("Esc yazmayı geri aldı", has(58) and bool(u.FindWindowW("TunekAyarlar", None)))
    click(s, 615, 379); [key(ord(c), 0x102) for c in "250"]; key(0x0D); check("sınır dışı değer 70'te durdu", until(lambda: has(30), 1))
    put(mid + 1, 2, 1.0, nudge=True); shot("15-saydam"); put(mid, 700, 0.5)
    key(0x1B); time.sleep(12)
    a = usage(p)[2]; time.sleep(8); check(f"boşta işlemci düşük ({usage(p)[2] - a:.0f} ms / 8 sn)", usage(p)[2] - a < 30)
    report("sonunda", p); check("özel bellek 40 MB altında", usage(p)[1] < 40)
finally:
    set_level(v0); com(vol, 14, C.c_int(m0), None)
    front.kill()
    [q.kill() for q in players if q.poll() is None]
    u.SetCursorPos(old.x, old.y); stop(p)
sys.exit(bool(bad))
