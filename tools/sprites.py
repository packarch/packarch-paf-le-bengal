#!/usr/bin/env python3
"""Fabrique l'atlas de sprites de Paf le Bengal.

Chaque piece est decrite ici en SVG (unites : centimetres, y vers le bas,
origine = pivot de la piece). Le script les range dans un atlas, le rend en PNG
avec rsvg-convert et ecrit la table des rectangles pour le jeu :

    assets/atlas.png   image embarquee dans les binaires
    src/atlas.rs       rectangle, pivot et echelle de chaque piece

Usage : python3 tools/sprites.py [apercu.png]
(avec un chemin, ecrit aussi un apercu de l'atlas sur fond de ciel)

Dependances : rsvg-convert (librsvg), Pillow, NumPy.
"""

import math
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
ATLAS_W = 2048
PAD = 12  # marge autour de chaque piece (px)

INK = "#1d1519"

# pelage de Baby Kart (chat tigre gris)
TAB = "#9d9da5"
TAB_HI = "#b4b4bb"
TAB_LT = "#f1f0e9"
TAB_DK = "#2c2b31"
PINK = "#f0a2ab"
NOSE = "#e2808d"
MOUTH = "#5a1620"
TONGUE = "#ec7787"

# pelage du Gremlin du Bengal
BG = "#e0a04a"
BG_HI = "#efb866"
BG_LT = "#faefd4"
BG_SPOT = "#4a2912"
BG_MID = "#a0632a"

BLOOD = "#a80d14"
BLOOD_DK = "#6d060c"
BLOOD_HI = "#e2333a"
BONE = "#f4eed8"

PARTS = []  # (nom, boite, ppm, svg)
DEFS = []
_uid = [0]


def uid(prefix="i"):
    _uid[0] += 1
    return f"{prefix}{_uid[0]}"


def part(name, box, ppm, svg):
    PARTS.append((name, box, ppm, svg))


def lin(stops, x1=0, y1=0, x2=0, y2=1):
    """Degrade lineaire (coordonnees relatives a la forme). stops : [(pos, couleur[, opacite])]."""
    i = uid("g")
    s = "".join(
        f'<stop offset="{st[0]}" stop-color="{st[1]}"' + (f' stop-opacity="{st[2]}"' if len(st) > 2 else "") + "/>"
        for st in stops
    )
    DEFS.append(f'<linearGradient id="{i}" x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}">{s}</linearGradient>')
    return f"url(#{i})"


def rad(stops, cx=0.5, cy=0.5, r=0.5):
    i = uid("g")
    s = "".join(
        f'<stop offset="{st[0]}" stop-color="{st[1]}"' + (f' stop-opacity="{st[2]}"' if len(st) > 2 else "") + "/>"
        for st in stops
    )
    DEFS.append(f'<radialGradient id="{i}" cx="{cx}" cy="{cy}" r="{r}">{s}</radialGradient>')
    return f"url(#{i})"


def ell(cx, cy, rx, ry):
    return f"M {cx - rx} {cy} a {rx} {ry} 0 1 0 {2 * rx} 0 a {rx} {ry} 0 1 0 {-2 * rx} 0 Z"


def capsule(length, w0, w1, x0=0.0):
    """Membre le long de +x : demi-largeur w0 a l'origine, w1 au bout, bouts arrondis."""
    return (
        f"M {x0} {-w0} L {length} {-w1} A {w1} {w1} 0 0 1 {length} {w1} "
        f"L {x0} {w0} A {w0} {w0} 0 0 1 {x0} {-w0} Z"
    )


def path(d, fill="none", stroke=None, sw=1.0, op=None, extra=""):
    a = f'<path d="{d}" fill="{fill}"'
    if stroke:
        a += f' stroke="{stroke}" stroke-width="{sw}" stroke-linecap="round" stroke-linejoin="round"'
    if op is not None:
        a += f' opacity="{op}"'
    return a + f" {extra}/>"


def lines(ds, stroke, sw, op=None):
    return "".join(path(d, stroke=stroke, sw=sw, op=op) for d in ds)


def sil(shapes, sw):
    """Silhouette : contour d'encre autour de l'UNION des formes, puis les
    remplissages (chacun avec ses details decoupes a sa forme).
    shapes : [(d, remplissage, details)]."""
    out = "".join(path(d, fill=INK, stroke=INK, sw=2 * sw) for d, _, _ in shapes)
    for d, fill, inner in shapes:
        out += path(d, fill=fill)
        if inner:
            c = uid("c")
            out += f'<clipPath id="{c}"><path d="{d}"/></clipPath><g clip-path="url(#{c})">{inner}</g>'
    return out


def crescent(cx, cy, rx, ry, dx, dy, op=0.2, color="#1b1630"):
    """Croissant d'ombre : grand disque troue d'un disque decale vers la lumiere."""
    d = ell(cx, cy, rx * 1.6, ry * 1.6) + " " + ell(cx + dx, cy + dy, rx, ry)
    return f'<path d="{d}" fill="{color}" fill-rule="evenodd" opacity="{op}"/>'


def gloss(cx, cy, rx, ry, ang=0, op=0.3):
    return f'<ellipse cx="{cx}" cy="{cy}" rx="{rx}" ry="{ry}" fill="#fff" opacity="{op}" transform="rotate({ang} {cx} {cy})"/>'


# ---------------------------------------------------------------------------
# Baby Kart
# ---------------------------------------------------------------------------

T_SW = 2.3
FUR = lin([(0, TAB_HI), (1, "#8a8a93")], 1, 0, 0, 1)
FUR_LIMB = lin([(0, TAB_HI), (0.5, TAB), (1, "#83838c")], 0, 0, 0, 1)


def tiger_torso():
    d = "M -30 5 C -44 -24 -44 -68 -27 -90 C -13 -104 14 -104 27 -89 C 41 -68 40 -24 31 5 Z"
    inner = (
        f'<ellipse cx="17" cy="-42" rx="19" ry="41" fill="{TAB_LT}"/>'
        f'<ellipse cx="20" cy="-30" rx="13" ry="24" fill="#fff" opacity="0.5"/>'
        + lines(
            [
                "M -46 -74 Q -33 -72 -24 -79",
                "M -48 -57 Q -34 -54 -25 -60",
                "M -48 -40 Q -35 -36 -26 -41",
                "M -46 -22 Q -34 -18 -27 -22",
                "M 44 -66 Q 36 -64 31 -69",
                "M 45 -49 Q 37 -46 32 -50",
            ],
            TAB_DK,
            5,
        )
        + path("M -60 -120 C -14 -84 -22 -20 -2 14 L -60 14 Z", fill="#1b1630", op=0.2)
        + path("M -40 14 L 40 14 L 40 -8 Q 0 2 -40 -10 Z", fill="#1b1630", op=0.16)
        + gloss(10, -88, 15, 5, 12, 0.3)
    )
    part("tiger_torso", (-48, -108, 46, 10), 256, sil([(d, FUR, inner)], T_SW))


def tiger_shorts():
    d = "M -36 -17 Q 0 -22 34 -17 L 39 23 Q 21 30 5 25 L 0 9 L -5 25 Q -22 30 -41 23 Z"
    blue = lin([(0, "#3f6fe6"), (1, "#1c3a9c")], 1, 0, 0, 1)
    inner = (
        path("M -40 -12.5 Q 0 -17.5 40 -12.5", stroke="#f4f4f4", sw=7)
        + path("M -40 -8.5 Q 0 -13.5 40 -8.5", stroke="#c8cbd8", sw=1.2)
        + path("M -21 -10 L -26 30", stroke="#f4f4f4", sw=4.5, op=0.95)
        + path("M -60 -30 C -30 -10 -34 20 -30 40 L -60 40 Z", fill="#0c1340", op=0.25)
        + path("M 0 9 L 0 -4", stroke="#16307f", sw=1.6)
        + gloss(20, -2, 9, 4, -10, 0.16)
    )
    part("tiger_shorts", (-45, -24, 43, 33), 256, sil([(d, blue, inner)], T_SW))


