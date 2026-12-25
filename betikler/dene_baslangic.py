"""İlk açılış tanıtımı ve "Windows açılınca başlat" anahtarı (yaklaşık 8 sn)."""
import winreg
from ortak import *
RUN = r"Software\Microsoft\Windows\CurrentVersion\Run"
def run():
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, RUN) as h: return winreg.QueryValueEx(h, "Tunek")[0]
    except FileNotFoundError: return None
before = run(); p, exe, conf = start()
try:
    time.sleep(1.5); check("ilk açılış ayar dosyasını yazdı", conf.exists())
    subprocess.run([exe]); time.sleep(0.7); w = W.HWND(u.FindWindowW("TunekAyarlar", None))
    def click(x, y): u.PostMessageW(w, 0x202, 0, y << 16 | x); time.sleep(0.4)
    click(80, 83); r = W.RECT(); u.GetWindowRect(w, C.byref(r))
    if before is None:
        click(622, 418); check("açılışta başlama yazıldı", run() == f'"{exe}"')
        ImageGrab.grab((r.left, r.top, r.right, r.bottom)).save(out / "70-genel.png")
        click(622, 418); check("geri alındı", run() is None)
finally:
    stop(p)
    if run() != before:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, RUN, 0, winreg.KEY_SET_VALUE) as h:
            winreg.DeleteValue(h, "Tunek") if before is None else winreg.SetValueEx(h, "Tunek", 0, 1, before)
sys.exit(bool(bad))
