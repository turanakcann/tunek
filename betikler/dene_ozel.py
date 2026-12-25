"""Özel sekmeleri sahte bir yerel sunucuyla dener (yaklaşık 25 sn)."""
import http.server, json, threading
from ortak import *

seen = []
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        seen.append((time.time(), self.path))
        body = {"/api/health": {"status": "ok", "version": "0.9.1"}, "/api/stats": {"total": 42, "success_rate": 92.9,
            "recorded": {"minutes": 1830.5, "grams": 612.0}, "by_printer": [{"name": "Bambu Lab A1 mini"}], "cost": {"total": None}}}.get(self.path)
        self.send_response(200 if body else 404); self.end_headers()
        if body: self.wfile.write(json.dumps(body).encode())
    def log_message(self, *a): pass
server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), H); port = server.server_address[1]
threading.Thread(target=server.serve_forever, daemon=True).start()

old = W.POINT(); u.GetCursorPos(C.byref(old)); u.SetCursorPos(mid, 700); ignore_held()
p, exe, conf = start('ekran = "ana"\nsekmeler = ["bugun"]\n'); tabs = conf.parent / "sekmeler"
def settings(): return u.FindWindowW("TunekAyarlar", None)
def click(x, y, wait=0.4): u.PostMessageW(W.HWND(settings()), 0x202, 0, y << 16 | x); time.sleep(wait)
try:
    time.sleep(1.2)
    check("sekme klasörü hazır", tabs.is_dir())
    text = (root / "ornekler/yerel-sunucu.toml").read_text(encoding="utf8").replace(":8000", f":{port}").replace("yenile = 10", "yenile = 2")
    (tabs / "yerel-sunucu.toml").write_text(text, encoding="utf8"); time.sleep(0.6)
    subprocess.run([exe]); time.sleep(0.7); click(90, 128)
    ImageGrab.grab((r := W.RECT(), u.GetWindowRect(W.HWND(settings()), C.byref(r)), (r.left, r.top, r.right, r.bottom))[2]).save(out / "40-sekmeler.png")
    conf.write_text(conf.read_text(encoding="utf8").replace('["bugun"]', '["ozel:yerel-sunucu", "bugun"]'), encoding="utf8"); time.sleep(0.5)
    u.PostMessageW(W.HWND(settings()), 0x10, 0, 0); time.sleep(0.4)
    check("sekme kapalıyken istek yok", not seen)
    put(mid + 1, 2, 1.1, nudge=True)
    post(0x202, 0, 28 << 16 | (30 + 245), 1.2); shot("41-ozel", 460)
    check("açılınca okudu", {x for _, x in seen} == {"/api/health", "/api/stats"}); n = len(seen)
    time.sleep(3); check("yenilendi", len(seen) > n)
    (tabs / "yerel-sunucu.toml").write_text(text.replace("yenile = 2", "yenile = = 2"), encoding="utf8"); time.sleep(0.6); shot("42-bozuk", 460)
    (tabs / "yerel-sunucu.toml").write_text(text.replace('"Yerel sunucu"', '"Yeni ad"').replace('yol = "total"', 'yol = "yok"'), encoding="utf8"); time.sleep(1.2); shot("43-yeni", 460)
    report("özel sekme", p)
    put(mid, 700, 1.5); n = len(seen); time.sleep(3); check("kapanınca istek durdu", len(seen) == n)
    server.shutdown(); server.server_close(); put(mid + 1, 2, 1.1, nudge=True); time.sleep(3); shot("44-kapali", 460)
    (tabs / "yerel-sunucu.toml").unlink(); time.sleep(0.6); shot("45-silindi", 460); check("dosya silinince çalışıyor", p.poll() is None)
finally:
    u.SetCursorPos(old.x, old.y); stop(p)
sys.exit(bool(bad))