def limb(name, length, w0, w1, stripes, box_h):
    d = capsule(length, w0, w1)
    inner = (
        lines(stripes, TAB_DK, 4.2)
        + f'<rect x="-30" y="{w0 * 0.25}" width="{length + 60}" height="40" fill="#1b1630" opacity="0.2"/>'
        + f'<rect x="-30" y="{-w0 - 20}" width="{length + 60}" height="{20 + w0 * 0.42}" fill="#fff" opacity="0.14"/>'
    )
    m = max(w0, w1) + 3.5
    part(name, (-m, -box_h, length + m, box_h), 256, sil([(d, FUR_LIMB, inner)], T_SW))


def tiger_limbs():
    limb("tiger_thigh", 50, 12.5, 10.5, ["M 16 16 Q 19 5 15 -1", "M 33 15 Q 36 5 32 0"], 16.5)
    limb(
        "tiger_shin",
        48,
        10.5,
        8.2,
        ["M 9 14 Q 12 4 8 -1", "M 22 13 Q 25 4 21 0", "M 35 12 Q 38 4 34 0"],
        14.5,
    )
    limb("tiger_arm", 34, 9.2, 8.2, ["M 11 -12 Q 14 -3 10 3", "M 23 -12 Q 26 -3 22 2"], 13)
    limb("tiger_forearm", 34, 8.2, 7.2, ["M 13 -11 Q 16 -3 12 2", "M 23 -10 Q 26 -3 22 1"], 12)

    # pied (pivot : cheville), pose a plat
    d = "M -9 -4 C -9 -11 4 -12 9 -7 C 17 -6 26 -4 28 3 C 29 8 24 10 19 10 L -6 10 C -12 10 -12 2 -9 -4 Z"
    inner = (
        f'<ellipse cx="21" cy="5" rx="10" ry="7" fill="{TAB_LT}"/>'
        + lines(["M 17 10 L 16.5 5", "M 22.5 9.5 L 22 5"], INK, 1.1)
        + lines(["M -3 -12 Q 0 -6 -3 -1"], TAB_DK, 3.6)
        + f'<rect x="-20" y="5" width="60" height="10" fill="#1b1630" opacity="0.18"/>'
    )
    part("tiger_foot", (-15, -15, 32, 14), 256, sil([(d, FUR, inner)], T_SW))

    # poing
    d = ell(0, 0, 9.6, 8.8)
    inner = (
        lines(["M 2 -9 Q 4.5 -5 2.5 -1", "M 6 -7 Q 8 -3 6.5 0"], INK, 1.0, 0.75)
        + crescent(0, 0, 9.6, 8.8, 3, -3, 0.2)
        + gloss(2, -4.5, 4, 2, -20, 0.2)
    )
    part("tiger_hand", (-13, -13, 13, 13), 256, sil([(d, lin([(0, TAB_HI), (1, TAB)]), inner)], T_SW))


def tiger_head(name, eyes="open", mouth="neutral", brows="angry"):
    ear_b = "M -28 -37 L -23 -71 L -1 -52 Z"
    ear_f = "M 5 -53 L 23 -71 L 29 -39 Z"
    tuft = "M -27 -27 L -43 -13 L -34 -13 L -39 -3 L -18 -6 Z"
    skull = ell(2, -26, 33, 28)
    muzzle = ell(25, -15.5, 14.5, 10.5)
    ear_in_b = path("M -22 -43 L -20 -62 L -9 -51 Z", fill=PINK)
    ear_in_f = path("M 12 -51 L 21.5 -62 L 24 -44 Z", fill=PINK)
    skull_in = (
        f'<ellipse cx="22" cy="-10" rx="22" ry="13" fill="{TAB_LT}" opacity="0.9"/>'
        + lines(["M -6 -54 L -4 -44", "M 3 -56 L 4 -45", "M 12 -55 L 11 -45"], TAB_DK, 4.6)
        + lines(["M -33 -32 L -20 -31", "M -32 -20 L -20 -22"], TAB_DK, 4.6)
        + crescent(2, -26, 33, 28, 7, -7, 0.2)
        + gloss(12, -48, 12, 4, 14, 0.22)
    )
    muzzle_in = crescent(25, -15.5, 14.5, 10.5, 2, -4, 0.1) + "".join(
        f'<circle cx="{x}" cy="{y}" r="0.8" fill="#6b6b74"/>' for x, y in [(27, -15), (30.5, -13.5), (27.5, -11.5)]
    )
    out = sil(
        [
            (ear_b, FUR, ear_in_b),
            (ear_f, FUR, ear_in_f),
            (tuft, TAB_LT, ""),
            (skull, FUR, skull_in),
            (muzzle, TAB_LT, muzzle_in),
        ],
        T_SW,
    )

    # yeux
    eye_col = rad([(0, "#e4f25a"), (1, "#a9c624")], 0.5, 0.4, 0.6)
    if eyes == "open":
        out += path(ell(9, -31, 7.6, 6.6), fill=eye_col, stroke=INK, sw=1.6)
        out += path(ell(27.5, -32, 4.6, 6.0), fill=eye_col, stroke=INK, sw=1.6)
        out += path(ell(10.6, -30.6, 2.3, 5.5), fill="#0e0c10")
        out += path(ell(28.6, -31.6, 1.6, 5.0), fill="#0e0c10")
        out += '<circle cx="7.3" cy="-33.6" r="1.7" fill="#fff"/><circle cx="26.6" cy="-34.4" r="1.2" fill="#fff"/>'
    else:
        out += path(ell(9, -31, 7.6, 6.6), fill="#85858e", stroke=INK, sw=1.6)
        out += path(ell(27.5, -32, 4.6, 6.0), fill="#85858e", stroke=INK, sw=1.6)
        out += lines(["M 2.5 -30 Q 9 -26.5 15.5 -30", "M 23.5 -31 Q 27.5 -28 31.5 -31"], INK, 1.6)
    # sourcils
    if brows == "angry":
        out += lines(["M -2 -43 L 17 -36.5", "M 34 -41.5 L 22.5 -37"], TAB_DK, 4.6)
    else:  # inquiet / depite
        out += lines(["M -2 -38 L 16 -42.5", "M 34 -40 L 23 -42"], TAB_DK, 4.2)

    # moustaches
    out += lines(
        [
            "M 31 -16 Q 45 -21 57 -20",
            "M 31 -13.5 Q 46 -14 58 -11",
            "M 30 -11 Q 43 -7 54 -3",
            "M 15 -11 Q 8 -8 3 -3",
            "M 17 -8.5 Q 12 -4 9 1",
        ],
        "#fdfdfd",
        1.1,
    )
    # truffe et bouche
    out += path("M 33 -24.5 L 40.5 -24 L 36.8 -19.3 Z", fill=NOSE, stroke=INK, sw=1.2)
    if mouth == "neutral":
        out += path("M 36.8 -19.3 L 36.3 -14.5 Q 30 -9.5 23 -12.5", stroke=INK, sw=1.5)
    elif mouth == "grin":
        out += path("M 16.5 -13.5 Q 28 -9 39 -14.5 Q 37 -0.5 27 -1.5 Q 18.5 -3 16.5 -13.5 Z", fill=MOUTH, stroke=INK, sw=1.4)
        out += path(ell(28, -4.6, 5, 2.3), fill=TONGUE)
        out += path("M 19.5 -12 L 22.5 -6 L 25 -11 Z", fill="#fff", stroke=INK, sw=0.6)
        out += path("M 31.5 -11 L 34 -6 L 36.5 -12.3 Z", fill="#fff", stroke=INK, sw=0.6)
    elif mouth == "effort":
        out += path("M 18 -13.5 Q 28 -10.5 38.5 -14.5 L 37 -6.5 Q 28 -3.5 19.5 -6.5 Z", fill="#fff", stroke=INK, sw=1.4)
        out += lines(["M 23 -12 L 23.5 -5.5", "M 28 -11.3 L 28 -4.6", "M 33 -12 L 32.6 -5.4", "M 18.8 -10 Q 28 -7 37.8 -10.6"], INK, 0.9)
    else:  # moue
        out += path("M 36.8 -19.3 L 36.3 -15", stroke=INK, sw=1.5)
        out += path("M 23 -9 Q 30 -15 37.5 -11.5", stroke=INK, sw=1.5)
    part(name, (-47, -76, 61, 7), 256, out)


