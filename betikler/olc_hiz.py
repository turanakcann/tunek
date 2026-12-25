"""Hız ölçümü (yaklaşık 35 sn): dock aramasının açılması, fareyle gezmenin ve boşta durmanın işlemci bedeli."""
from ortak import *
SH = u.GetSystemMetrics(1)
def win(c): return u.FindWindowW(c, None)
def rect(h): r = W.RECT(); u.GetWindowRect(W.HWND(h), C.byref(r)); return r
def tap(): u.keybd_event(0x5B, 0, 1, 0); u.keybd_event(0x5B, 0, 3, 0)
def threads(pid): return subprocess.run(["powershell", "-NoProfile", "-c", f"(Get-Process -Id {pid}).Threads.Count"], capture_output=True, text=True).stdout.strip()
old = W.POINT(); u.GetCursorPos(C.byref(old)); u.SetCursorPos(mid, 400)
t0 = time.time(); p, exe, conf = start('ekran = "ana"\ndock = true\ndock_gizlenir = false\n')
try:
    while not (win("TunekDock") and u.IsWindowVisible(W.HWND(win("TunekDock")))): time.sleep(0.005)
    print(f"AÇILIŞ {1000 * (time.time() - t0):.0f} ms"); time.sleep(3); report("dock", p); print("iş parçacığı", threads(p.pid))
    times = []; c0 = usage(p)[2]
    for i in range(6):
        t = time.time(); tap()
        while not win("TunekArama"): time.sleep(0.002)
        r = rect(win("TunekArama")); box = (r.left + 50, r.top + 18, r.left + 200, r.top + 42)
        # İlk satırın yazısı parlak piksel verir.
        while time.time() - t < 3 and sum(v > 200 for v in ImageGrab.grab(box).convert("L").get_flattened_data()) < 40: pass
        times.append(1000 * (time.time() - t)); time.sleep(0.7); tap(); time.sleep(0.5)
    print("ARAMA LİSTESİ ms", [round(x) for x in times], f"işlemci/açılış {(usage(p)[2] - c0) / 6:.0f} ms"); report("aramadan sonra", p)
    d = rect(win("TunekDock")); c0 = usage(p)[2]; t = time.time(); n = 0
    while time.time() - t < 5: u.SetCursorPos(d.left + 10 + n * 7 % (d.right - d.left - 20), d.top + 20); n += 1; time.sleep(0.015)
    print(f"GEZİNME 5 sn: {usage(p)[2] - c0:.0f} ms işlemci"); u.SetCursorPos(mid, 400); time.sleep(1.5)
    c0 = usage(p)[2]; time.sleep(8); print(f"BOŞTA 8 sn: {usage(p)[2] - c0:.0f} ms"); report("sonunda", p)
finally:
    u.SetCursorPos(old.x, old.y); stop(p)
