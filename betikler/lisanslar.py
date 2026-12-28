"""UCUNCU-TARAF-LISANSLARI.txt dosyasını üretir; bağımlılıklar değişince çalıştırılır.

Metinler crate'lerin kendi dosyalarından ve yüklü Rust'ın belgelerinden gelir. Emin olunamayan her durumda durur:
eksik bir lisans metni sessizce yayına girmesin.
"""
import html, json, re, subprocess, sys, tomllib
from pathlib import Path

sys.stdout.reconfigure(encoding="utf8")  # Windows'ta çıktı yönlendirilince Türkçe harfte durmasın.

root = Path(__file__).resolve().parent.parent
OUT, TARGET = root / "UCUNCU-TARAF-LISANSLARI.txt", "x86_64-pc-windows-msvc"
GRANT = "Permission is hereby granted, free of charge"
# Rust'ın kendi parçaları: bildirimleri "Rust deposundaki dosyalar" bölümündedir.
IN_TREE = {"alloc", "core", "panic_abort", "panic_unwind", "proc_macro", "profiler_builtins", "std", "std_detect", "sysroot", "test", "unwind"}
# Lisans dosyasında olmayıp kaynak dosyanın başında duran telif satırları.
EXTRA = {"chrono": ("src/format/parse.rs", "Portions copyright (c) 2015, John Nagle.")}

def run(*a): return subprocess.run(a, cwd=root, check=True, stdout=subprocess.PIPE, encoding="utf8").stdout
def read(p): return p.read_text(encoding="utf8").strip("\n")  # Satır sonları okurken LF olur.
def order(v): return [int(n) for n in re.findall(r"\d+", v)]

def texts(who, spdx, files):
    """Lisans ifadesinin istediği metinler. Seçenek varsa MIT; AND ile eklenen her lisansın metni ayrıca gerekir."""
    if not re.search(r"\bMIT\b", spdx or ""): sys.exit(f"{who}: MIT seçilemiyor (lisansı: {spdx}); koşullarına elle bakılmalı.")
    found = []
    for part in re.split(r"\s+AND\s+(?![^(]*\))", spdx or ""):
        ids = re.split(r"\s+OR\s+|/", part.strip("() "))
        if "MIT" in ids:
            named = [n for n in files if "mit" in re.split(r"[^a-z]+", n.lower())]
            whole = [n for n in files if re.match(r"(licen[sc]e|copying)(\.|$)", n.lower())]
            pick = [n for n in named or whole if GRANT in " ".join(files[n].split())]
        elif len(ids) == 1:
            pick = [n for n in files if ids[0].split("-")[0].lower() in n.lower()]
        else: pick = []
        if not pick: sys.exit(f"{who}: '{spdx}' için '{part}' metni bulunamadı (dosyalar: {', '.join(files) or 'yok'}).")
        found += [files[n] for n in pick if files[n] not in found]
    return found

def shipped():
    """Exe'ye giren crate'ler. `cargo tree` yalnızca açık özellikleri izler; `cargo metadata` kapalı isteğe bağlıları da sayar."""
    tree = run("cargo", "tree", "--locked", "--target", TARGET, "-e", "normal,no-proc-macro", "--prefix", "none", "--format", "{p}")
    names = {tuple(l.split()[:2]) for l in tree.splitlines() if l.strip()}
    meta = json.loads(run("cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", TARGET))
    found = [p for p in meta["packages"] if (p["name"], "v" + p["version"]) in names]
    if len(found) != len(names): sys.exit("cargo tree ile cargo metadata uyuşmuyor.")
    return sorted((p for p in found if p["name"] != "tunek"), key=lambda p: (p["name"], order(p["version"])))

def seal(lock):
    """Cargo.lock'un özeti (FNV-1a); src/licenses.rs aynısını hesaplar. Tünek'in kendi sürümü sayılmaz: her yayında değişir."""
    h, own = 0xcbf29ce484222325, False
    for line in lock.splitlines():
        if line.startswith("name = "): own = line == 'name = "tunek"'
        if own and line.startswith("version = "): continue
        for b in (line + "\n").encode(): h = (h ^ b) * 0x100000001b3 % 2**64
    return f"{h:016x}"