def bat():
    def hw(r):
        return 2.8 + (7.5 - 2.8) * min(max((r + 10) / 135.0, 0.0), 1.0)

    d = (
        "M -10 -2.7 L 30 -3.0 C 60 -3.6 85 -7.5 112 -7.5 C 122 -7.5 126 -4 126 0 "
        "C 126 4 122 7.5 112 7.5 C 85 7.5 60 3.6 30 3.0 L -10 2.7 Z"
    )
    knob = ell(-11, 0, 3.3, 5.0)
    wood = lin([(0, "#e7bb7c"), (0.45, "#c08a4a"), (1, "#80501f")])
    grain = lines(
        ["M 34 -1 Q 70 -3 118 -2.5", "M 40 1.5 Q 80 3 120 2", "M 62 -4 Q 90 -5.5 112 -5"], "#8a5a26", 0.6, 0.6
    )
    grip = (
        '<rect x="-8" y="-6" width="33" height="12" fill="#2b2b30"/>'
        + lines([f"M {x} -4 L {x + 3} 4" for x in range(-6, 24, 4)], "#55555e", 1.0)
        + '<rect x="-8" y="-6" width="33" height="2.2" fill="#fff" opacity="0.12"/>'
    )
    inner = grain + gloss(80, -4.2, 38, 1.1, -2, 0.35) + grip
    out = sil([(d, wood, inner), (knob, lin([(0, "#b98347"), (1, "#6f4318")]), "")], 1.9)

    # fil barbele
    wire = ""
    r, side = 42.0, 1.0
    while r < 116:
        r2 = r + 9
        a = (r, -hw(r) * side)
        b = (r2, hw(r2) * side)
        seg = f"M {a[0]} {a[1]} L {b[0]} {b[1]}"
        wire += path(seg, stroke=INK, sw=2.7) + path(seg, stroke="#c3c6cf", sw=1.5)
        c = r + 4.5
        o = hw(c) + 4.6
        for s in (1, -1):
            barb = f"M {c - 2.4} {-o * s} L {c} {-(o - 4.5) * s} L {c + 2.4} {-o * s}"
            wire += path(barb, stroke=INK, sw=2.2) + path(barb, stroke="#9a9da7", sw=1.1)
        r, side = r2, -side
    part("bat", (-17, -14.5, 130, 14.5), 256, out + wire)

    # sang sur la batte (dessine par-dessus, plus ou moins opaque)
    c = uid("c")
    red = lin([(0, BLOOD_HI), (0.4, BLOOD), (1, BLOOD_DK)])
    b = (
        f'<clipPath id="{c}"><path d="{d}"/></clipPath><g clip-path="url(#{c})">'
        + path("M 76 -10 Q 80 -3 74 0 Q 82 4 78 10 L 130 10 L 130 -10 Z", fill=red)
        + "".join(f'<circle cx="{x}" cy="{y}" r="{rr}" fill="{BLOOD}"/>' for x, y, rr in [(68, 1, 2.2), (60, -2, 1.3), (71, -3.5, 1.2)])
        + gloss(104, -4.4, 14, 1.0, 0, 0.45)
        + "</g>"
    )
    part("bat_blood", (-17, -14.5, 130, 14.5), 256, b)


# ---------------------------------------------------------------------------
# Le Gremlin du Bengal
# ---------------------------------------------------------------------------

B_SW = 1.45
B_FUR = lin([(0, BG_HI), (0.55, BG), (1, "#c98434")])
ROSETTES = [
    (-17, -5.5, 3.6),
    (-8, -8.5, 4.0),
    (3, -7.5, 3.6),
    (12.5, -5.5, 3.1),
    (-12.5, 1.5, 3.1),
    (-1.5, 0, 3.6),
    (9, 0.5, 2.9),
    (-21.5, 2.5, 2.6),
    (19.5, -1.5, 2.6),
    (-22, -6, 2.2),
]
BODY_D = "M -26.5 0 C -27.5 -12 -10 -15 4 -14 C 17 -13 27 -10 27.5 0 C 27.5 10 14 14 0 14 C -14 14 -26 10 -26.5 0 Z"


def rosettes(pts):
    out = ""
    for k, (x, y, r) in enumerate(pts):
        a = -20 + (k * 37) % 50
        out += (
            f'<g transform="rotate({a} {x} {y})">'
            f'<ellipse cx="{x}" cy="{y}" rx="{r}" ry="{r * 0.78}" fill="{BG_SPOT}"/>'
            f'<ellipse cx="{x + r * 0.12}" cy="{y + r * 0.1}" rx="{r * 0.56}" ry="{r * 0.4}" fill="{BG_MID}"/></g>'
        )
    return out


def body_inner():
    return (
        path("M -30 7 Q -4 0.5 30 5 L 30 18 L -30 18 Z", fill=BG_LT)
        + rosettes(ROSETTES)
        + path("M -30 10 Q 0 6 30 9 L 30 18 L -30 18 Z", fill="#3a1d30", op=0.16)
        + gloss(-2, -11.3, 17, 1.7, 3, 0.3)
    )


def bengal_body():
    part("bengal_body", (-30, -18, 31, 17.5), 512, sil([(BODY_D, B_FUR, body_inner())], B_SW))

    # moities (demembrement) : le corps coupe en deux, sans la tranche
    for name, x0, x1, box in [
        ("bengal_half_front", 0, 40, (-3, -18, 31, 17.5)),
        ("bengal_half_back", -40, 0, (-30, -18, 3, 17.5)),
    ]:
        c = uid("c")
        zig = "M 0 -20 L 2.2 -13 L -1.8 -8 L 2 -2 L -2 4 L 1.8 10 L -1 20"
        if x0 == 0:
            clip = f"{zig} L 40 20 L 40 -20 Z"
        else:
            clip = f"{zig} L -40 20 L -40 -20 Z"
        body = sil([(BODY_D, B_FUR, body_inner())], B_SW)
        out = f'<clipPath id="{c}"><path d="{clip}"/></clipPath><g clip-path="url(#{c})">{body}</g>'
        c2 = uid("c")
        out += (
            f'<clipPath id="{c2}"><path d="{BODY_D}"/></clipPath>'
            f'<g clip-path="url(#{c2})">{path(zig, stroke=INK, sw=B_SW * 2)}</g>'
        )
        part(name, box, 512, out)

    # tranche sanglante (cou, torse, patte : mise a l'echelle par le jeu)
    flesh = rad([(0, BLOOD_HI), (0.7, BLOOD), (1, BLOOD_DK)], 0.45, 0.4, 0.6)
    out = sil([(ell(0, 0, 4.6, 12.5), flesh, "")], 1.2)
    for y in (-7, -1.5, 4):
        out += path(f"M -1 {y} L 5.5 {y + 1}", stroke=INK, sw=2.6) + path(f"M -1 {y} L 5.5 {y + 1}", stroke=BONE, sw=1.5)
    gut = "M 0 7 Q 6 9 5 14 Q 4 18 8 19"
    out += path(gut, stroke=INK, sw=4.2) + path(gut, stroke="#e98d98", sw=2.8) + path(gut, stroke="#f6b9c0", sw=0.8)
    part("gore_cut", (-7, -15, 11.5, 22), 512, out)

    # os qui depasse (patte arrachee)
    out = path("M 0 0 L 6 0", stroke=INK, sw=3.6) + path("M 0 0 L 6 0", stroke=BONE, sw=2.3)
    out += path(ell(6.6, -1.1, 1.3, 1.3) + ell(6.6, 1.1, 1.3, 1.3), fill=BONE, stroke=INK, sw=0.7)
    out += path(ell(0, 0, 2.1, 3.0), fill=flesh, stroke=INK, sw=0.9)
    part("gore_bone", (-3.5, -4.5, 9.5, 4.5), 512, out)

    # plaie
    out = path(
        "M -5 0 Q -3 -3.4 0 -2.2 Q 3.5 -3.6 5 -0.4 Q 3.6 2.8 0.4 2.2 Q -3 3.4 -5 0 Z", fill=BLOOD_DK, stroke=INK, sw=0.5
    )
    out += path("M -3.4 0 Q -1.5 -1.6 0.2 -0.9 Q 2.6 -1.7 3.5 0 Q 2 1.5 0.2 1 Q -2 1.6 -3.4 0 Z", fill=BLOOD_HI)
    out += gloss(-1, -0.6, 1.2, 0.4, -15, 0.6)
    part("wound", (-6.5, -5, 6.5, 5), 512, out)


