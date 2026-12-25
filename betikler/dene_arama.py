"""Arama, pano ve dosya rafını gerçek masaüstünde dener (yaklaşık 40 sn).
Panoyu, imleci ve açtığı pencereleri eski haline koyar."""
from ortak import *

KEYS = 'arama_kisayolu = "Ctrl+Alt+Shift+F9"\npano_kisayolu = "Ctrl+Alt+Shift+F10"\nekran = "ana"\n'
CAS, F9, F10 = (0x11, 0x12, 0x10), 0x78, 0x79
AW = u.GetForegroundWindow
AW.restype = W.HWND

old = W.POINT(); u.GetCursorPos(C.byref(old)); board = Clipboard()
u.SetCursorPos(mid, 700); ignore_held()
p, exe, conf = start(KEYS)
data = conf.parent; helper = None
def pids(name):
    s = subprocess.run(["tasklist", "/fo", "csv", "/nh", "/fi", f"imagename eq {name}"], capture_output=True, text=True, errors="replace").stdout
    return {l.split('","')[1] for l in s.splitlines() if l.count('","') > 2}
try:
    time.sleep(1.5); before = AW(); report("kapalı", p)
    chord(*CAS, F9)
    check("kısayol aramayı açtı", is_open(380)); check("klavye adada", AW() == island())
    time.sleep(1.2); shot("20-arama-bos", 460)
    write("not", 1.0); shot("21-arama", 460); report("arama", p)
    check("imleç uzaktayken açık kaldı", is_open(380))
    for _ in range(3): press(0x08)
    write("tunek", 2.0); shot("22-dosya", 460)
    chord(*CAS, F9); time.sleep(0.4)
    check("kısayol yeniden kapattı", not is_open()); check("önceki pencere öne döndü", AW() == before)
    chord(*CAS, F9); time.sleep(1); press(0x1B, 0.6); check("Esc kapattı", not is_open())
    had = pids("notepad.exe"); chord(*CAS, F9); time.sleep(1); write("notepad", 0.6); shot("23-notepad", 460); press(0x0D, 2.0)
    new = pids("notepad.exe") - had
    check("Enter uygulamayı açtı", len(new) == 1); check("açınca ada kapandı", not is_open())
    for n in new: subprocess.run(["taskkill", "/f", "/pid", n], capture_output=True)

    for s in ("birinci kopya", "ikinci şöyle 🙂", "üçüncü"): board.say(s)
    secret = u.RegisterClipboardFormatW("ExcludeClipboardContentFromMonitorProcessing")
    board.put({13: "gizli-parola\0".encode("utf-16-le"), secret: b"\1"})
    w, h = 40, 30
    head = (40).to_bytes(4, "little") + w.to_bytes(4, "little") + h.to_bytes(4, "little") + (1).to_bytes(2, "little") + (24).to_bytes(2, "little") + bytes(24)
    board.put({8: head + bytes((30, 120, 240)) * (w * h)}, 0.8)
    chord(*CAS, F10); time.sleep(0.5); shot("24-pano", 460); report("pano", p)
    check("pano kısayolu açtı", is_open(380))
    check("geçmiş şifreli dosyada", (data / "pano.bin").exists() and "kopya".encode() not in (data / "pano.bin").read_bytes())
    check("resim ayrı dosyada", len(list((data / "pano").glob("*.bin"))) == 1)
    write("birinci", 0.3); shot("25-pano-ara", 460); press(0x0D, 0.7)
    check("Enter kaydı kopyaladı", board.text() == "birinci kopya"); check("kopyalayınca kapandı", not is_open())
    shot("26-kopyalandi")
    chord(*CAS, F10); time.sleep(0.3); write("gizli", 0.3); shot("27-gizli-yok", 460); press(0x0D, 0.4)
    check("parola işaretli kopya alınmadı", board.text() == "birinci kopya"); press(0x1B, 0.6)
    chord(*CAS, F10); time.sleep(0.3); press(0x28); press(0x0D, 0.7)
    check("resim panoya döndü", bool(board.get(8)))

    log = out / "surukle.txt"; log.unlink(missing_ok=True); gift = out / "raf denemesi.txt"; gift.write_text("deneme", encoding="utf8")
    helper = subprocess.Popen(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(Path(__file__).parent / "surukle.ps1"), str(gift), str(log)])
    for _ in range(80):
        if log.exists(): break
        time.sleep(0.1)
    time.sleep(0.8)
    def go(a, b, steps=25):
        for i in range(steps + 1): u.SetCursorPos(a[0] + (b[0] - a[0]) * i // steps, a[1] + (b[1] - a[1]) * i // steps); time.sleep(0.02)
    u.SetCursorPos(400, 760); time.sleep(0.2); u.mouse_event(2, 0, 0, 0, 0); time.sleep(0.2)
    go((400, 760), (mid, 4)); time.sleep(0.7); check("dosya sürüklenince raf açıldı", is_open()); shot("28-raf-birak")
    go((mid, 4), (mid, 150)); u.mouse_event(4, 0, 0, 0, 0); time.sleep(0.6); shot("29-raf")
    check("raf dosyayı tuttu", "raf denemesi" in (data / "raf.json").read_text(encoding="utf8") if (data / "raf.json").exists() else False)
    spot = (mid - 320 + 28 + 45, 95)
    u.SetCursorPos(*spot); time.sleep(0.2); u.mouse_event(2, 0, 0, 0, 0); time.sleep(0.2)
    go(spot, (400, 760)); time.sleep(0.3); u.mouse_event(4, 0, 0, 0, 0); time.sleep(0.8)
    text = log.read_text(encoding="utf8", errors="replace"); print("   ", text.replace("\n", " | "))
    check("raftan dışarı sürüklendi", "geldi" in text and "raf denemesi" in text.split("geldi")[-1])
    check("taşıma önerilmedi", "Move" not in text.split("izin=")[-1]); check("dosya yerinde", gift.exists())
    check("sürükleme sonrası kapandı", not is_open())
    time.sleep(11); a = usage(p)[2]; time.sleep(5); ms = usage(p)[2] - a
    report("kapandıktan sonra", p); print(f"İŞLEMCİ 5 saniyede {ms:.0f} ms"); check("özel bellek 40 MB altında", usage(p)[1] < 40)
finally:
    u.mouse_event(4, 0, 0, 0, 0)
    if helper: helper.kill()
    board.restore(); u.SetCursorPos(old.x, old.y); stop(p)
sys.exit(bool(bad))
