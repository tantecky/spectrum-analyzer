#!/usr/bin/env python3
"""Generates the PWA icons in public/ from a single vector-style design.

Run from the repository root: python3 scripts/generate_icons.py
Requires Pillow. The generated PNGs are committed, so this only needs to run
again when the icon design changes.
"""

from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "public"
SUPERSAMPLE = 4

BACKGROUND_TOP = (14, 28, 46)
BACKGROUND_BOTTOM = (5, 10, 17)

# (horizontal offset from center, height fraction, color)
BARS = [
    (-0.25, 0.15, (56, 189, 248)),
    (-0.125, 0.50, (45, 212, 191)),
    (0.0, 0.28, (94, 234, 212)),
    (0.125, 0.70, (163, 230, 53)),
    (0.25, 0.17, (190, 242, 100)),
]


def lerp(a, b, t):
    return tuple(round(x + (y - x) * t) for x, y in zip(a, b))


def render_icon(size, *, maskable=False):
    n = size * SUPERSAMPLE

    # Vertical gradient background.
    background = Image.new("RGB", (n, n))
    draw = ImageDraw.Draw(background)
    for y in range(n):
        draw.line([(0, y), (n, y)], fill=lerp(BACKGROUND_TOP, BACKGROUND_BOTTOM, y / (n - 1)))
    canvas = background.convert("RGBA")

    # Soft cyan glow in the upper-left of the signal area.
    glow = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    gd = ImageDraw.Draw(glow)
    radius = int(n * 0.42)
    gd.ellipse(
        [n * 0.08 - radius, n * 0.02 - radius, n * 0.08 + radius, n * 0.02 + radius],
        fill=(56, 189, 248, 58),
    )
    radius2 = int(n * 0.34)
    gd.ellipse(
        [n * 0.92 - radius2, n * 0.9 - radius2, n * 0.92 + radius2, n * 0.9 + radius2],
        fill=(163, 230, 53, 30),
    )
    glow = glow.filter(ImageFilter.GaussianBlur(n * 0.11))
    canvas = Image.alpha_composite(canvas, glow)

    # Scale the mark down for maskable icons so every bar stays inside the
    # central 80% safe zone.
    mark_scale = 0.74 if maskable else 0.9
    bar_width = n * 0.062 * mark_scale

    # Blurred bar glow underneath the crisp bars.
    bar_glow = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    bgd = ImageDraw.Draw(bar_glow)
    for offset, height_fraction, color in BARS:
        cx = n / 2 + offset * n * mark_scale
        height = height_fraction * n * mark_scale
        box = [cx - bar_width / 2, n / 2 - height / 2, cx + bar_width / 2, n / 2 + height / 2]
        bgd.rounded_rectangle(box, radius=bar_width / 2, fill=color + (135,))
    bar_glow = bar_glow.filter(ImageFilter.GaussianBlur(n * 0.022))
    canvas = Image.alpha_composite(canvas, bar_glow)

    # Crisp spectrum bars.
    bars = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    bd = ImageDraw.Draw(bars)
    for offset, height_fraction, color in BARS:
        cx = n / 2 + offset * n * mark_scale
        height = height_fraction * n * mark_scale
        box = [cx - bar_width / 2, n / 2 - height / 2, cx + bar_width / 2, n / 2 + height / 2]
        bd.rounded_rectangle(box, radius=bar_width / 2, fill=color + (255,))
    canvas = Image.alpha_composite(canvas, bars)

    # Faint subtitle-like baseline under the bars, plus a rounded card frame.
    accent = Image.new("RGBA", (n, n), (0, 0, 0, 0))
    ad = ImageDraw.Draw(accent)
    if not maskable:
        border = max(1, round(n * 0.006))
        ad.rounded_rectangle(
            [border / 2, border / 2, n - 1 - border / 2, n - 1 - border / 2],
            radius=n * 0.215,
            outline=(125, 211, 252, 70),
            width=border,
        )
        corner_mask = Image.new("L", (n, n), 0)
        md = ImageDraw.Draw(corner_mask)
        md.rounded_rectangle([0, 0, n - 1, n - 1], radius=n * 0.225, fill=255)
        canvas.putalpha(corner_mask)
    canvas = Image.alpha_composite(canvas, accent)

    return canvas.resize((size, size), Image.Resampling.LANCZOS)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    render_icon(192).save(OUT / "icon-192.png", optimize=True)
    render_icon(512).save(OUT / "icon-512.png", optimize=True)
    render_icon(512, maskable=True).save(OUT / "icon-maskable-512.png", optimize=True)
    render_icon(180, maskable=True).save(OUT / "apple-touch-icon.png", optimize=True)
    print(f"Wrote icons to {OUT}")


if __name__ == "__main__":
    main()