def bengal_leg():
    d = capsule(13, 2.9, 2.6)
    paw = ell(14.6, 0.3, 3.5, 3.1)
    inner = (
        lines(["M 5 -4 Q 6.5 -1 5 2", "M 9 -4 Q 10.5 -1 9 2"], BG_SPOT, 1.5)
        + '<rect x="-6" y="0.8" width="30" height="8" fill="#3a1d30" opacity="0.18"/>'
    )
    paw_in = lines(["M 16.2 -1.4 L 17.8 -1.2", "M 16.4 0.6 L 18 0.7"], INK, 0.5) + crescent(14.6, 0.3, 3.5, 3.1, 0, -1.4, 0.12)
    part("bengal_leg", (-5, -5, 20, 5.5), 512, sil([(d, B_FUR, inner), (paw, BG_LT, paw_in)], B_SW))


def bengal_head(name, face):
    ear_b = "M -10.5 -3 L -8.5 -18.5 L 1 -8 Z"
    ear_f = "M 1.5 -8 L 8.5 -19.5 L 11.5 -3 Z"
    if face == "ko":  # oreilles rabattues
        ear_b = "M -10.5 -2 L -16 -13 L -1 -8.5 Z"
        ear_f = "M 1 -8.5 L 2 -18 L 10.5 -5 Z"
    skull = ell(0, 0, 12.2, 10.6)
    muzzle = ell(7.6, 4.2, 6.2, 4.7)
    if face == "ko":
        ear_in = (path("M -8.5 -4.5 L -13 -11.5 L -3.5 -8 Z", fill=PINK), path("M 2.8 -8.5 L 3 -15 L 8.5 -6.5 Z", fill=PINK))
    else:
        ear_in = (path("M -8 -5 L -7.5 -15 L -2 -8.5 Z", fill=PINK), path("M 4 -8 L 8 -16 L 9.6 -5.5 Z", fill=PINK))
    skull_in = (
        f'<ellipse cx="5" cy="7" rx="9" ry="5.5" fill="{BG_LT}"/>'
        + lines(["M -3.4 -10.5 L -2.4 -6.4", "M 0.8 -11 L 1.3 -6.8", "M 4.8 -10.4 L 4.4 -6.8"], BG_SPOT, 1.4)
        + lines(["M -12.5 -0.5 L -7.5 -1", "M -11.5 3.6 L -7 2.8"], BG_SPOT, 1.4)
        + crescent(0, 0, 12.2, 10.6, 2.6, -2.8, 0.18, "#3a1d30")
        + gloss(3.5, -8.2, 4.5, 1.3, 12, 0.25)
    )
    out = sil(
        [(ear_b, B_FUR, ear_in[0]), (ear_f, B_FUR, ear_in[1]), (skull, B_FUR, skull_in), (muzzle, BG_LT, "")], B_SW
    )
    eye_col = rad([(0, "#9df06a"), (1, "#3fae3a")], 0.5, 0.4, 0.6)
    if face in ("calm", "smug"):
        out += path(ell(2.4, -2, 3.7, 3.3), fill=eye_col, stroke=INK, sw=0.9)
        out += path(ell(9.1, -2.4, 2.3, 3.0), fill=eye_col, stroke=INK, sw=0.9)
        out += path(ell(3.2, -1.8, 1.15, 2.7), fill="#0e0c10") + path(ell(9.6, -2.2, 0.85, 2.4), fill="#0e0c10")
        out += '<circle cx="1.5" cy="-3.2" r="0.85" fill="#fff"/><circle cx="8.6" cy="-3.5" r="0.6" fill="#fff"/>'
        out += lines(["M -1.4 -1.6 L -5 -3.2", "M 3.6 1.6 L 5.2 3.2"], BG_SPOT, 1.0)
    elif face == "blink":
        out += lines(["M -1 -2 Q 2.4 0.4 5.8 -2", "M 7.2 -2.4 Q 9.2 -0.6 11.2 -2.4"], INK, 1.0)
        out += lines(["M -1.4 -1.6 L -5 -3.2"], BG_SPOT, 1.0)
    elif face == "scared":
        out += path(ell(2.2, -2.6, 4.6, 4.6), fill="#fff", stroke=INK, sw=0.9)
        out += path(ell(9.3, -2.9, 2.9, 3.8), fill="#fff", stroke=INK, sw=0.9)
        out += '<circle cx="3.2" cy="-2.4" r="1.2" fill="#0e0c10"/><circle cx="9.9" cy="-2.7" r="0.9" fill="#0e0c10"/>'
        out += lines(["M -2 -8.6 L 3 -9.4", "M 8 -9.2 L 11.2 -8"], BG_SPOT, 1.0)
    else:  # ko
        for cx, cy, s in [(2.4, -2, 2.6), (9.1, -2.4, 1.9)]:
            out += lines(
                [f"M {cx - s} {cy - s} L {cx + s} {cy + s}", f"M {cx - s} {cy + s} L {cx + s} {cy - s}"], INK, 1.2
            )
    # moustaches
    out += lines(["M 10.5 4 Q 16.5 2 21.5 1.2", "M 10.5 5.6 Q 16.5 6.2 21.5 7.8", "M 4 5.2 Q -2 6.2 -6 9"], "#fdfdfd", 0.6)
    # truffe, bouche
    out += path("M 11.2 0.7 L 14.4 0.9 L 12.7 3.2 Z", fill="#d86f7c", stroke=INK, sw=0.6)
    if face in ("calm", "blink"):
        out += path("M 12.7 3.2 L 12.5 5 Q 10.2 7 7.6 5.8", stroke=INK, sw=0.8)
    elif face == "smug":
        out += path("M 12.7 3.2 L 12.5 5 Q 9.5 8.4 5.6 5.4", stroke=INK, sw=0.8)
    elif face == "scared":
        out += path(ell(9.8, 6.6, 2.7, 3.2), fill=MOUTH, stroke=INK, sw=0.8)
        out += path(ell(9.8, 8.2, 1.6, 1.1), fill=TONGUE)
    else:
        out += path("M 12.7 3.2 L 12.5 5.2 Q 10 7 7.4 6", stroke=INK, sw=0.8)
        out += path("M 9 6.2 Q 9.2 11.6 11.4 11.6 Q 13.6 11.6 13 5.6 Z", fill=TONGUE, stroke=INK, sw=0.7)
        out += path("M 11 7 L 11.2 10", stroke="#c9566a", sw=0.5)
    part(name, (-18, -22, 23.5, 14), 512, out)


