"""Liquid Glass'ı ve renkleri gerçek ekranda dener (~60 sn).
Kendi açtığı beyaz, siyah ve renkli pencerenin üstünde, her tema ve renkte
ses panelindeki yazının, soluk yazının ve vurgunun kontrastını pikselden ölçer.
Hiçbir ses ayarına dokunmaz."""
from ortak import *
import re
from PIL import Image
win = lambda c: u.FindWindowW(c, None)
def rect(h): r = W.RECT(); u.GetWindowRect(W.HWND(h), C.byref(r)); return r
def until(f, s=4):
    end = time.time() + s
    while time.time() < end:
        if f(): return True
        time.sleep(0.05)
    return False
def tap(h, x, y): [u.PostMessageW(W.HWND(h), m, 1, int(y) << 16 | int(x)) for m in (0x201, 0x202)]; time.sleep(0.3)
def lum(c): return sum(w * (v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4) for w, v in zip((0.2126, 0.7152, 0.0722), [x / 255 for x in c]))
def ratio(a, b): a, b = lum(a), lum(b); return (max(a, b) + 0.05) / (min(a, b) + 0.05)
px = getattr(Image.Image, "get_flattened_data", Image.Image.getdata)
TONE = dict(koyu=(0xFFCA16, 0x70B8FF, 0x3DD68C, 0xD19DFF, 0xFFA057), acik=(0x874F00, 0x0A5DA6, 0x1A6946, 0x7941AA, 0x9F3D00))  # ui/theme.rs
def median(im): l = sorted(px(im), key=lum); return l[len(l) // 2]
def ink(im):
    """Yazının zemini ve ondan en uzak pikseli."""
    b = median(im); return ratio(max(px(im), key=lambda c: ratio(c, b)), b)

SH = u.GetSystemMetrics(1)
back = subprocess.Popen([sys.executable, "-c", f"""import tkinter as t, sys, threading
r=t.Tk();r.title('Tünek zemin');r.overrideredirect(1);r.geometry('1200x620+{mid - 600}+{SH - 620}');c=t.Canvas(r,width=1200,height=620,highlightthickness=0);c.pack()
def show(k):
    c.delete('all')
    if k=='renk':
        for i,x in enumerate('#ff2d55 #ffcc00 #34c759 #007aff #af52de #ff9500'.split()*4): c.create_rectangle(i*50,0,i*50+50,620,fill=x,width=0)
    else: c.create_rectangle(0,0,1200,620,fill=k,width=0)
    r.lift()
def read():
    for l in sys.stdin: r.after(0,show,l.strip())
threading.Thread(target=read,daemon=True).start();show('white');r.after(110000,r.destroy);r.mainloop()"""], stdin=subprocess.PIPE, text=True)
def ground(k): back.stdin.write(k + "\n"); back.stdin.flush(); time.sleep(0.35)

old = W.POINT(); u.GetCursorPos(C.byref(old))
p, exe, conf = start('ekran = "ana"\ndock = true\ndock_gizlenir = false\n')
try:
    check("dock açıldı", until(lambda: win("TunekDock"))); time.sleep(1.5); report("dock, cam açık", p)
    d = win("TunekDock"); r = rect(d); tap(d, (r.right - r.left) - 6 - 14 - 28 - 64 - 14, (r.bottom - r.top) // 2)
    check("ses paneli açıldı", until(lambda: win("TunekArama"))); time.sleep(1.2); report("ses paneli, cam açık", p)
    h = win("TunekArama"); q = rect(h); board = []; worst = {}
    for theme in ("koyu", "acik"):
        for want, color in zip(TONE[theme], ("kehribar", "mavi", "yesil", "mor", "turuncu")):
            want = tuple(want >> s & 255 for s in (16, 8, 0))
            conf.write_text(f'ekran = "ana"\ndock = true\ndock_gizlenir = false\ntema = "{theme}"\nrenk = "{color}"\n', encoding="utf8"); time.sleep(1.5)
            for g in ("white", "black", "renk"):
                ground(g); im = ImageGrab.grab((q.left, q.top, q.right, q.bottom)).convert("RGB")
                got = (ink(im.crop((14, 14, 60, 38))), ink(im.crop((14, 200, 110, 218))), ink(im.crop((69, 62, 86, 80))))
                worst[theme, color] = tuple(map(min, zip(got, worst.get((theme, color), (99,) * 3))))
                if g == "renk": board.append(ImageGrab.grab((q.left - 40, q.top - 10, q.right + 40, SH)).convert("RGB"))
            seen = im.getpixel((75, 71)); check(f"{color} ekranda {seen}", max(abs(a - b) for a, b in zip(seen, want)) < 6)
            a = worst[theme, color]; check(f"{theme:5}{color:9} yazı {a[0]:.1f}  soluk {a[1]:.1f}  vurgu {a[2]:.1f}", a[0] >= 4.5 and a[1] >= 4.4 and a[2] >= 2.95)
    W_, H_ = board[0].size; m = Image.new("RGB", (5 * (W_ + 8), 2 * (H_ + 8)))
    for i, b in enumerate(board): m.paste(b, (i % 5 * (W_ + 8), i // 5 * (H_ + 8)))
    m.save(out / "cam-canli.png")
    a = usage(p)[2]; tap(d, (r.right - r.left) - 6 - 14 - 28 - 64 - 14, (r.bottom - r.top) // 2); time.sleep(3)
    a = usage(p)[2]; time.sleep(5); b = usage(p)[2]; print(f"   boşta 5 sn işlemci: {b - a:.0f} ms"); check("boşta sakin", b - a < 60)
    s0 = usage(p)[1]; conf.write_text(conf.read_text(encoding="utf8") + 'cam = "duz"\n', encoding="utf8"); time.sleep(2); print(f"   özel bellek: cam {s0:.1f} MB, düz {usage(p)[1]:.1f} MB")
    ground("white"); f = lambda: median(ImageGrab.grab((r.left + 60, r.top + 4, r.right - 60, r.top + 9)).convert("RGB")); w1 = f(); ground("black"); print("   düz zemin beyaz/siyah üstünde", w1, f())
finally:
    back.kill(); stop(p); u.SetCursorPos(old.x, old.y)
sys.exit(bool(bad))
