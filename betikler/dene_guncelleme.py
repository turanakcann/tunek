"""Güncellemeyi uçtan uca dener (derleme dışında yaklaşık 60 sn): yerel sunucu,
tek kullanımlık anahtar ve kendi LOCALAPPDATA klasörü. GitHub'a bağlanmaz,
kurulu Tünek'e ve gerçek imza anahtarına dokunmaz."""
import hashlib, http.server, json, os, winreg
from ortak import *
PORT = 47815; RUN = r"Software\Microsoft\Windows\CurrentVersion\Run"; UN = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Tunek"
home = Path(tempfile.mkdtemp(prefix="deneme-guncelleme-", dir=out)); atexit.register(clean, home)
data = home / "Programs/Tunek/data"; exe = home / "Programs/Tunek/tunek.exe"
env = dict(os.environ, LOCALAPPDATA=str(home), APPDATA=str(home / "roaming")); (home / "roaming/Microsoft/Windows/Start Menu/Programs").mkdir(parents=True)

def sign(*a):
    subprocess.run(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(root / "betikler/imzala.ps1"), "-Anahtar", str(home / "ozel.txt"), "-Acik", str(home / "acik.txt"), *map(str, a)], check=True, stdout=subprocess.DEVNULL)
sign("-Uret")
def build(v):
    e = dict(os.environ, TUNEK_DENEME_SURUM=v, TUNEK_DENEME_ADRES=f"http://127.0.0.1:{PORT}", TUNEK_DENEME_ANAHTAR=(home / "acik.txt").read_text().strip(), CARGO_PROFILE_RELEASE_LTO="false")
    e["PATH"] += os.pathsep + str(Path.home() / ".cargo/bin")
    subprocess.run(["cargo", "build", "--release", "-q", "--target-dir", str(root / "target/deneme")], cwd=root, env=e, check=True)
    return shutil.copy(root / "target/deneme/release/tunek.exe", home / f"tunek-{v}.exe")
old, new = build("9.9.0"), build("9.9.1")
sha = lambda f: hashlib.sha256(Path(f).read_bytes()).hexdigest()

files, seen = {}, []
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        seen.append(self.path); b = files.get(self.path)
        self.send_response(200 if b is not None else 404); self.send_header("Content-Length", str(len(b or b""))); self.end_headers(); self.wfile.write(b or b"")
    def log_message(self, *a): pass
srv = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), H); threading.Thread(target=srv.serve_forever, daemon=True).start()
def offer(v, f, spoil_notice=False, spoil_file=False):
    files.clear(); n = home / "bildirim.txt"; sign("-Surum", v, "-Dosya", f, "-Cikis", n); b, e = n.read_bytes(), Path(f).read_bytes()
    files["/latest/download/guncelleme.txt"] = b.replace(b"tr=", b"tr=x") if spoil_notice else b
    files[f"/download/v{v}/TunekKurulum.exe"] = e[:-1] + bytes([e[-1] ^ 1]) if spoil_file else e

def until(f, s=12):
    end = time.time() + s
    while time.time() < end:
        try:
            if f(): return True
        except OSError: pass
        except ValueError: pass
        time.sleep(0.1)
    return False
def memo(): return json.loads((data / "guncelleme.json").read_text(encoding="utf8")) if (data / "guncelleme.json").exists() else {}
def pid():
    p = W.DWORD(); h = island()
    if h: u.GetWindowThreadProcessId(W.HWND(h), C.byref(p))
    return p.value
def win(): return u.FindWindowW("TunekAyarlar", None)
def click(x, y, wait=0.4): u.PostMessageW(W.HWND(win()), 0x202, 0, y << 16 | x); time.sleep(wait)
def page():
    subprocess.run([exe], env=env); until(win); time.sleep(0.4); click(80, 20 + 6 * 44 + 19)
def snap(name):
    r = W.RECT(); u.GetWindowRect(W.HWND(win()), C.byref(r)); ImageGrab.grab((r.left, r.top, r.right, r.bottom)).save(out / f"{name}.png")
def close():
    if island(): u.PostMessageW(W.HWND(island()), 0x10, 0, 0)
    return until(lambda: not island(), 6)
