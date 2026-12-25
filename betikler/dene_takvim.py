"""Notlar, takvim ve hatırlatıcıyı dener (en çok 90 sn: bir hatırlatıcının
gerçekten çalmasını bekler). İmleci ve öndeki pencereyi geri koyar."""
import datetime as D, json
from ortak import *

old = W.POINT(); u.GetCursorPos(C.byref(old)); u.SetCursorPos(mid, 700); ignore_held()
p, exe, conf = start('ekran = "ana"\nacilma = "uzerine"\nsekmeler = ["bugun", "notlar", "takvim"]\n')
data = conf.parent
time.sleep(1); stop(p)
now = D.datetime.now(); past = now - D.timedelta(minutes=30)
(data / "hatirlatici.json").write_text(json.dumps([{"id": 1, "at": past.strftime("%Y-%m-%d %H:%M"), "text": "Kaçan çay"}]), encoding="utf8")
(data / "notlar").mkdir(exist_ok=True); (data / "notlar" / "eski.txt").write_text("Eski not\r\nikinci satır", encoding="utf8", newline="")
p = subprocess.Popen([exe])
items = lambda: json.loads((data / "hatirlatici.json").read_text(encoding="utf8"))
def tap(x, y, wait=0.35):
    """Pencere koordinatı: adanın sol üstü 30,0."""
    lp = y << 16 | (x + 30); post(0x201, 1, lp); post(0x202, 0, lp, wait)
try:
    time.sleep(1.5); shot("30-kacan")
    check("kaçan hatırlatıcı açılışta çaldı", items()[0]["rung"])
    put(mid + 1, 2, 1.1, nudge=True); shot("31-takvim", 460)
    check("çalınca takvim açıldı", is_open(380))
    tap(612 - 66, 158); check("ertelendi", not items()[0]["rung"])
    tap(450, 80); write("1 dk sonra fırını kapat", 0.3); shot("32-yaziyor", 460)
    put(mid, 700, 0.9); check("yazarken açık kaldı", is_open(380)); press(0x0D, 0.3)
    check("Enter ekledi", any(i["text"] == "fırını kapat" for i in items())); shot("33-eklendi", 460)
    due = next(i["at"] for i in items() if i["text"] == "fırını kapat")
    press(0x1B, 0.6); check("Esc kapattı", not is_open())

    # Notlar: 3 sekmede ortadaki, takvim seçiliyken.
    put(mid + 1, 2, 1.1, nudge=True); tap(266, 28, 0.6); shot("34-notlar", 460)
    tap(100, 80); tap(420, 200); write("Yeni ğüşiöç 🙂 not", 0.1); press(0x0D); write("ikinci satır", 1.8); shot("35-not", 460)
    files = [f for f in (data / "notlar").glob("*.txt") if f.name != "eski.txt"]
    check("not kendiliğinden kaydedildi", len(files) == 1 and files[0].read_text(encoding="utf8") == "Yeni ğüşiöç 🙂 not\nikinci satır")
    write("!", 0); press(0x1B, 0.6)
    check("kapanınca son harf de kaydedildi", files[0].read_text(encoding="utf8").endswith("satır!"))
    check("eski nota dokunulmadı", (data / "notlar" / "eski.txt").read_bytes() == "Eski not\r\nikinci satır".encode())
    put(mid, 700, 1.0); report("kapandıktan sonra", p)

    left = (D.datetime.strptime(due, "%Y-%m-%d %H:%M") - D.datetime.now()).total_seconds() + 1.5
    print(f"    {left:.0f} sn hatırlatıcı bekleniyor"); time.sleep(max(left, 0)); shot("36-caldi")
    check("vaktinde çaldı", any(i["text"] == "fırını kapat" and i["rung"] for i in items()))
    put(mid + 1, 2, 1.2, nudge=True); shot("37-calinca", 460)
finally:
    u.SetCursorPos(old.x, old.y); stop(p)
sys.exit(bool(bad))