def bengal_flat():
    """Le bengal en crepe (Altitude), tete a gauche, pivot au sol."""
    body = "M -46 -6 C -46 -12 -20 -13.5 0 -13.5 C 22 -13.5 46 -12 46 -6 C 46 -1 22 0 0 0 C -22 0 -46 -1 -46 -6 Z"
    head = ell(-56, -5.6, 13.5, 5.6)
    ear1 = "M -66 -8 L -72 -13.5 L -60 -10.5 Z"
    ear2 = "M -55 -10.5 L -49 -15 L -47 -8.5 Z"
    legs = [("M -40 -3 L -52 -1.5", -52), ("M -22 -3 L -34 -1.2", -34), ("M 22 -3 L 34 -1.2", 34), ("M 38 -3 L 51 -1.5", 51)]
    out = ""
    for d, fx in legs:
        out += path(d, stroke=INK, sw=5 + 2 * B_SW) + path(ell(fx, -1.6, 3.6, 2.0), fill=INK, stroke=INK, sw=2 * B_SW)
    for d, fx in legs:
        out += path(d, stroke=BG, sw=5) + path(ell(fx, -1.6, 3.6, 2.0), fill=BG_LT)
    spots = [(-28, -9.5, 4.2), (-13, -10.5, 5), (3, -10, 4.6), (19, -10, 4.2), (33, -8.5, 3.2), (-38, -7, 2.8)]
    b_in = (
        path("M -50 -5 Q 0 -8 50 -5 L 50 2 L -50 2 Z", fill=BG_LT)
        + "".join(
            f'<ellipse cx="{x}" cy="{y}" rx="{r}" ry="{r * 0.36}" fill="{BG_SPOT}"/>'
            f'<ellipse cx="{x}" cy="{y}" rx="{r * 0.55}" ry="{r * 0.17}" fill="{BG_MID}"/>'
            for x, y, r in spots
        )
        + gloss(0, -12.2, 30, 0.8, 0, 0.3)
    )
    h_in = f'<ellipse cx="-62" cy="-3" rx="7" ry="3" fill="{BG_LT}"/>'
    out += sil([(ear1, B_FUR, ""), (ear2, B_FUR, ""), (body, B_FUR, b_in), (head, B_FUR, h_in)], B_SW)
    for cx in (-59.5, -52.5):
        s = 1.7
        out += lines(
            [f"M {cx - s} {-6.6 - s * 0.6} L {cx + s} {-6.6 + s * 0.6}", f"M {cx - s} {-6.6 + s * 0.6} L {cx + s} {-6.6 - s * 0.6}"],
            INK,
            1.0,
        )
    out += path("M -66 -3.4 Q -73 -3.6 -74 -1.4 Q -72 0 -66 -1.4 Z", fill=TONGUE, stroke=INK, sw=0.7)
    part("bengal_flat", (-77, -17.5, 57, 3), 512, out)


def helmet():
    glass = rad([(0, "#ffffff", 0.05), (0.75, "#bfe6ff", 0.2), (1, "#dff3ff", 0.5)], 0.5, 0.5, 0.5)
    out = path(ell(0, 0, 19, 19), fill=glass, stroke="#eef7ff", sw=1.3)
    out += path("M -13 -8 Q -9 -15 -1 -16.5", stroke="#fff", sw=2.2, op=0.75)
    out += '<circle cx="-14.5" cy="-3.5" r="1.2" fill="#fff" opacity="0.7"/>'
    out += path("M -12 15.5 Q 0 20.5 12 15.5", stroke="#8f98a8", sw=3.2) + path("M -12 15.5 Q 0 20.5 12 15.5", stroke="#d7dde8", sw=1.4)
    part("helmet", (-21.5, -21.5, 21.5, 23), 512, out)


# ---------------------------------------------------------------------------
# Objets
# ---------------------------------------------------------------------------


def rrect(x, y, w, h, r):
    return (
        f"M {x + r} {y} L {x + w - r} {y} A {r} {r} 0 0 1 {x + w} {y + r} L {x + w} {y + h - r} "
        f"A {r} {r} 0 0 1 {x + w - r} {y + h} L {x + r} {y + h} A {r} {r} 0 0 1 {x} {y + h - r} "
        f"L {x} {y + r} A {r} {r} 0 0 1 {x + r} {y} Z"
    )


def frange(a, b, step):
    while a < b:
        yield a
        a += step


def cat_tree():
    """Arbre a chat geant (pivot : le sol, a x = 0 du monde)."""
    sw = 2.2
    sisal = lin([(0, "#a48250"), (0.35, "#f0d8a8"), (0.7, "#cfac74"), (1, "#8d6a3a")], 0, 0, 1, 0)
    carpet = lin([(0, "#a393c6"), (0.5, "#7d6ea4"), (1, "#594b7c")])

    def post(x0, x1, y0, y1):
        rope = lines([f"M {x0 - 1} {y} L {x1 + 1} {y + 1.8}" for y in frange(y0 + 3, y1, 5.5)], "#8a6a3e", 0.9, 0.75)
        sh = f'<rect x="{x0 - 2}" y="{y0}" width="{x1 - x0 + 4}" height="16" fill="{lin([(0, "#1b1630", 0.5), (1, "#1b1630", 0)])}"/>'
        return (rrect(x0, y0, x1 - x0, y1 - y0, 1), sisal, rope + sh)

    def plat(x0, x1, y0, y1):
        h = y1 - y0
        inner = (
            f'<rect x="{x0}" y="{y0}" width="{x1 - x0}" height="{h * 0.3}" fill="#fff" opacity="0.28"/>'
            + "".join(f'<circle cx="{x}" cy="{y0 + h * (0.45 + 0.3 * ((k * 7) % 3) / 2)}" r="0.7" fill="#4a3d6b" opacity="0.5"/>' for k, x in enumerate(frange(x0 + 4, x1 - 3, 6.5)))
        )
        return (rrect(x0, y0, x1 - x0, h, h / 2), carpet, inner)

    out = sil([post(155, 180, -155, -12), post(205, 222, -101, -12)], sw)
    out += sil([post(162, 184, -385, -238)], sw)
    # equerre sous la plateforme du haut
    out += path("M 164 -340 L 112 -385", stroke=INK, sw=9 + 2 * sw) + path("M 164 -340 L 112 -385", stroke="#b8935c", sw=9)
    out += path("M 161 -342 L 110 -386", stroke="#e6cc98", sw=2.2, op=0.8)
    # niche
    niche_in = (
        f'<rect x="140" y="-232" width="20" height="70" fill="#fff" opacity="0.08"/>'
        f'<rect x="196" y="-232" width="30" height="70" fill="#1b1630" opacity="0.22"/>'
        f'<circle cx="181" cy="-197" r="21" fill="#a797ca"/>'
    )
    out += sil([(rrect(145, -232, 75, 66, 5), lin([(0, "#8676ad"), (1, "#5a4c7e")]), niche_in)], sw)
    hole = rad([(0, "#050408"), (0.7, "#171222"), (1, "#30264a")], 0.45, 0.55, 0.6)
    out += path(ell(181, -197, 17, 17), fill=hole, stroke=INK, sw=1.8)
    out += path("M 168 -205 Q 181 -219 194 -205", stroke="#000", sw=3, op=0.35)
    out += sil(
        [plat(100, 236, -14, 0), plat(185, 246, -111, -100), plat(110, 226, -167, -155), plat(139, 226, -241, -230)],
        sw,
    )
    # sommet : plateforme et coussin
    cushion = lin([(0, "#f3c5d6"), (1, "#c27f9d")])
    out += sil([(ell(171, -402, 25, 7.5), cushion, gloss(166, -405, 12, 2, -4, 0.4))], sw)
    out += sil([plat(32, 200, -396, -384)], sw)
    out += path("M 152 -402 Q 171 -398 190 -402", stroke="#a9607f", sw=1, op=0.7)
    part("cat_tree", (27, -414, 250, 4), 200, out)

    # pompon
    fluff = "M 0 -7.5 " + " ".join(
        f"Q {9.6 * math.cos(a - 0.26):.2f} {9.6 * math.sin(a - 0.26):.2f} {7.5 * math.cos(a):.2f} {7.5 * math.sin(a):.2f}"
        for a in [-math.pi / 2 + (k + 1) * math.tau / 12 for k in range(12)]
    ) + " Z"
    pink = rad([(0, "#ffa9cf"), (1, "#d6407f")], 0.6, 0.35, 0.7)
    out = sil([(fluff, pink, gloss(2.2, -3, 2.6, 1.5, -25, 0.45) + crescent(0, 0, 7.5, 7.5, 2, -2.2, 0.18))], 1.4)
    part("pompon", (-11, -11, 11, 11), 400, out)


