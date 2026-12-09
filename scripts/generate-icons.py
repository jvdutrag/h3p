#!/usr/bin/env python3
"""Generates assets/ icons: the headphones glyph (ui/icons/headphones.svg) on the
accent gradient used by the sidebar card. Needs Pillow; macOS also needs iconutil."""
import shutil, subprocess, sys, tempfile
from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "assets"
N = 1024
SS = 2  # supersampling


def render(margin: float) -> Image.Image:
    S = N * SS
    m = int(S * margin)
    body = S - 2 * m
    # Gradient 135deg: #ffad00 -> darker, like the sidebar card.
    c0, c1 = (0xff, 0xc2, 0x3d), (0xd6, 0x8a, 0x00)
    grad = Image.new("RGB", (body, body))
    px = grad.load()
    for y in range(body):
        for x in range(body):
            t = (x + y) / (2 * (body - 1))
            px[x, y] = tuple(round(a + (b - a) * t) for a, b in zip(c0, c1))
    mask = Image.new("L", (body, body), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, body - 1, body - 1], radius=body * 0.225, fill=255)
    img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    img.paste(grad, (m, m), mask)

    # Glyph on the 24x24 grid of headphones.svg, stroke 2.
    s = body * 0.58 / 18
    ox = S / 2 - 12 * s
    oy = S / 2 - 12.5 * s
    P = lambda x, y: (ox + x * s, oy + y * s)
    w = round(2 * s)
    g = Image.new("RGBA", (S, S), (0, 0, 0, 0))
    d = ImageDraw.Draw(g)
    white = (255, 255, 255, 255)
    (x0, y0), (x1, y1) = P(3, 3), P(21, 21)
    d.arc([x0, y0, x1, y1], 180, 360, fill=white, width=w)
    for x in (3, 21):
        d.line([P(x, 12), P(x, 14)], fill=white, width=w)
    for xa, xb in ((3, 7), (17, 21)):
        a, b = P(xa, 14), P(xb, 21)
        d.rounded_rectangle([a[0] - w / 2, a[1] - w / 2, b[0] + w / 2, b[1] + w / 2],
                            radius=2.5 * s, outline=white, width=w)
    for x in (3, 21):  # round caps
        for y in (12,):
            cx, cy = P(x, y)
            d.ellipse([cx - w / 2, cy - w / 2, cx + w / 2, cy + w / 2], fill=white)
    img.alpha_composite(g)
    return img.resize((N, N), Image.LANCZOS)


generic = render(0.02)
mac = render(0.098)
OUT.mkdir(exist_ok=True)
generic.save(OUT / "icon.png")
generic.resize((256, 256), Image.LANCZOS).save(OUT / "icon-256.png")
generic.save(OUT / "icon.ico", sizes=[(s, s) for s in (16, 24, 32, 48, 64, 128, 256)])

if sys.platform == "darwin" and shutil.which("iconutil"):
    with tempfile.TemporaryDirectory() as t:
        iset = Path(t) / "icon.iconset"
        iset.mkdir()
        for base in (16, 32, 128, 256, 512):
            mac.resize((base, base), Image.LANCZOS).save(iset / f"icon_{base}x{base}.png")
            mac.resize((base * 2, base * 2), Image.LANCZOS).save(iset / f"icon_{base}x{base}@2x.png")
        subprocess.run(["iconutil", "-c", "icns", str(iset), "-o", str(OUT / "icon.icns")], check=True)
