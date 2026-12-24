#!/usr/bin/env python3
"""Draws Galaxy 2 VR's Steam library art: the SVGs beside this file, and the PNGs one folder up.

One gold star on a night sky, and the name in the same round strokes as Boto VR's. No font is used and
nothing comes from the game. Needs rsvg-convert."""
import math
import pathlib
import subprocess

HERE = pathlib.Path(__file__).resolve().parent
SKY = ("#6a5be0", "#3a2f9e", "#171345")
GOLD, LIGHT, SHADE, EYE, TEXT = "#ffc834", "#ffe079", "#f4a522", "#2a1a3d", "#fffaf0"


# ---- the letters: strokes 17 wide, cap height 100, baseline 0, up is negative
def oval(cx):
    return f"M{cx - 26.9} -34a26.9 26.9 0 1 1 53.8 0a26.9 26.9 0 1 1 -53.8 0Z"


GLYPHS = {
    "G": ("M79.3 -79.3A41.5 41.5 0 1 0 91.5 -50H58", 100),
    "a": (oval(34) + "M60.9 -59.5V-8.5", 69.4),
    "l": ("M8.5 -91.5V-8.5", 17),
    "x": ("M8.5 -59.5L52.5 -8.5M52.5 -59.5L8.5 -8.5", 61),
    "y": ("M8.5 -59.5L32 -8.5M54.5 -59.5L18.6 20", 63),
    "2": ("M9 -66.5A25 25 0 1 1 51.7 -48.8L11.4 -8.5H58", 67),
    "V": ("M8.5 -91.5L38 -8.5L67.5 -91.5", 76),
    "R": ("M8.5 -8.5V-91.5H33.5A22.25 22.25 0 0 1 33.5 -47H8.5M31.5 -47L59.7 -8.5", 68),
}
KERN = {"Ga": 11, "al": 15, "la": 13, "ax": 11, "xy": 6, "VR": 10}


def layout(text):
    pen, out, before = 0.0, "", ""
    for c in text:
        if c == " ":
            pen += 38
        else:
            pen += KERN.get(before + c, 0)
            d, width = GLYPHS[c]
            out += f'<path transform="translate({pen:.2f} 0)" d="{d}"/>'
            pen += width
        before = c
    return out, pen


def word(text, cx, baseline, cap):
    paths, width = layout(text)
    k = cap / 100
    return (f'<g filter="url(#text)"><g transform="translate({cx - width * k / 2:.2f} {baseline}) scale({k})" fill="none" '
            f'stroke="{TEXT}" stroke-width="17" stroke-linecap="round" stroke-linejoin="round">{paths}</g></g>')


# ---- the star, radius 100 around 0,0
def star_path(outer=100, inner=62, tip=0.40, notch=0.22):
    pts = []
    for i in range(10):
        a = math.radians(-90 + 36 * i)
        r = inner if i % 2 else outer
        pts.append((r * math.cos(a), r * math.sin(a)))
    d = ""
    for i, p in enumerate(pts):
        q = notch if i % 2 else tip
        a, b = pts[i - 1], pts[(i + 1) % 10]
        s = (p[0] + (a[0] - p[0]) * q, p[1] + (a[1] - p[1]) * q)
        e = (p[0] + (b[0] - p[0]) * q, p[1] + (b[1] - p[1]) * q)
        d += f"{'L' if d else 'M'}{s[0]:.2f} {s[1]:.2f}Q{p[0]:.2f} {p[1]:.2f} {e[0]:.2f} {e[1]:.2f}"
    return d + "Z"


def star(cx, cy, r, turn=12, shadow="star"):
    d = star_path()
    eye = "".join(f'<ellipse cx="{x}" cy="2" rx="7.2" ry="17" fill="{EYE}"/><ellipse cx="{x + 1.6}" cy="-5.5" rx="2.5" ry="4.6" fill="#fff"/>'
                  for x in (-17, 17))
    return (f'<g filter="url(#{shadow})"><g transform="translate({cx} {cy}) rotate({turn}) scale({r / 100})">'
            f'<clipPath id="in"><path d="{d}"/></clipPath><path d="{d}" fill="{GOLD}"/>'
            f'<g clip-path="url(#in)"><path d="M120 -120C70 -20 60 60 -70 120H120Z" fill="{SHADE}"/>'
            f'<path d="M-120 20C-70 -20 -40 -50 -22 -120H-120Z" fill="{LIGHT}"/></g>{eye}</g></g>')


def rings(cx, cy, r):
    return "".join(f'<circle cx="{cx}" cy="{cy}" r="{r * q:.1f}" fill="#fff" opacity=".055"/>' for q in (1, 0.74, 0.48))


def drop(name, dy, blur, opacity):
    return (f'<filter id="{name}" x="-30%" y="-30%" width="160%" height="160%"><feDropShadow dx="0" dy="{dy}" '
            f'stdDeviation="{blur}" flood-color="#0b0830" flood-opacity="{opacity}"/></filter>')


def picture(name, w, h, body, circles=()):
    sky = "".join(f'<stop offset="{o}" stop-color="{c}"/>' for o, c in zip((0, .55, 1), SKY))
    back = f'<rect width="{w}" height="{h}" fill="url(#sky)"/>' + "".join(rings(*c) for c in circles) if circles else ""
    (HERE / f"{name}.svg").write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><defs>'
        f'<linearGradient id="sky" x1="0" y1="0" x2="0" y2="1">{sky}</linearGradient>'
        f'{drop("star", 12, 14, .4)}{drop("text", 5, 7, .5)}</defs>{back}{body}</svg>\n')
    subprocess.run(["rsvg-convert", "-o", HERE.parent / f"{name}.png", HERE / f"{name}.svg"], check=True)


NAME = "Galaxy 2 VR"
picture("portrait", 600, 900, star(300, 360, 225) + word(NAME, 300, 760, 66), [(60, 110, 200), (590, 520, 230), (70, 900, 250)])
picture("wide", 920, 430, star(205, 222, 150) + word(NAME, 640, 246, 66), [(40, 60, 190), (900, 420, 230), (520, 0, 120)])
picture("hero", 1920, 620, star(1440, 325, 235), [(160, 40, 300), (980, 650, 330), (1840, 120, 260)])
picture("logo", 1400, 440, star(215, 225, 175) + word(NAME, 895, 275, 125))
picture("icon", 512, 512, star(256, 270, 205), [(70, 70, 190), (470, 470, 230)])