def mine():
    """Mine (pivot : le sol, au centre). Le voyant est allume par le jeu."""
    base = "M -45 -1 Q -46 -11 -31 -12.5 L 31 -12.5 Q 46 -11 45 -1 Q 44 3.5 0 3.5 Q -44 3.5 -45 -1 Z"
    dome = "M -29 -11.5 C -29 -33 29 -33 29 -11.5 Z"
    steel = lin([(0, "#5f665a"), (1, "#262a25")])
    olive = rad([(0, "#8e9a78"), (0.6, "#56624a"), (1, "#2f372b")], 0.65, 0.25, 0.9)
    hz = uid("c")
    band = f'<rect x="-50" y="-9.5" width="100" height="7" fill="#f2c81e"/>' + "".join(
        f'<path d="M {x} -2.5 L {x + 5} -9.5 L {x + 9} -9.5 L {x + 4} -2.5 Z" fill="#1d1519"/>' for x in range(-50, 50, 9)
    )
    base_in = band + '<rect x="-50" y="-0.5" width="100" height="6" fill="#000" opacity="0.35"/>' + gloss(-8, -11.6, 30, 0.8, 0, 0.25)
    dome_in = (
        crescent(0, -12, 29, 21, 6, -5, 0.3)
        + gloss(11, -24, 9, 2.6, 22, 0.35)
        + "".join(f'<circle cx="{x}" cy="-13.8" r="1.1" fill="#1d1519" opacity="0.7"/>' for x in (-22, -11, 0, 11, 22))
    )
    out = ""
    # detonateurs
    for x, a in [(-17, -28), (17, 28)]:
        out += f'<g transform="rotate({a} {x} -22)">' + sil([(rrect(x - 2.2, -31, 4.4, 9, 1.2), "#3b4038", "")], 1.3) + "</g>"
    out += sil([(base, steel, base_in), (dome, olive, dome_in)], 1.9)
    out += sil([(rrect(-4.2, -33, 8.4, 6, 1.5), "#22251f", "")], 1.4)
    part("mine", (-49, -37, 49, 7), 256, out)


def yarn():
    """Pelote : base ombree (teintee par le jeu), brins (tournent), reflet (fixe)."""
    base = rad([(0, "#ffffff"), (0.55, "#e2e2e2"), (0.85, "#a8a8a8"), (1, "#7e7e7e")], 0.63, 0.3, 0.78)
    part("yarn_base", (-53.5, -53.5, 53.5, 53.5), 256, sil([(ell(0, 0, 50, 50), base, "")], 2.4))

    c = uid("c")
    strands = ""
    for k in range(6):
        ry = 9 + 7.2 * k
        rot = k * 31
        strands += (
            f'<g transform="rotate({rot})">'
            f'<ellipse rx="49" ry="{ry}" fill="none" stroke="#000" stroke-width="2" opacity="0.26"/>'
            f'<ellipse rx="49" ry="{ry}" fill="none" stroke="#fff" stroke-width="1" opacity="0.3" transform="translate(0 -1.6)"/></g>'
        )
    for k in range(4):
        rot = 15 + k * 47
        strands += f'<g transform="rotate({rot})"><path d="M -48 6 Q 0 {18 + 6 * k} 48 -4" fill="none" stroke="#000" stroke-width="1.6" opacity="0.2"/></g>'
    part(
        "yarn_strands",
        (-50, -50, 50, 50),
        256,
        f'<clipPath id="{c}"><circle r="48.4"/></clipPath><g clip-path="url(#{c})">{strands}</g>',
    )
    out = gloss(19, -25, 15, 8, 32, 0.5) + gloss(27, -15, 4, 2.5, 32, 0.6)
    out += f'<path d="{ell(0, 0, 48.6, 48.6)} {ell(5, -5, 48.6, 48.6)}" fill="#120c22" fill-rule="evenodd" opacity="0.28" clip-path="url(#{c})"/>'
    part("yarn_gloss", (-50, -50, 50, 50), 256, out)

    # tache de sang sur le dessus
    red = lin([(0, BLOOD_HI), (0.5, BLOOD), (1, BLOOD_DK)])
    d = (
        "M -26 -41 Q 0 -53 26 -41 Q 30 -34 25 -30 Q 23 -17 19.5 -17 Q 16 -17 15.5 -29 Q 9 -27 7 -31 "
        "Q 6 -8 2.5 -8 Q -1 -8 -1.5 -30 Q -9 -27 -12 -31 Q -13 -21 -16 -21 Q -19 -21 -19 -32 Q -30 -33 -26 -41 Z"
    )
    out = path(d, fill=red, stroke=BLOOD_DK, sw=1) + gloss(-6, -42, 10, 1.6, -6, 0.4)
    part("yarn_stain", (-32, -53, 32, -5), 256, out)


def pigeon():
    sw = 1.3
    grey = lin([(0, "#b9bfcc"), (1, "#7d8494")])
    body = "M -20 -1 C -20 -11 0 -13.5 12 -11 C 20 -9 23 -3 20 2 C 16 10 -6 12 -16 8 C -20 6 -20 3 -20 -1 Z"
    tail = "M -15 -3 L -37 -8 L -39 -2 L -35 3.5 L -15 6 Z"
    neck = "M 9 -11 C 12 -18 17 -20 22 -19 L 25 -6 C 21 0 12 0 8 -4 Z"
    head = ell(22.5, -17.5, 7, 6.6)
    neck_col = lin([(0, "#5aa88f"), (0.6, "#8a66b8"), (1, "#7d8494")])
    body_in = (
        path("M -22 4 Q 0 8 22 0 L 22 14 L -22 14 Z", fill="#e9ecf2", op=0.75)
        + path("M -22 6 Q 0 10 22 3 L 22 14 L -22 14 Z", fill="#1b1630", op=0.14)
    )
    tail_in = lines(["M -37 -5 L -20 -1.5", "M -38 0.5 L -20 2"], "#3d4250", 1.6)
    out = lines(["M -2 9 L -6 14.5", "M 4 9 L 2 15"], INK, 2.6) + lines(["M -2 9 L -6 14.5", "M 4 9 L 2 15"], "#e0707a", 1.3)
    out += sil([(tail, grey, tail_in), (body, grey, body_in), (neck, neck_col, ""), (head, grey, gloss(21, -21, 3, 1.2, 0, 0.3))], sw)
    out += path("M 28.5 -19 L 35.5 -16.4 L 28.8 -14.8 Z", fill="#3a3530", stroke=INK, sw=0.8)
    out += path(ell(27.6, -19, 1.3, 1.0), fill="#f1ede4")
    out += '<circle cx="24" cy="-18.6" r="2.2" fill="#ff9a1f" stroke="#1d1519" stroke-width="0.7"/><circle cx="24.3" cy="-18.6" r="0.95" fill="#0e0c10"/>'
    part("pigeon", (-42, -27, 38, 18), 384, out)

    # aile (pivot : l'epaule ; pointe vers +x)
    wing = "M -3 -3 C 6 -9 22 -8 32 -2 L 27 0.5 L 30 4 L 23 4.5 L 24 8 L 15 7 C 6 8 -3 5 -3 -3 Z"
    w_in = lines(["M 6 4.5 L 22 1.5", "M 9 7 L 23 5"], "#3d4250", 1.8) + gloss(12, -5, 9, 1.4, -4, 0.3)
    part("pigeon_wing", (-6, -11, 35, 11), 384, sil([(wing, lin([(0, "#aab1bf"), (1, "#69707f")]), w_in)], sw))


