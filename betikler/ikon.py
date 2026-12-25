"""Uygulama ikonunu çizer: tüneğe konmuş küçük bir kuş."""
from pathlib import Path
from PIL import Image, ImageDraw

S = 1024
im = Image.new("RGBA", (S, S))
d = ImageDraw.Draw(im)
d.rounded_rectangle((32, 32, 992, 992), 230, fill="#141A1F")
amber, light = "#F2B84B", "#F5EFE2"
d.rounded_rectangle((150, 720, 874, 784), 32, fill=light)
d.polygon([(250, 700), (330, 440), (520, 640)], fill=amber)
d.pieslice((290, 270, 730, 720), 0, 360, fill=amber)
d.polygon([(700, 410), (840, 470), (705, 525)], fill=light)
d.ellipse((575, 400, 640, 465), fill="#141A1F")
sizes = [16, 20, 24, 32, 48, 64, 256]
im.save(Path(__file__).parent.parent / "res" / "tunek.ico", sizes=[(s, s) for s in sizes])
