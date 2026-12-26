"""Çalışan adayı gerçek masaüstünde dener: ekran görüntüsü, tıklama geçirgenliği,
tam ekran ve bellek. İmleci sonunda geri koyar. Sonuçlar .tmp içine yazılır."""
import tkinter as tk
from ortak import *

old = W.POINT(); u.GetCursorPos(C.byref(old))
u.SetCursorPos(mid, 700)
p, exe, conf = start('ekran = "ana"\n')
try:
    time.sleep(1.5)
    h = u.FindWindowW("TunekAda", None)
    mine = lambda x, y: u.WindowFromPoint(W.POINT(x, y)) == h
    check("pencere açıldı", bool(h) and p.poll() is None)
    shot("1-kapali"); report("kapalı", p)
    check("hap tıklanabilir", mine(mid, 2))
    check("hapın yanı alttaki pencereye geçer", not mine(mid + 150, 10) and not mine(mid, 60))
    put(mid + 1, 2, 1.1, nudge=True); shot("3-acik"); report("açık", p)
    check("üzerine gelince açıldı", mine(mid, 200))
    check("açıkken yanı geçirgen", not mine(mid + 335, 100) and not mine(mid, 280))
    put(mid, 700, 1.2)
    check("imleç gidince kapandı", not mine(mid, 200)); shot("4-kapandi")

    t = tk.Tk(); t.overrideredirect(True); t.configure(bg="#204060"); t.attributes("-topmost", True)
    t.geometry(f"{SW}x{u.GetSystemMetrics(1)}+0+0"); t.update()
    # Tk'nin kenarlıksız penceresi araç penceresidir; gerçek program gibi göster.
    top = u.GetAncestor(W.HWND(t.winfo_id()), 2)
    u.ShowWindow(W.HWND(top), 0); u.SetWindowLongW(W.HWND(top), -20, 0x40000)
    u.ShowWindow(W.HWND(top), 5); u.SetForegroundWindow(W.HWND(top))
    end = time.time() + 1
    while time.time() < end: t.update(); time.sleep(0.02)
    check("tam ekranda gizlendi", not u.IsWindowVisible(W.HWND(h)))
    t.destroy(); time.sleep(2)
    check("tam ekrandan sonra döndü", bool(u.IsWindowVisible(W.HWND(h))))

    def click(w, x, y):
        u.PostMessageW(W.HWND(w), 0x202, 0, y << 16 | x); time.sleep(0.35)
    subprocess.run([exe]); time.sleep(0.6)
    s = u.FindWindowW("TunekAyarlar", None)
    check("ikinci açılış ayarları getirdi", bool(s))
    click(s, 517, 180); click(s, 428, 69)
    text = conf.read_text(encoding="utf8")
    check("renk ve tema dosyaya yazıldı", 'renk = "mor"' in text and 'tema = "acik"' in text)
    r = W.RECT(); u.GetWindowRect(W.HWND(s), C.byref(r))
    ImageGrab.grab((r.left, r.top, r.right, r.bottom)).save(out / "5-ayarlar.png")
    report("ayarlar açık", p)
    conf.write_text(text.replace('"mor"', '"yesil"').replace('"uzerine"', '"tikla"'), encoding="utf8"); time.sleep(0.5)
    put(mid + 1, 2, 0.8, nudge=True)
    check("elle yazılan 'tıklayınca' hemen uygulandı", not mine(mid, 200))
    click(h, int(350), 2); time.sleep(0.5); shot("6-yesil-acik")
    check("tıklayınca açıldı", mine(mid, 200))
    put(mid, 900, 1)
    u.PostMessageW(W.HWND(s), 0x100, 0x1B, 0); time.sleep(0.5)
    check("Esc ayarları kapattı", not u.FindWindowW("TunekAyarlar", None))
    if u.GetSystemMetrics(80) > 1:
        conf.write_text(conf.read_text(encoding="utf8").replace('"ana"', '"fare"'), encoding="utf8"); time.sleep(0.4)
        vx = u.GetSystemMetrics(76); put(vx + 40 if vx < 0 else SW + 40, 500, 1)
        u.GetWindowRect(W.HWND(h), C.byref(r)); c = (r.left + r.right) // 2
        check("farenin ekranına geçti", c < 0 or c > SW)
        put(mid, 700, 1)
        u.GetWindowRect(W.HWND(h), C.byref(r)); check("ana ekrana döndü", (r.left + r.right) // 2 == mid)
    time.sleep(8)  # önbellekler kapanıştan 10 sn sonra bırakılır

    for mode in ("fare", "ana"):
        conf.write_text(conf.read_text(encoding="utf8").replace('"fare"', f'"{mode}"'), encoding="utf8"); time.sleep(1)
        a, moved, at, last = usage(p)[2], 0, W.POINT(), None
        for _ in range(150):
            time.sleep(0.1); u.GetCursorPos(C.byref(at)); now = (at.x, at.y, u.GetForegroundWindow())
            moved += now != last; last = now
        ms = usage(p)[2] - a
        print(f"İŞLEMCİ boşta, ekran={mode}: 15 saniyede {ms:.0f} ms (bu arada {moved - 1} kullanıcı hareketi)")
        check(f"boşta işlemci düşük ({mode})", ms < (20 if mode == "ana" and moved < 5 else 60))
    report("kapandıktan sonra", p)
    check("özel bellek 40 MB altında", usage(p)[1] < 40)
finally:
    u.SetCursorPos(old.x, old.y)
    stop(p)
sys.exit(bool(bad))