def drone():
    sw = 1.6
    shell = lin([(0, "#5d6470"), (0.5, "#3a3f49"), (1, "#22252c")])
    arm = lin([(0, "#70778a"), (1, "#3b404b")])
    body = "M -30 -9 Q -30 -15 -18 -15.5 L 18 -15.5 Q 30 -15 30 -9 L 27 8 Q 26 12 20 12 L -20 12 Q -26 12 -27 8 Z"
    out = sil(
        [
            (rrect(-55, -20.5, 110, 5.5, 2.5), arm, gloss(0, -19.6, 50, 0.7, 0, 0.3)),
            (rrect(-53.5, -27, 7, 8, 2), "#2b2f37", ""),
            (rrect(46.5, -27, 7, 8, 2), "#2b2f37", ""),
            (body, shell, gloss(0, -12.6, 22, 1.4, 0, 0.3) + '<rect x="-32" y="3" width="64" height="12" fill="#000" opacity="0.25"/>'),
            (rrect(-7, 10, 14, 7, 2), "#555b68", ""),
        ],
        sw,
    )
    # oeil mecanique
    eye = rad([(0, "#ffd0c0"), (0.35, "#ff4a2a"), (1, "#7d0f08")], 0.45, 0.4, 0.6)
    out += path(ell(0, -2, 8.5, 8.5), fill="#15171b", stroke=INK, sw=1.2)
    out += path(ell(0, -2, 5.6, 5.6), fill=eye) + '<circle cx="-1.8" cy="-4" r="1.4" fill="#fff" opacity="0.85"/>'
    out += path("M -11 -12.5 L 11 -8", stroke=INK, sw=2.6)
    out += lines(["M -24 4 L -14 4", "M 14 4 L 24 4"], "#8b93a3", 1.4)
    part("drone", (-58, -30, 58, 20), 384, out)

    # embout d'aspirateur (pivot : le raccord du tuyau, en haut)
    noz = "M -4.5 0 L 4.5 0 L 6 5 L 15 12 L 15 16 L -15 16 L -15 12 L -6 5 Z"
    n_in = lines(["M -15 13.2 L 15 13.2"], "#8b93a3", 1.2) + '<rect x="-16" y="14.2" width="32" height="3" fill="#000" opacity="0.45"/>' + gloss(-6, 9.5, 5, 1, 38, 0.3)
    part("drone_nozzle", (-18, -3, 18, 19), 384, sil([(noz, shell, n_in)], sw))


def fish():
    gold = lin([(0, "#fff6b8"), (0.4, "#ffc933"), (1, "#c97d07")])
    body = "M 27 0 C 20 -9.5 2 -11.5 -12 -6.5 C -17 -4.5 -20 -2 -22 0 C -20 2 -17 4.5 -12 6.5 C 2 11.5 20 9.5 27 0 Z"
    tail = "M -19 0 L -34 -11 Q -29 0 -34 11 Z"
    fin = "M 0 -9 Q 5 -17 12 -9.5 Z"
    scales = "".join(
        f'<path d="M {x} {y - 2.6} q 3.4 2.6 0 5.2" fill="none" stroke="#b56a05" stroke-width="0.7" opacity="0.65"/>'
        for x in range(-12, 13, 5)
        for y in (-3.4, 1.8)
    )
    b_in = (
        path("M -30 2.5 Q 0 5 30 0 L 30 14 L -30 14 Z", fill="#fffbe2", op=0.75)
        + scales
        + gloss(4, -6.4, 15, 1.3, -3, 0.6)
        + path("M 15.5 -6.5 Q 12 0 15.5 6.5", stroke="#b56a05", sw=0.9)
    )
    out = sil([(tail, lin([(0, "#ffb31f"), (1, "#c26f04")]), lines(["M -31 -6 L -22 -1", "M -31 6 L -22 1", "M -31 0 L -22 0"], "#a85f03", 0.7)), (fin, "#f0a51a", ""), (body, gold, b_in)], 1.3)
    out += '<circle cx="20.5" cy="-1.8" r="2.6" fill="#fff" stroke="#1d1519" stroke-width="0.7"/><circle cx="21.2" cy="-1.8" r="1.3" fill="#0e0c10"/>'
    part("fish", (-37, -19, 30, 14), 384, out)


def markers():
    # jalon de distance (pivot : le sol)
    stripes = "".join(f'<rect x="-6" y="{y}" width="12" height="8" fill="#e23b32"/>' for y in (-47, -31, -15))
    post = (rrect(-2.6, -46, 5.2, 46, 1.2), "#f6f4ee", stripes + '<rect x="-0.4" y="-50" width="6" height="52" fill="#000" opacity="0.18"/>')
    out = sil([post, (ell(0, -47.5, 3.8, 3.8), "#f6f4ee", crescent(0, -47.5, 3.8, 3.8, 1, -1, 0.2))], 1.5)
    part("marker", (-7, -54, 7, 3), 256, out)

    # fanion du record (pivot : le sol)
    gold = lin([(0, "#ffe35a"), (1, "#f0a814")])
    flag = "M 2 -124 Q 30 -128 60 -110 Q 30 -104 2 -92 Z"
    f_in = path("M 0 -100 Q 30 -108 62 -112 L 62 -90 L 0 -90 Z", fill="#b46a00", op=0.3) + gloss(22, -117, 14, 2, 14, 0.4)
    out = sil([(rrect(-2.4, -126, 4.8, 126, 1.5), lin([(0, "#f4f4f4"), (1, "#a9adb8")], 0, 0, 1, 0), ""), (flag, gold, f_in), (ell(0, -128, 4.2, 4.2), gold, "")], 1.7)
    star = "M 0 -8 L 2.2 -2.6 L 8 -2.4 L 3.4 1.2 L 5 6.8 L 0 3.6 L -5 6.8 L -3.4 1.2 L -8 -2.4 L -2.2 -2.6 Z"
    out += f'<g transform="translate(22 -109) rotate(-8) scale(0.85)">{path(star, fill="#fff8d0", stroke="#a86400", sw=1.2)}</g>'
    part("flag", (-8, -135, 64, 3), 256, out)


# ---------------------------------------------------------------------------
# Decor (sans contour d'encre : il reste derriere les personnages)
# ---------------------------------------------------------------------------