def grouped(items):
    """(ad, yazarlar, metin) listesinden bölüm yazar: aynı metin bir kez, altında onu kullananlar."""
    by = {}
    for name, authors, text in items: by.setdefault(text, []).append((name, authors))
    for text, users in by.items():
        yield "-" * 80 + f"\n{text}\n\nBu metnin geçerli olduğu crate'ler:"
        for name, authors in users:
            # Bazı crate'lerin metninde telif satırı yoktur; sahibi hiç değilse adıyla anılsın.
            names = ", ".join(re.sub(r"\s*<[^>]*>", "", a) for a in authors)
            yield f"  {name}" + (f" (yazarlar: {names})" if names and not re.search(r"copyright (\(c\)|©|\d)", text.lower()) else "")
        yield ""

def plain(part):
    """Rust belgesinin HTML parçası, iç içe kutular girintiyle."""
    depth, lines = 0, []
    for line in part.splitlines():
        depth += line.count("<div")
        text = html.unescape(re.sub(r"<[^>]+>", "", line)).strip()
        if text == "File/Directory:": text += " (belgede yazmıyor)"
        if text: lines.append(("\n" if text.startswith("File/") else "") + "  " * depth + text)
        depth -= line.count("</div")
    return "\n".join(lines)

def notices(page):
    """Belgedeki dış crate'ler: ad -> [(sürüm, lisans, yazarlar, {dosya: metin})]."""
    found = {}
    for block in page.split("<h3>")[1:]:
        name, version = re.match(r"\W*(.+?)-(\d+\.\d+\.\d+\S*)</h3>", block).groups()
        field = lambda k: html.unescape(re.search(rf"<b>{k}:</b>(.*?)</p>", block)[1]).strip()
        files = {html.unescape(n): html.unescape(t).rstrip().lstrip("\n")
                 for n, t in re.findall(r"<summary><code>(.*?)</code></summary>\s*<pre>(.*?)</pre>", block, re.S)}
        found.setdefault(name.replace("-", "_"), []).append((version, field("License"), [a for a in field("Authors").split(", ") if a], files))
    return found

def rust():
    sysroot = Path(run("rustc", "--print", "sysroot").strip()); doc = sysroot / "share/doc/rust"
    libs = sysroot / "lib/rustlib" / TARGET / "lib"
    if not libs.is_dir(): sys.exit("Windows hedefi yüklü değil: rustup target add x86_64-pc-windows-msvc")
    if not (doc / "COPYRIGHT-library.html").is_file(): sys.exit("Rust belgeleri yüklü değil: rustup component add rust-docs")
    page = read(doc / "COPYRIGHT-library.html"); tree = page.split('<h2 id="in-tree-files">')[1].split("<h2")[0].split("</h2>")[1]
    # Kitaplık belgesi bazı crate'leri atlıyor (addr2line, object...); onlar derleyicinin belgesinden alınır.
    lib, full = notices(page), notices(read(doc / "COPYRIGHT.html"))
    crates, items = [], []
    for name in sorted({re.match(r"lib(.+)-[0-9a-f]+\.rlib$", p.name)[1] for p in libs.glob("*.rlib")}):
        if name in IN_TREE or name.startswith("rustc_std_workspace_"): continue
        # libm, compiler_builtins'in içine gömülüdür; kendi .rlib dosyası olmaz.
        want = "libm" if name == "compiler_builtins" else name
        known = lib.get(want) or full.get(want)
        if not known: sys.exit(f"Rust standart kütüphanesi: {want} için bildirim bulunamadı.")
        raw = b"".join(p.read_bytes() for p in sorted(libs.glob(f"lib{name}-*.r*")))
        linked = re.search(rb"[/\\]" + want.replace("_", "[-_]").encode() + rb"-(\d+\.\d+\.\d+)[/\\]", raw)
        linked = linked and linked[1].decode()
        version, spdx, authors, files = max(known, key=lambda k: (k[0] == linked, order(k[0])))
        title = f"{want} {linked or version}"
        note = "" if linked == version else f"; metin {version} sürümünden" if linked else "; sürüm Rust belgesinden, kitaplık dosyasında yazmıyor"
        crates.append(f"  {title} ({spdx}{note})")
        items += [(title, authors, t) for t in texts(title, spdx, files)]
    mit = read(doc / "licenses/MIT.txt").replace("Copyright (c) <year> <copyright holders>", "Copyright (c) The Rust Project Developers (see https://thanks.rust-lang.org)")
    if "<" in mit: sys.exit("Rust'ın MIT metninde doldurulmamış yer var.")
    return run("rustc", "--version").strip(), libs.parent.name, plain(tree), mit, crates, items, doc / "licenses"

