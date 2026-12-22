#!/usr/bin/env python3
"""Every app icon, from icon.svg. Needs Pillow, and node with playwright (Chromium)."""
import re, subprocess, tempfile
from pathlib import Path
from PIL import Image, ImageDraw

HERE = Path(__file__).parent
APP = HERE.parent
SVG = (HERE / "icon.svg").read_text()
BARE = re.sub(r'<rect id="ground"[^>]*/>', "", SVG)  # the mark alone


def draw(svg: str) -> Image.Image:
    with tempfile.TemporaryDirectory() as d:
        (Path(d) / "i.html").write_text(
            "<style>*{margin:0;background:transparent}svg{display:block;width:1024px}</style>" + svg
        )
        subprocess.run(
            ["node", "-e", "const{chromium}=require('playwright');(async()=>{const b=await chromium.launch();"
             "const p=await b.newPage({viewport:{width:1024,height:1024}});await p.goto('file://'+process.argv[1]+'/i.html');"
             "await p.screenshot({path:process.argv[1]+'/i.png',omitBackground:true});await b.close()})()", d],
            check=True,
        )
        return Image.open(Path(d) / "i.png").convert("RGBA")


def size(im: Image.Image, n: int) -> Image.Image:
    return im.resize((n, n), Image.LANCZOS)


def on_canvas(im: Image.Image, share: float) -> Image.Image:
    out = Image.new("RGBA", (1024, 1024))
    n = round(1024 * share)
    out.paste(size(im, n), ((1024 - n) // 2,) * 2)
    return out


def rounded(im: Image.Image, radius: float) -> Image.Image:
    mask = Image.new("L", (4096, 4096))
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, 4095, 4095), 4096 * radius, 255)
    out = im.copy()
    out.putalpha(size(mask, 1024))
    return out


full, mark = draw(SVG), draw(BARE)
# iOS rounds them itself and takes no transparency
for f in (APP / "ios/Runner/Assets.xcassets/AppIcon.appiconset").glob("*.png"):
    size(full, Image.open(f).width).convert("RGB").save(f)
# macOS and Windows show them as they are
tile = rounded(full, 0.225)
mac = on_canvas(tile, 824 / 1024)
for f in (APP / "macos/Runner/Assets.xcassets/AppIcon.appiconset").glob("*.png"):
    size(mac, Image.open(f).width).save(f)
size(tile, 256).save(APP / "windows/runner/resources/app_icon.ico", sizes=[(n, n) for n in (16, 24, 32, 48, 64, 128, 256)])
size(tile, 256).save(APP / "assets/icon.png")  # the window on Linux
# Android: old launchers the tile, newer ones the mark on a colour, cut as the phone likes
for name, n in {"mdpi": 48, "hdpi": 72, "xhdpi": 96, "xxhdpi": 144, "xxxhdpi": 192}.items():
    res = APP / f"android/app/src/main/res/mipmap-{name}"
    size(tile, n).save(res / "ic_launcher.png")
    size(on_canvas(mark, 0.72), n * 108 // 48).save(res / "ic_launcher_foreground.png")