def scenery():
    def cloud(name, puffs, w):
        c = uid("c")
        d = " ".join(ell(x, y, r, r * 0.9) for x, y, r in puffs)
        top = min(y - r for x, y, r in puffs)
        white = lin([(0, "#ffffff"), (0.6, "#f6f9fd"), (1, "#bccfe8")])
        lights = "".join(
            f'<ellipse cx="{x + r * 0.2}" cy="{y - r * 0.3}" rx="{r * 0.7}" ry="{r * 0.55}" fill="#fff" opacity="0.7"/>'
            for x, y, r in puffs
        )
        # fond plat : tout ce qui depasse sous la base est coupe
        out = (
            f'<clipPath id="{c}"><rect x="-10" y="{top - 10}" width="{w + 20}" height="{-top + 10}"/></clipPath>'
            f'<g clip-path="url(#{c})"><path d="{d}" fill="{white}"/>{lights}</g>'
        )
        part(name, (-2, top - 2, w + 2, 2), 100, out)

    cloud("cloud_a", [(34, -26, 26), (78, -46, 38), (128, -34, 30), (166, -22, 20)], 190)
    cloud("cloud_b", [(26, -20, 20), (62, -34, 28), (104, -52, 36), (150, -36, 30), (196, -24, 24), (228, -16, 16)], 250)
    cloud("cloud_c", [(22, -16, 16), (50, -26, 22), (82, -18, 18)], 104)

    # arbres des collines (teintes par le jeu selon la distance)
    leaf = rad([(0, "#9fd66a"), (0.6, "#5fa33d"), (1, "#3b7a2c")], 0.62, 0.3, 0.75)
    blobs = [(0, -62, 30), (-22, -46, 22), (22, -44, 24), (-6, -38, 24)]
    out = path("M -4 0 L -3 -34 L 3 -34 L 5 0 Z", fill=lin([(0, "#6b4a2a"), (1, "#4b3119")], 0, 0, 1, 0))
    out += "".join(path(ell(x, y, r, r * 0.92), fill=leaf) for x, y, r in blobs)
    out += "".join(f'<ellipse cx="{x + r * 0.3}" cy="{y - r * 0.4}" rx="{r * 0.45}" ry="{r * 0.28}" fill="#d8f5a0" opacity="0.35"/>' for x, y, r in blobs)
    part("tree", (-46, -94, 48, 2), 100, out)

    pine = lin([(0, "#3f8a55"), (1, "#245238")], 1, 0, 0, 1)
    out = path("M -3 0 L -3 -16 L 3 -16 L 3 0 Z", fill="#4b3119")
    for k, (y, w) in enumerate([(-14, 26), (-36, 21), (-58, 15)]):
        out += path(f"M {-w} {y} L 0 {y - 38} L {w} {y} Q 0 {y + 6} {-w} {y} Z", fill=pine)
        out += path(f"M 0 {y - 38} L {w} {y} Q {w * 0.5} {y + 3} {w * 0.25} {y - 2} Z", fill="#a6e08a", op=0.22)
    part("pine", (-28, -98, 28, 2), 100, out)

    bush = rad([(0, "#8fcc5c"), (1, "#3f7d2e")], 0.6, 0.3, 0.8)
    out = "".join(path(ell(x, y, r, r * 0.85), fill=bush) for x, y, r in [(-16, -8, 13), (0, -14, 17), (17, -8, 12)])
    part("bush", (-31, -31, 31, 4), 100, out)

    # touffes d'herbe et fleurs du premier plan (pivot : le sol)
    def tuft(name, blades, col_a, col_b):
        out = ""
        for k, (x, h, lean_) in enumerate(blades):
            col = col_a if k % 2 == 0 else col_b
            out += path(f"M {x - 1.7} 1 Q {x - 1 + lean_ * 0.4} {-h * 0.55} {x + lean_} {-h} Q {x + 0.6 + lean_ * 0.5} {-h * 0.5} {x + 1.7} 1 Z", fill=col)
        part(name, (-13, -19, 13, 2), 256, out)

    tuft("grass_a", [(-8, 8, -3), (-4, 13, -1.5), (0, 16, 1), (4, 12, 3), (8, 7, 4)], "#5fae36", "#7fca4a")
    tuft("grass_b", [(-7, 10, -4), (-2, 15, -2.5), (3, 11, 2.5), (7, 14, 5)], "#6fbd40", "#4f9a2e")

    def flower(name, petal, heart):
        out = path("M 0 1 Q 1.5 -6 0 -12", stroke="#3f8a2c", sw=1.3) + path("M 0 -4 Q 4 -6 5 -9 Q 1.5 -8 0 -4 Z", fill="#4f9a2e")
        for k in range(6):
            out += f'<ellipse cx="0" cy="-15.6" rx="1.7" ry="3.2" fill="{petal}" transform="rotate({k * 60} 0 -12.6)"/>'
        out += f'<circle cx="0" cy="-12.6" r="1.7" fill="{heart}"/>'
        part(name, (-6, -19, 7, 2), 256, out)

    flower("flower_a", "#ffffff", "#ffcf2e")
    flower("flower_b", "#ff6b6b", "#5a1620")
    flower("flower_c", "#ffe14a", "#e8862a")


# ---------------------------------------------------------------------------
# Atlas
# ---------------------------------------------------------------------------


def build_parts():
    tiger_torso()
    tiger_shorts()
    tiger_limbs()
    tiger_head("tiger_head", "open", "neutral")
    tiger_head("tiger_head_blink", "closed", "neutral")
    tiger_head("tiger_head_effort", "open", "effort")
    tiger_head("tiger_head_grin", "open", "grin")
    tiger_head("tiger_head_sad", "open", "sad", "worried")
    bat()
    bengal_body()
    bengal_leg()
    bengal_head("bengal_head", "calm")
    bengal_head("bengal_head_smug", "smug")
    bengal_head("bengal_head_blink", "blink")
    bengal_head("bengal_head_scared", "scared")
    bengal_head("bengal_head_ko", "ko")
    bengal_flat()
    helmet()
    cat_tree()
    mine()
    yarn()
    pigeon()
    drone()
    fish()
    markers()
    scenery()


def pack():
    """Rangement en etageres, les plus hautes pieces d'abord."""
    items = []
    for name, (x0, y0, x1, y1), ppm, svg in PARTS:
        k = ppm / 100.0
        w = math.ceil((x1 - x0) * k) + 2 * PAD
        h = math.ceil((y1 - y0) * k) + 2 * PAD
        items.append([name, (x0, y0, x1, y1), ppm, svg, w, h, 0, 0])
    order = sorted(range(len(items)), key=lambda i: -items[i][5])
    x = y = shelf = 0
    for i in order:
        it = items[i]
        if x + it[4] > ATLAS_W:
            x, y, shelf = 0, y + shelf, 0
        it[6], it[7] = x, y
        x += it[4]
        shelf = max(shelf, it[5])
    height = y + shelf
    return items, 1 << (height - 1).bit_length()


def bleed(img):
    """Etale la couleur des bords dans les pixels transparents voisins : sans
    cela le filtrage bilineaire ferait baver du noir autour des pieces."""
    a = np.asarray(img).astype(np.float32)
    rgb, alpha = a[..., :3].copy(), a[..., 3]
    known = alpha > 0
    for _ in range(8):
        acc = np.zeros_like(rgb)
        cnt = np.zeros(alpha.shape, np.float32)
        for dy, dx in ((0, 1), (0, -1), (1, 0), (-1, 0), (1, 1), (1, -1), (-1, 1), (-1, -1)):
            k = np.roll(known, (dy, dx), (0, 1))
            acc += np.roll(rgb, (dy, dx), (0, 1)) * k[..., None]
            cnt += k
        new = (~known) & (cnt > 0)
        rgb[new] = acc[new] / cnt[new][:, None]
        known = known | new
    out = np.dstack([rgb, alpha]).round().clip(0, 255).astype(np.uint8)
    return Image.fromarray(out, "RGBA")


def main():
    build_parts()
    items, height = pack()
    body = ""
    for name, (x0, y0, x1, y1), ppm, svg, w, h, ax, ay in items:
        k = ppm / 100.0
        c = uid("b")
        body += (
            f'<clipPath id="{c}"><rect x="{ax}" y="{ay}" width="{w}" height="{h}"/></clipPath>'
            f'<g clip-path="url(#{c})"><g transform="translate({ax + PAD - x0 * k} {ay + PAD - y0 * k}) scale({k})">{svg}</g></g>\n'
        )
    doc = (
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{ATLAS_W}" height="{height}" '
        f'viewBox="0 0 {ATLAS_W} {height}">\n<defs>{"".join(DEFS)}</defs>\n{body}</svg>\n'
    )
    assets = ROOT / "assets"
    assets.mkdir(exist_ok=True)
    png = assets / "atlas.png"
    subprocess.run(["rsvg-convert", "-o", str(png)], input=doc.encode(), check=True)
    img = bleed(Image.open(png).convert("RGBA"))
    img.save(png, optimize=True)

    rs = [
        "//! Table des sprites : fichier ecrit par tools/sprites.py, ne pas le modifier a la main.",
        "",
        "use crate::gfx::Sprite;",
        "",
        f"pub const ATLAS_W: f32 = {ATLAS_W}.0;",
        f"pub const ATLAS_H: f32 = {height}.0;",
        "",
    ]
    for name, (x0, y0, x1, y1), ppm, svg, w, h, ax, ay in sorted(items, key=lambda it: it[0]):
        k = ppm / 100.0
        rs.append(
            f"pub const {name.upper()}: Sprite = Sprite {{ x: {ax}.0, y: {ay}.0, w: {w}.0, h: {h}.0, "
            f"px: {PAD - x0 * k:.2f}, py: {PAD - y0 * k:.2f}, ppm: {ppm}.0 }};"
        )
    (ROOT / "src" / "atlas.rs").write_text("\n".join(rs) + "\n")
    print(f"atlas {ATLAS_W}x{height}, {len(items)} pieces, {png.stat().st_size // 1024} Ko")

    if len(sys.argv) > 1:
        bg = Image.new("RGBA", img.size, (120, 170, 230, 255))
        bg.alpha_composite(img)
        bg.convert("RGB").save(sys.argv[1])


if __name__ == "__main__":
    main()