def fresh(mode):
    """Eski sürümü kurar; dock kapalı, Windows çubuğuna dokunulmaz."""
    close(); time.sleep(0.6); shutil.rmtree(data, ignore_errors=True); data.mkdir(parents=True); seen.clear()
    (data / "config.toml").write_text(f'dock = false\nrenk = "mor"\nguncelleme = "{mode}"\n', encoding="utf8")
    r = subprocess.run([old, "--kur"], env=env); check(f"[{mode}] eski sürüm kuruldu", r.returncode == 0 and until(island) and sha(exe) == sha(old)); return pid()

def saved():
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, UN) as h: return [winreg.EnumValue(h, i) for i in range(winreg.QueryInfoKey(h)[1])]
    except FileNotFoundError: return None
def run():
    try:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, RUN) as h: return winreg.QueryValueEx(h, "Tunek")[0]
    except FileNotFoundError: return None
if island(): sys.exit("Tünek zaten çalışıyor; önce kapatın.")
kept, line = saved(), run()
try:
    offer("9.9.1", new); a = fresh("haber")
    check("haber verildi, kendiliğinden inmedi", until(lambda: memo().get("haber") == "9.9.1") and len(seen) == 1 and pid() == a)
    page(); snap("90-hazir"); click(556, 76, 0)
    check("tek tıkla güncellendi", until(lambda: pid() not in (0, a) and sha(exe) == sha(new)))
    time.sleep(1); check("sonuç bir kez söylendi", memo().get("denenen") == "9.9.1" and memo().get("suruyor") is False)
    check("ayarlar korundu, tur açılmadı", 'renk = "mor"' in (data / "config.toml").read_text(encoding="utf8") and not u.FindWindowW("TunekTur", None))
    check("inen dosya silindi", until(lambda: not (data / "guncelleme").exists())); n = len(seen); time.sleep(1.5)
    page(); snap("91-guncel"); check("yeni sürüm kendini yeniden kurmadı", sha(exe) == sha(new) and not any("Kurulum" in s for s in seen[n:]))

    offer("9.9.1", new, spoil_file=True); a = fresh("haber"); until(lambda: memo().get("haber")); page(); click(556, 76, 2); snap("92-bozuk")
    check("bozuk dosya kurulmadı", pid() == a and sha(exe) == sha(old) and any("Kurulum" in s for s in seen) and not list((data / "guncelleme").glob("*")) )
    offer("9.9.1", new, spoil_notice=True); a = fresh("kendiliginden"); time.sleep(3.5)
    check("imzası bozuk bildirim yok sayıldı", len(seen) == 1 and not memo().get("haber") and pid() == a)
    files.clear(); a = fresh("haber"); time.sleep(3); check("bildirim yokken sessiz", len(seen) == 1 and not memo() and pid() == a)
    offer("9.9.1", new); a = fresh("kapali"); time.sleep(3.5); check("kapalıyken hiç bakılmadı", not seen and pid() == a)

    offer("9.9.1", new); a = fresh("kendiliginden"); check("kendiliğinden kuruldu", until(lambda: pid() not in (0, a) and sha(exe) == sha(new)))
    time.sleep(1); report("güncellemeden sonra", type("P", (), {"_handle": k.OpenProcess(0x410, False, pid())})())
    offer("9.9.2", r"C:\Windows\System32\where.exe"); a = fresh("kendiliginden"); check("çalışmayan kurucu denendi", until(lambda: memo().get("denenen") == "9.9.2" and not memo()["suruyor"]))
    check("eski sürüm açık kaldı", pid() == a and sha(exe) == sha(old))
    srv.shutdown(); srv.server_close(); a = fresh("haber"); page(); time.sleep(6); snap("93-baglanti-yok"); check("bağlantı yokken çalışıyor", pid() == a)
finally:
    check("kapandı", close()); time.sleep(0.5)
    with winreg.CreateKey(winreg.HKEY_CURRENT_USER, UN) as h:
        for n, v, t in kept or []: winreg.SetValueEx(h, n, 0, t, v)
    if kept is None: winreg.DeleteKey(winreg.HKEY_CURRENT_USER, UN)
    # Kurulum açılış kaydını kendine çevirir; kullanıcınınki geri konur.
    if line is not None:
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, RUN, 0, winreg.KEY_SET_VALUE) as h: winreg.SetValueEx(h, "Tunek", 0, 1, line)
    check("kayıtlar eski halinde", saved() == kept and run() == line)
sys.exit(bool(bad))