def main():
    ours = shipped(); names = {f"{p['name']} {p['version']}" for p in ours}; items = []
    for p in ours:
        who, home = f"{p['name']} {p['version']}", Path(p["manifest_path"]).parent
        files = {f.name: read(f) for f in sorted(home.iterdir()) if f.is_file() and re.match(r"(un)?licen[sc]e|copying", f.name.lower())}
        items += [(who, p["authors"], t) for t in texts(who, p["license"], files)]
        if p["name"] in EXTRA and EXTRA[p["name"]][1] not in read(home / EXTRA[p["name"]][0]): sys.exit(f"{who}: ek telif satırı değişmiş; EXTRA'ya bak.")
    lock = [(p["name"], p["version"]) for p in tomllib.loads(read(root / "Cargo.lock"))["package"] if p["name"] != "tunek"]
    rest = [f"- {n} {v}" for n, v in sorted(lock, key=lambda p: (p[0], order(p[1]))) if f"{n} {v}" not in names]
    version, target, tree, mit, crates, std, licenses = rust()
    def head(t): return ["=" * 80, t, "=" * 80, ""]
    out = ["ÜÇÜNCÜ TARAF LİSANSLARI", "",
        "Tünek'in içinde başkalarının yazdığı açık kaynak kod da vardır. Bu dosya o kodun telif ve izin metinlerini taşır.",
        "Birden çok lisans arasından seçim yapılabilen yerde MIT seçilmiştir. Tünek'in kendi lisansı: https://github.com/turanakcann/tunek/blob/main/LICENSE",
        "Dosya elle yazılmaz: python betikler/lisanslar.py", f"Cargo.lock özeti: {seal((root / 'Cargo.lock').read_text(encoding='utf8'))}", "",
        "This file contains the copyright and license notices of the third-party software included in Tünek.", "",
        *head("1. tunek.exe'ye giren crate'ler")]
    for p in ours:
        out += [f"- {p['name']} {p['version']}", f"  Lisans: {p['license']}", f"  Kaynak: {p['repository'] or 'https://crates.io/crates/' + p['name']}"]
        if p["name"] in EXTRA: out.append("  Ek telif ({}): {}".format(*EXTRA[p["name"]]))
    out += ["", *head("2. Bu crate'lerin lisans metinleri"), *grouped(items),
        *head("3. Rust standart kütüphanesi"), f"Sürüm: {version}, hedef {target}", "Kaynak: https://github.com/rust-lang/rust", "",
        mit, "", "-" * 80, "Rust deposundaki dosyalar (Rust'ın kendi belgesinden; Fuchsia dosyası Windows'ta derlenmez):", tree, "",
        "-" * 80, read(licenses / "Unicode-3.0.txt"), "", "-" * 80, read(licenses / "LLVM-exception.txt"), "",
        *head("4. Rust standart kütüphanesinin dış crate'leri"), *crates, "", *grouped(std),
        *head("5. Radix Colors 3.0.0 (renk tonları)"), "Kaynak: https://github.com/radix-ui/colors", "", read(root / "res/radix-colors-lisans.txt"), "",
        *head("6. tunek.exe'ye girmeyen paketler"), "Yalnızca derlerken çalışır veya başka işletim sistemleri içindir; Cargo.lock'ta adları geçer.", "", *rest]
    text = "\n".join(l.rstrip() for l in "\n".join(out).split("\n")) + "\n"
    OUT.write_text(text, encoding="utf8", newline="\n")
    print(f"{OUT.name}: {len(ours)} crate exe'de, {len(crates)} crate standart kütüphanede, {len(rest)} paket dışarıda, {len(text.encode())} bayt")

main()
