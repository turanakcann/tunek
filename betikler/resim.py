"""Testlerin çizdiği ham resimleri tek PNG sayfalarında toplar.
TUNEK_RESIM=.tmp/resim cargo test her_gorunum, sonra bu betik."""
import re, sys
from pathlib import Path
from PIL import Image
d = Path(__file__).parent.parent / ".tmp" / "resim"
pics = {}
for f in sorted(d.glob("*.bgra")):
    name, w, h = re.match(r"(.+)_(\d+)x(\d+)", f.stem).groups()
    pics[name] = Image.frombytes("RGBA", (int(w), int(h)), f.read_bytes(), "raw", "BGRA").convert("RGB")
def sheet(out, names, cols):
    ps = [pics[n] for n in names]; w, h = ps[0].size
    m = Image.new("RGB", (cols * (w + 10), -(-len(ps) // cols) * (h + 10)), "#808080")
    for i, p in enumerate(ps): m.paste(p, (i % cols * (w + 10), i // cols * (h + 10)))
    m.save(d / out)
colors = "kehribar mavi yesil mor turuncu".split()
sheet("renkler.png", [f"ada-{t}-{c}-100" for c in colors for t in ("koyu", "acik")], 2)
sheet("asama3.png", [f"{s}-{t}-mavi-100" for s in ("muzik", "kontrol") for t in ("koyu", "acik")], 2)
sheet("asama4.png", [f"{s}-{t}-mavi-100" for s in ("arama", "pano") for t in ("koyu", "acik")], 2)
sheet("asama5.png", [f"{s}-{t}-mavi-100" for s in ("takvim", "notlar") for t in ("koyu", "acik")], 2)
sheet("asama6.png", [f"{s}-{t}-mavi-100" for s in ("ozel", "ozel-hata") for t in ("koyu", "acik")], 2)
sheet("raf.png", [f"{s}-{t}-mavi-100" for s in ("raf", "ada") for t in ("koyu", "acik")], 2)
sheet("kapali.png", [f"kapali-{s}-{t}-mavi-150" for s in ("saat", "muzik", "ses", "caps") for t in ("koyu", "acik")], 2)
sheet("yazma.png", [f"ayar-yaz-{t}-mavi-100" for t in ("koyu", "acik")], 2)
sheet("ayarlar.png", [f"ayar{i}-{t}-mavi-100" for i in range(4) for t in ("koyu", "acik")], 2)
sheet("buyuk.png", ["ada-acik-mor-150", "ada-koyu-yesil-150"], 1)
