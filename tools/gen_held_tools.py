#!/usr/bin/env python3
"""The held tools and the hand holding them: one source for the mockup and
for Blender.

Each tool is a shape in tool units (x along the handle from the grip, y up the
drawing, z out of it) filled with hexes on a pointy-top grid whose row 0 lies on
y = 0, so a handle is whole rows and straight at any density. Each hex carries a
colour and a depth. The held pose puts the grip on an anchor in eye space
(x right, y up, -z ahead), runs the handle along a direction, and turns the tool
about its handle so its working end points where it should. The hand is hex
prisms in metres, laid out in a frame built on the grip.

    python3 tools/gen_held_tools.py                 # write the mockup's data, the game's
                                                    # model file, the four tool icons and
                                                    # the hand's textures
    python3 tools/gen_held_tools.py --check         # fail if any of the three is stale
    <python with bpy> tools/gen_held_tools.py --render DIR   # Blender views of it

No third-party dependencies for the data; `--render` needs Blender's `bpy`.
"""

import json
import math
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
MOCKUP = os.path.join(ROOT, "docs", "mockups", "held-tools.html")
MODEL = os.path.join(ROOT, "assets", "models", "held_tools.ron")
ICONS = os.path.join(ROOT, "assets", "items", "tools")
# What the game draws: the approved grid and size. The mockup also offers the
# others, to compare.
GAME_DENSITY, GAME_SIZE = 4, 2
# The walking camera's vertical field of view (desktop.rs), degrees: the
# Blender first-person views use it so they show what the game shows.
GAME_FOV_DEG = 60.0
BEGIN, END = "/*HELD-DATA*/", "/*END-HELD-DATA*/"
S3 = math.sqrt(3.0)
DENSITIES = (1, 2, 4)
SIZES = (1, 2)

COL = {
    "wood": "#8a5a2b", "woodDark": "#72471f", "grip": "#5e3a18", "wrap": "#7a4d22",
    "iron": "#c9d3d6", "ironDark": "#7d8a8f", "edge": "#eef3f4",
    "cork": "#b9a27a", "corkDark": "#9c865e", "reel": "#9aa6ab", "red": "#e35d4a", "accent": "#e07b2a",
}
SKINS = ["#e3b089", "#c98f64", "#8f5d3d", "#5c3b27"]
SLEEVE, CUFF = "#4d6a8c", "#3a526e"


# ---- small vector helpers (tuples) ------------------------------------------
def add(a, b): return tuple(x + y for x, y in zip(a, b))
def sub(a, b): return tuple(x - y for x, y in zip(a, b))
def mul(a, k): return tuple(x * k for x in a)
def dot(a, b): return sum(x * y for x, y in zip(a, b))
def cross(a, b): return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])
def norm(a):
    n = math.sqrt(dot(a, a))
    return mul(a, 1.0 / n)


def mat_cols(c0, c1, c2):
    """A 3x3 matrix as rows, from three columns."""
    return [[c0[i], c1[i], c2[i]] for i in range(3)]


def mat_mul(a, b):
    return [[sum(a[i][k] * b[k][j] for k in range(3)) for j in range(3)] for i in range(3)]


def mat_t(a):
    return [[a[j][i] for j in range(3)] for i in range(3)]


def mat_vec(a, v):
    return tuple(sum(a[i][k] * v[k] for k in range(3)) for i in range(3))


def quat(m):
    """A unit quaternion (x, y, z, w) from a rotation matrix."""
    t = m[0][0] + m[1][1] + m[2][2]
    if t > 0:
        s = math.sqrt(t + 1.0) * 2
        w, x, y, z = 0.25 * s, (m[2][1] - m[1][2]) / s, (m[0][2] - m[2][0]) / s, (m[1][0] - m[0][1]) / s
    elif m[0][0] > m[1][1] and m[0][0] > m[2][2]:
        s = math.sqrt(1.0 + m[0][0] - m[1][1] - m[2][2]) * 2
        w, x, y, z = (m[2][1] - m[1][2]) / s, 0.25 * s, (m[0][1] + m[1][0]) / s, (m[0][2] + m[2][0]) / s
    elif m[1][1] > m[2][2]:
        s = math.sqrt(1.0 + m[1][1] - m[0][0] - m[2][2]) * 2
        w, x, y, z = (m[0][2] - m[2][0]) / s, (m[0][1] + m[1][0]) / s, 0.25 * s, (m[1][2] + m[2][1]) / s
    else:
        s = math.sqrt(1.0 + m[2][2] - m[0][0] - m[1][1]) * 2
        w, x, y, z = (m[1][0] - m[0][1]) / s, (m[0][2] + m[2][0]) / s, (m[1][2] + m[2][1]) / s, 0.25 * s
    return (x, y, z, w)


# ---- the shapes ---------------------------------------------------------------
def in_circle(x, y, cx, cy, r): return (x - cx) ** 2 + (y - cy) ** 2 <= r * r
def in_ellipse(x, y, cx, cy, rx, ry): return ((x - cx) / rx) ** 2 + ((y - cy) / ry) ** 2 <= 1
def clamp01(v): return max(0.0, min(1.0, v))


def rim(inside, x, y, w):
    """Near the edge of a region: some point `w` away is outside it."""
    return any(not inside(x + math.cos(k * math.pi / 4) * w, y + math.sin(k * math.pi / 4) * w) for k in range(8))


def round_depth(y, half, lo, hi):
    return lo + (hi - lo) * math.sqrt(clamp01(1 - (y / half) ** 2))


def handle(x, y, length, half, grip_len, r):
    if x < 0 or x > length or abs(y) > half:
        return None
    d = round_depth(y, half, 0.45, 0.95)
    if x < grip_len:
        return ("wrap" if (x % 0.9) < 0.2 else "grip", d + 0.08)
    # Grain on whole rows, so it runs straight along the handle.
    grain = abs(r) % 3 == 1 and math.fmod(math.floor(x * 1.7) * 7 + r * 3, 5) < 3
    return ("woodDark" if grain else "wood", d)


def pickaxe(x, y, r):
    def head(px, py): return in_circle(px, py, 14.5, 0, 4.7) and not in_circle(px, py, 13.4, 0, 4.6)
    if 17.3 <= x <= 18.7 and abs(y) <= 0.8:
        return ("ironDark", 1.15)
    if head(x, y):
        thin = 0.75 - 0.35 * clamp01((abs(y) - 2) / 2.6)
        if not in_circle(x, y, 14.5, 0, 4.45):
            return ("edge", thin * 0.8)
        if in_circle(x, y, 13.4, 0, 4.82):
            return ("ironDark", thin)
        return ("iron", thin)
    if -0.25 <= x < 0 and abs(y) <= 0.55:
        return ("grip", 1.0)
    return handle(x, y, 18, 0.45, 3, r)


# The spade, drawn from the owner's reference: a long straight shaft with a
# grip cap on its end, a socket running down into the blade, square
# shoulders, near-straight sides, and a rounded nose that comes to a point.
SPADE_TOP, SPADE_LEN, SPADE_HALF = 18.0, 6.4, 2.4
SPADE_SHOULDER = 0.5  # the share of the blade's length before the sides turn in


def spade_half_width(x):
    """The blade's half-width at x: full from the shoulders, then curving in
    to a point at the nose."""
    t = (x - SPADE_TOP) / SPADE_LEN
    if t < 0 or t > 1:
        return -1.0
    if t <= SPADE_SHOULDER:
        return SPADE_HALF
    u = (t - SPADE_SHOULDER) / (1 - SPADE_SHOULDER)
    # A round nose with a blunt point: fuller than a circle's quarter near the
    # sides, closing to a point only at the very end.
    return SPADE_HALF * max(0.0, 1 - u ** 2.0) ** 0.62


def shovel(x, y, r):
    def blade(px, py): return abs(py) <= spade_half_width(px)
    if blade(x, y):
        # The socket runs a third of the way down the blade as a raised spine.
        if abs(y) < 0.42 - 0.2 * (x - SPADE_TOP) / (SPADE_LEN * 0.55) and x < SPADE_TOP + SPADE_LEN * 0.55:
            return ("ironDark", 0.8)
        # The shoulders are folded over into a flat tread along the top.
        if x < SPADE_TOP + 0.4:
            return ("ironDark", 0.5)
        if rim(blade, x, y, 0.3) and x > SPADE_TOP + 0.4:
            return ("edge", 0.26)
        return ("iron", 0.36)
    # The socket where the shaft enters the blade, a little wider than it.
    if SPADE_TOP - 1.2 <= x < SPADE_TOP and abs(y) <= 0.62:
        return ("ironDark", 0.9)
    # A grip cap on the end of the shaft.
    if 0 <= x <= 2.6 and abs(y) <= 0.51:
        return ("accent" if x > 0.25 else "grip", round_depth(y, 0.51, 0.5, 1.0))
    return handle(x, y, SPADE_TOP - 1.2, 0.51, 0, r)


def axe(x, y, r):
    def top(px): return 4.3 + 0.6 * (1 - ((px - 17.6) / 2.8) ** 2)
    def blade(px, py): return 1.0 <= py <= top(px) and 16.7 - (py - 1) * 0.48 <= px <= 18.5 + (py - 1) * 0.5
    if blade(x, y):
        d = 0.85 - 0.5 * clamp01((y - 1) / 3.6)
        if y > top(x) - 0.4:
            return ("edge", 0.3)
        if rim(blade, x, y, 0.25):
            return ("ironDark", d)
        return ("iron", d)
    if 16.4 <= x <= 18.8 and -1.0 <= y <= 1.0:
        return ("ironDark", 1.15)
    if 16.7 <= x <= 18.5 and -1.8 <= y < -1.0:
        return ("ironDark", 0.9)
    return handle(x, y, 19.4, 0.45, 3, r)


def rod(x, y, r):
    if 17.7 <= x <= 18.3 and abs(y) <= 0.22:
        return ("red", 0.4)
    # The reel hangs under the seat.
    if in_circle(x, y, 1.9, -1.45, 1.0):
        if in_circle(x, y, 1.9, -1.45, 0.35):
            return ("ironDark", 1.1)
        return ("ironDark" if rim(lambda px, py: in_circle(px, py, 1.9, -1.45, 1.0), x, y, 0.2) else "reel", 0.9)
    if 1.7 <= x <= 2.1 and -0.8 <= y < -0.25:
        return ("ironDark", 0.6)
    # Line guides: small rings on stems under the blank.
    for gx in (7, 11, 14.5, 16.8):
        r2 = (x - gx) ** 2 + (y + 0.78) ** 2
        if 0.14 ** 2 <= r2 <= 0.34 ** 2:
            return ("ironDark", 0.3)
        # A stem a hex wide, or on alternate rows no hex lands on it and the
        # ring floats free of the rod.
        if abs(x - gx) <= 0.14 and -0.5 <= y <= -0.1:
            return ("ironDark", 0.3)
    if 1.2 <= x <= 2.6 and abs(y) <= 0.34:
        return ("ironDark", 0.62)
    if 0 <= x <= 3.8 and abs(y) <= 0.28:
        return ("corkDark" if (x % 0.6) < 0.12 else "cork", round_depth(y, 0.28, 0.3, 0.56))
    if 3.8 < x <= 4.1 and abs(y) <= 0.26:
        return ("ironDark", 0.5)
    half = 0.22 - 0.12 * clamp01(x / 18)
    if 4.1 < x <= 17.7 and abs(y) <= half:
        return ("grip", round_depth(y, half, 0.2, 0.44))
    return None


# ---- the mallet and the hammers (`hammers` design 0; M36's Hammer tab,
# version 20, ported shape for shape from docs/mockups/tool-motion.html). They
# are held in the axe's pose, so the hand closes on them where it closes on
# the axe: the striking face is +y, the axe's edge side, ahead at rest.
def knots(K, x):
    """Piecewise-linear through [x, value] knots."""
    if x <= K[0][0]:
        return K[0][1]
    for i in range(1, len(K)):
        if x <= K[i][0]:
            (x0, v0), (x1, v1) = K[i - 1], K[i]
            return v0 + (v1 - v0) * (x - x0) / (x1 - x0)
    return K[-1][1]


def hex_handle(x, y, r, K, length, grip_to):
    """A handle: its half-width from knots, rounded in depth, a grain on whole
    rows, a leather grip up to x = grip_to, or bare wood darkened at the butt."""
    if x < 0 or x > length:
        return None
    half = knots(K, x)
    if abs(y) > half:
        return None
    d = round_depth(y, half, 0.45, 0.95) * (half / 0.45)
    if grip_to and x < grip_to:
        return ("wrap" if math.fmod(x, 0.9) < 0.2 else "grip", d + 0.08)
    if x < 0.5:
        return ("grip", d)
    grain = abs(r) % 3 == 1 and math.fmod(math.floor(x * 1.7) * 7 + r * 3, 5) < 3
    return ("woodDark" if grain else "wood", d)


HX = 14.0
HAMMER_HALF = [[0, 0.5], [0.8, 0.56], [1.6, 0.5], [5, 0.48], [9.5, 0.37], [12.6, 0.47], [15, 0.47]]
HEAD_W = [[-2.9, 0.26], [-2.3, 0.5], [-1.15, 0.86], [-0.95, 0.97], [0.95, 0.97], [1.2, 0.76], [1.95, 0.72],
          [2.3, 0.95], [2.95, 0.9]]


def clawless(x, y, r):
    """The carpenter's hammer, claw-less: a round face, a necked cheek round
    the eye, a cross peen tapering to an edge."""
    dx = x - HX
    if -2.95 <= y <= 2.95:
        w = knots(HEAD_W, y)
        if abs(dx) <= w:
            if y > 2.62:
                return ("edge", round_depth(dx, w + 0.1, 0.85, 1.35))     # the face, worn bright
            if y < -2.62:
                return ("edge", 1.05)                                     # the peen's edge
            if y > 2.2:
                return ("ironDark" if abs(dx) > w - 0.22 else "iron", round_depth(dx, w + 0.1, 0.95, 1.45))
            if y > 0.95:
                return ("iron", 1.18)                                     # the neck
            if y < -0.95:
                return ("ironDark" if abs(dx) > w - 0.2 else "iron", 1.32 - 0.25 * clamp01((-y - 1) / 1.7))
            # The cheeks round the eye, a forged collar at each end.
            return ("ironDark" if abs(y) > 0.72 or abs(dx) > 0.78 else "iron", 1.55)
    return hex_handle(x, y, r, HAMMER_HALF, HX + 0.6, 3.4)


def stone_head(x, y, r):
    """The stone hammer: a shaped hammerstone lashed into the handle with
    cord, its face battered paler."""
    dx, dy = x - HX - 0.05, y - 0.15
    a = math.atan2(dy, dx)
    k = 1 + 0.07 * math.sin(3 * a + 0.4) + 0.05 * math.sin(5 * a + 1.7)
    rho = math.hypot(dx / (1.25 * k), dy / (2.55 * k))
    if abs(y) <= 0.62 and abs(dx) <= 1.42 and rho <= 1.12:
        lash = ((r + js_round(x * 4) * 2) % 4 + 4) % 4 < 2
        return ("cork" if lash else "corkDark", round_depth(dx, 1.5, 1.2, 2.0) + 0.14)
    if rho <= 1:
        hsh = math.sin(r * 12.9898 + js_round(x * 4) * 78.233) * 43758.5453
        n = hsh - math.floor(hsh)
        col = "ironDark" if n < 0.1 else "iron" if rho > 0.86 or n < 0.32 else "edge"
        return (col, 0.95 + 0.95 * math.sqrt(clamp01(1 - rho * rho)))
    if HX - 2.6 < x < HX - 1.1 and abs(y) <= 0.6:
        return ("corkDark" if ((r + js_round(x * 4)) % 3 + 3) % 3 == 0 else "cork", 1.1)
    return hex_handle(x, y, r, HAMMER_HALF, HX + 0.6, 0)


MX = 13.6
MALLET_HALF = [[0, 0.55], [0.8, 0.6], [1.6, 0.55], [6, 0.52], [10, 0.45], [12, 0.52], [14.6, 0.52]]


def mallet(x, y, r):
    """The mallet: a big squarish wooden head, chamfered on every edge, its
    grain along the head and its end grain on the two faces, on a thicker
    plain handle."""
    dx, dy = abs(x - MX), abs(y)
    if dx <= 1.8 and dy <= 2.65 and dx + dy <= 3.95:
        chamfer = max(0.0, dx - 1.35) * 2.4 + max(0.0, dy - 2.3) * 1.6
        d = 3.4 - chamfer
        if dy > 2.38:
            return ("grip" if ((js_round(x * 4) + r) & 3) == 0 else "wrap", d)   # end grain, its rings
        band = math.floor((x - MX + 1.8) * 2.2)
        return ("woodDark" if band % 3 == 1 or (band % 4 == 3 and (r & 1)) else "wood", d)
    return hex_handle(x, y, r, MALLET_HALF, MX + 0.6, 0)


def lin(c):
    c = c / 255.0
    return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4


def srgb8(l):
    return 255 * (l * 12.92 if l <= 0.0031308 else 1.055 * l ** (1 / 2.4) - 0.055)


# A head's grey (edge, iron, ironDark) tinted per tier in linear light, as the
# game's `tier_tint` (held.rs) tints a tool's head; bronze its own warm
# gold-orange, the worn face brighter (the mockup's, approved with it).
HEAD_GREYS = ["edge", "iron", "ironDark"]
STONE_TINT = (0.36, 0.33, 0.29)
BRONZE_GREYS = [(250, 214, 128), (214, 138, 46), (150, 84, 26)]


def tinted(name, tint):
    rgb = srgb_bytes(COL[name])
    if tint is None or name not in HEAD_GREYS:
        return rgb
    if tint == "bronze":
        return BRONZE_GREYS[HEAD_GREYS.index(name)]
    return tuple(max(0, min(255, js_round(srgb8(min(1.0, lin(c) * k))))) for c, k in zip(rgb, tint))


# The game's site tools, by their goods' codes: each its shape, its head's
# tint, and where its striking face is (tool units), which the stroke turns
# toward the crosshair.
HAMMERS = [
    {"id": "mallet", "shape": mallet, "tint": None, "face": (MX, 2.65)},
    {"id": "stone-hammer", "shape": stone_head, "tint": STONE_TINT, "face": (HX + 0.05, 2.7)},
    {"id": "bronze-hammer", "shape": clawless, "tint": "bronze", "face": (HX, 2.95)},
    {"id": "iron-hammer", "shape": clawless, "tint": (1.0, 1.0, 1.0), "face": (HX, 2.95)},
]


# Each tool: its shape, its length (grip to head along x), where the fist
# closes on it, and its held pose. `along` is the handle's direction from the
# grip in eye space and `length` its reach at 1x, metres. `work` is the working
# end, a direction in the tool's plane (tool space); the tool is turned about
# its handle so `work` points as nearly as it can at `toward` (eye space).
# Held as the owner's reference photo holds a pick: the handle nearly upright
# and a little away, gripped a third of the way up; the head pointing ahead;
# the back of the
# hand to the right and toward the eye, the fingers and thumb curled round on
# the left, the forearm up from the bottom right.
UPRIGHT = (-0.05, 1.0, -0.25)
FACE_EYE = (0.0, 0.0, 1.0)
# The head points AHEAD, away from the eye: the pick's forward tip and the
# axe's edge lead, and the head is seen end-on, not broadside. (Turning it to
# face the eye was a mistake the owner caught.)
AHEAD = (0.0, 0.0, -1.0)
BACK_RIGHT = norm((0.8, 0.1, 0.55))
def rod_along(elevation_deg):
    """The rod's direction: `elevation_deg` above level, its level part
    leaning left and away (-x, -z) two parts away to one left."""
    e = math.radians(elevation_deg)
    lean = norm((-1.0, 0.0, -2.0))
    return (lean[0] * math.cos(e), math.sin(e), lean[2] * math.cos(e))


TOOLS = [
    {"id": "pickaxe", "name": "Pickaxe", "note": "Stone, rock and ore", "shape": pickaxe, "len": 19.2, "fist": 5.0,
     "grip_r": 0.45, "along": UPRIGHT, "length": 0.365, "work": (0, -1, 0), "toward": AHEAD, "back": BACK_RIGHT},
    # Upright and gripped a quarter of the way up like the pickaxe and the
    # axe, but rolled a quarter turn about the handle so the spade's face is
    # toward the eye, as a spade is held to scoop (owner, 2026-11-17: "the
    # spade on the shovel needs to look like its scooping, so roll the shovel
    # by 90 degrees"). With its blade ahead it was seen edge on.
    {"id": "shovel", "name": "Shovel", "note": "Dirt, sand and snow", "shape": shovel, "len": 24.4, "fist": 5.0,
     "grip_r": 0.51, "along": UPRIGHT, "length": 0.4074, "work": (0, 1, 0), "toward": (-1.0, 0.0, 0.0), "back": BACK_RIGHT},
    # The blade ahead, its edge facing away.
    {"id": "axe", "name": "Axe", "note": "Wood", "shape": axe, "len": 19.4, "fist": 5.0,
     "grip_r": 0.45, "along": UPRIGHT, "length": 0.363, "work": (0, 1, 0), "toward": AHEAD, "back": BACK_RIGHT},
    {"id": "rod", "name": "Rod", "note": "Fishing", "shape": rod, "len": 18.3, "fist": 2.4,
     # Steeply up, 80 degrees above level, leaning a little left and away as
     # in the owner's photos; the reel hangs under the rod.
     "grip_r": 0.28, "along": rod_along(80.0), "length": 0.563, "work": (0, -1, 0), "toward": (0.0, -1.0, 0.0),
     "back": BACK_RIGHT},
]
# Where the FIST sits in eye space at each size, so a longer handle runs on
# past the hand rather than moving it.
FIST_AT = {1: (0.26, -0.22, -0.5), 2: (0.29, -0.30, -0.58)}
X0, X1, Y1 = -2.2, 25.0, 6.2


def pos(q, r, s):
    """A hex's centre in tool units, y up."""
    return (s * (q + r / 2.0), -s * r * S3 / 2.0)


def generate(tool, density):
    s = 1.0 / density
    out = []
    r_max = math.ceil(Y1 / (s * S3 / 2))
    for r in range(-r_max, r_max + 1):
        for q in range(math.floor(X0 / s - r / 2) - 1, math.ceil(X1 / s - r / 2) + 2):
            x, y = pos(q, r, s)
            h = tool["shape"](x, y, r)
            if h:
                out.append([q, r, h[0], round(h[1], 2)])
    return out


def pose(tool, size):
    """Rotation (tool to eye), scale (metres per tool unit) and grip."""
    b1 = norm(tool["along"])
    toward = tool["toward"]
    bw = norm(sub(toward, mul(b1, dot(toward, b1))))
    a1, aw = (1.0, 0.0, 0.0), tuple(float(v) for v in tool["work"])
    a = mat_cols(a1, aw, cross(a1, aw))
    b = mat_cols(b1, bw, cross(b1, bw))
    rot = mat_mul(b, mat_t(a))
    scale = tool["length"] * size / tool["len"]
    # The butt, from where the fist sits: back down the handle by the fist's
    # distance from the butt.
    grip = sub(FIST_AT[size], mul(b1, tool["fist"] * scale))
    return rot, scale, grip


# ---- the hand -----------------------------------------------------------------
# Posed from Blender's Rigify human metarig by tools/gen_held_hand.py, which
# closes the right hand round a handle of `handle_r` and writes its bones as
# hexagonal prisms in metres, in a frame on the handle: x along it toward the
# tool's head, f toward the elbow, k = x cross f.
HAND = json.load(open(os.path.join(ROOT, "tools", "held_hand.json"), encoding="utf-8"))
# The hand is turned about the handle until the back of it faces each tool's
# `back`, in eye space, and the forearm follows; or, for a tool held low and
# across the body (the shovel), until the forearm runs toward its `arm`, and
# the back of the hand follows.


def back_of_hand():
    """Which way the back of the rig's hand faces from the handle, in the
    hand's frame: out from the handle through the back-of-hand block."""
    palm = next(p for p in HAND["parts"] if "across" in p)
    b = palm["at"]
    return norm((0.0, b[1], b[2]))


def hand_parts(tool, size):
    """The hand's prisms in the tool's own units, for this tool and size. The
    hand is turned about the handle for an overhand grip and scaled so it
    closes round this tool's grip as it closed round the rig's handle."""
    rot, _, _ = pose(tool, size)
    x = (1.0, 0.0, 0.0)
    # The back of the hand's wanted direction, in tool space, square to the
    # handle.
    if "arm" in tool:
        want = mat_vec(mat_t(rot), norm(tool["arm"]))
        f = norm(sub(want, mul(x, dot(want, x))))
    else:
        want = mat_vec(mat_t(rot), tool["back"])
        B = norm(sub(want, mul(x, dot(want, x))))
        # Turn the hand's (f, k) about x so its back, (bf, bk) in that frame,
        # lands on B: f = cos(-beta) B + sin(-beta) (x cross B), beta its angle
        # from f.
        _, bf, bk = back_of_hand()
        beta = math.atan2(bk, bf)
        xb = cross(x, B)
        f = add(mul(B, math.cos(-beta)), mul(xb, math.sin(-beta)))
    k = cross(x, f)
    grip = (tool["fist"], 0.0, 0.0)
    # Rig metres to tool units: the rig's handle radius onto this tool's grip.
    unit = tool["grip_r"] / HAND["handle_r"]
    out = []
    for p in HAND["parts"]:
        a, at = p["axis"], p["at"]
        axis = norm(add(add(mul(x, a[0]), mul(f, a[1])), mul(k, a[2])))
        centre = add(grip, mul(add(add(mul(x, at[0]), mul(f, at[1])), mul(k, at[2])), unit))
        part = {"axis": [round(v, 4) for v in axis], "at": [round(v, 4) for v in centre],
                "r": round(p["r"] * unit, 4), "len": round(p["len"] * unit, 4), "c": p["c"]}
        if "across" in p:
            c = p["across"]
            part["across"] = [round(v, 4) for v in norm(add(add(mul(x, c[0]), mul(f, c[1])), mul(k, c[2])))]
            part["w"] = round(p["w"] * unit, 4)
        out.append(part)
    return out


def data():
    tools = []
    for t in TOOLS:
        poses = {}
        for size in SIZES:
            rot, scale, grip = pose(t, size)
            poses[str(size)] = {"q": [round(v, 6) for v in quat(rot)], "scale": round(scale, 6), "grip": list(grip),
                                "hand": hand_parts(t, size)}
        tools.append({"id": t["id"], "name": t["name"], "note": t["note"], "len": t["len"],
                      "hexes": {str(d): generate(t, d) for d in DENSITIES}, "poses": poses})
    return {"colours": COL, "skins": SKINS, "sleeve": SLEEVE, "cuff": CUFF, "tools": tools}


def srgb_bytes(hex_colour, k=1.0):
    return tuple(min(255, int(round(int(hex_colour[i:i + 2], 16) * k))) for i in (1, 3, 5))


def fmt(v):
    return "(" + ", ".join(f"{x:.6g}" for x in v) + ")"


# ---- the proposed hand (hand-model, Tools in Hand v8 to v13) ----------------
# The game's bones above, in each tool's units, are what the model file
# carries: `pbd_core::hand::build` ports the mockup's `proposedHandGeometry`
# (docs/mockups/tool-motion.html: the traced palm, the chamfered blocks, the
# thumb in two equal segments, the palm and back sides, the islands, the
# baked AO and the grip turn) and builds the hand from them in the game, the
# sleeve as long as `held.ron` says. The look's numbers are the mockup's
# `HAND_SHAPE` and `HAND_LOOK`; the textures are its `handTextures`,
# `palmTexture` and `foldTexture`, pixel for pixel.
HAND_TEX = os.path.join(ROOT, "assets", "textures", "hand")
HAND_SKIN = (227, 176, 137)         # the "Game" swatch
HAND_CLOTH = (77, 106, 140)
HAND_CUFF = (58, 82, 110)
HAND_SHAPE = {"thumb_len": 0.72, "thumb_sink": 0.4, "grip_turn_deg": 45.0}
BACK_K = (0.86, 0.82, 0.80)         # the back of the hand: the skin darker and browner
PALM_MIX, PALM_TO = 0.45, (252, 214, 204)
HAND_AO = 0.6
TIP_FLUSH, TIP_TO = 0.22, (226, 140, 128)


def back_tone(): return tuple(c * k for c, k in zip(HAND_SKIN, BACK_K))
def palm_tone(): return tuple(c + (t - c) * PALM_MIX for c, t in zip(HAND_SKIN, PALM_TO))


def hand_look_ron():
    """The hand's look as the model file carries it (`pbd_core::hand::Look`)."""
    return [f"    hand: (thumb_len: {HAND_SHAPE['thumb_len']}, thumb_sink: {HAND_SHAPE['thumb_sink']},"
            f" grip_turn_deg: {HAND_SHAPE['grip_turn_deg']}, ao: {HAND_AO}, tip_flush: {TIP_FLUSH},"
            f" tip_to: {fmt(TIP_TO)}, skin: {fmt(HAND_SKIN)}),"]


def bones_ron(t):
    """A tool's 19 hand bones in its units, as the mockup's HELD data holds
    them: the back, four fingers of three segments, the thumb's three, the
    wrist, the cuff and the sleeve."""
    out = []
    for p in hand_parts(t, GAME_SIZE):
        width = f"Some({p['w']:.6g})" if "w" in p else "None"
        across = f"Some({fmt(p['across'])})" if "across" in p else "None"
        out.append(f"                (at: {fmt(p['at'])}, axis: {fmt(p['axis'])}, radius: {p['r']:.6g},"
                   f" length: {p['len']:.6g}, width: {width}, across: {across}),")
    return out


def lcg(seed):
    """The mockup's `rng`: a 32-bit LCG, 0..1."""
    state = [seed & 0xFFFFFFFF]

    def r():
        state[0] = (state[0] * 1664525 + 1013904223) & 0xFFFFFFFF
        return state[0] / 4294967296.0
    return r


def js_round(v): return int(math.floor(v + 0.5))
def byte(v): return max(0, min(255, js_round(v)))
def tone(c, k): return tuple(x * k for x in c)


def hand_textures():
    """The hand's textures as the mockup draws them: rows of (r, g, b)
    bytes, straight sRGB, keyed by name. `handTextures` (16 px: the skin and
    the nails on the back's tone, the cloth, the cuff; one generator through
    all four, in its order), `palmTexture` (32 px, the palm's island: the
    thumb's side on the left, the wrist at the bottom) and `foldTexture`
    (16 px, a fold at each end of a segment)."""
    r = lcg(91)
    skin, cloth, cuff = back_tone(), HAND_CLOTH, HAND_CUFF

    def img(pick):
        return [[tuple(byte(v) for v in pick(X, Y)) for X in range(16)] for Y in range(16)]

    def skin_px(X, Y):
        u = r()
        if u < 0.07:
            return (skin[0] * 1.0, skin[1] * 0.95, skin[2] * 0.93)
        if u < 0.13:
            return tone(skin, 1.03)
        if u < 0.19:
            return tone(skin, 0.975)
        return skin
    nail_c = tuple(skin[i] * 0.55 + (240, 214, 200)[i] * 0.45 for i in range(3))

    def nail_px(X, Y):
        if Y < 3:
            return tone(nail_c, 1.07)
        return tone(nail_c, 0.97) if r() < 0.15 else nail_c

    def cloth_px(X, Y):
        w = ((X >> 1) + (Y >> 1)) & 1
        return tone(cloth, 0.88) if r() < 0.05 else tone(cloth, 1.03 if w else 0.96)

    def cuff_px(X, Y):
        if (Y == 3 or Y == 12) and X % 3 != 2:
            return tone(cuff, 1.32)
        return tone(cuff, 0.95) if r() < 0.1 else cuff
    out = {"skin": img(skin_px), "nail": img(nail_px), "cloth": img(cloth_px), "cuff": img(cuff_px)}
    out["palm"] = palm_texture()
    out["fold"] = fold_texture()
    return out


def palm_texture():
    """The palm (hand-model 5.1): 32 x 32, its mottle, then the heart, head
    and life lines and the folds at the fingers' base."""
    r, palm, n = lcg(173), palm_tone(), 32
    rows = []
    for Y in range(n):
        row = []
        for X in range(n):
            u = r()
            row.append((palm[0], palm[1] * 0.96, palm[2] * 0.95) if u < 0.07 else tone(palm, 1.02) if u < 0.14 else palm)
        rows.append(row)

    def line(pts, k):
        for q in range(len(pts) - 1):
            (x0, y0), (x1, y1) = pts[q], pts[q + 1]
            m = max(abs(x1 - x0), abs(y1 - y0))
            for t in range(m + 1):
                rows[js_round(y0 + (y1 - y0) * t / m)][js_round(x0 + (x1 - x0) * t / m)] = tone(palm, k)
    line([(31, 9), (24, 9), (17, 8), (12, 6), (9, 4)], 0.8)        # the heart line
    line([(3, 12), (10, 13), (18, 15), (26, 18)], 0.8)             # the head line
    line([(3, 11), (6, 15), (8, 20), (9, 25), (9, 31)], 0.8)       # the life line, round the thumb
    for X in range(6, n, 7):
        line([(X, 1), (X + 4, 1)], 0.86)                           # the folds at the fingers' base
    return [[tuple(byte(v) for v in px) for px in row] for row in rows]


def fold_texture():
    """The inside of a finger, the thumb or the wrist: 16 x 16, a fold row
    near each end."""
    r, palm = lcg(211), palm_tone()
    rows = []
    for Y in range(16):
        row = []
        for X in range(16):
            fold = (Y == 1 or Y == 14) and 2 < X < 13
            row.append(tone(palm, 0.82) if fold else tone(palm, 0.975) if r() < 0.1 else palm)
        rows.append(row)
    return [[tuple(byte(v) for v in px) for px in row] for row in rows]


def png_rgb(rows):
    import struct
    import zlib
    h, w = len(rows), len(rows[0])
    raw = b"".join(b"\x00" + b"".join(bytes(px) for px in row) for row in rows)

    def chunk(kind, data):
        body = kind + data
        return struct.pack(">I", len(data)) + body + struct.pack(">I", zlib.crc32(body) & 0xFFFFFFFF)
    header = struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header)
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def model_ron():
    """The game's model file (`assets/models/held_tools.ron`): each tool's
    hexes at the game's density and its held pose at the game's size, and the
    hand's bones placed on it, in the tool's units; the hand's look once
    (hand-model)."""
    out = ["// Generated by tools/gen_held_tools.py from the approved Hex Tool Bench",
           "// mockup; do not edit. openspec/changes/hex-held-tools/design.md says what",
           "// each field is. Tool units: x along the handle from the butt, y up the",
           "// drawing, z out of it. Eye space: metres, x right, y up, -z ahead.",
           "(", f"    spacing: {1.0 / GAME_DENSITY},"] + hand_look_ron() + ["    tools: ["]
    for t in TOOLS:
        rot, scale, butt = pose(t, GAME_SIZE)
        tip = add(butt, mul(mat_vec(rot, (t["len"], 0.0, 0.0)), scale))
        out += ["        (", f'            tool: "{t["id"]}",', f"            butt: {fmt(butt)},",
                f"            rotation: {fmt(quat(rot))},", f"            scale: {scale:.6g},",
                f"            fist: {fmt(FIST_AT[GAME_SIZE])},", f"            tip: {fmt(tip)},",
                "            hexes: ["]
        for q, r, c, d in generate(t, GAME_DENSITY):
            out.append(f"                ({q}, {r}, {fmt(srgb_bytes(COL[c]))}, {d:.6g}),")
        out += ["            ],", "            bones: ["]
        out += bones_ron(t)
        out += ["            ],", "        ),"]
    # The site's tools, held in the axe's pose and hand (`hammers` design 0).
    axe = next(t for t in TOOLS if t["id"] == "axe")
    rot, scale, butt = pose(axe, GAME_SIZE)
    tip = add(butt, mul(mat_vec(rot, (axe["len"], 0.0, 0.0)), scale))
    for h in HAMMERS:
        out += ["        (", f'            tool: "{h["id"]}",', f"            butt: {fmt(butt)},",
                f"            rotation: {fmt(quat(rot))},", f"            scale: {scale:.6g},",
                f"            fist: {fmt(FIST_AT[GAME_SIZE])},", f"            tip: {fmt(tip)},",
                f"            face: Some({fmt(h['face'])}),", "            hexes: ["]
        for q, r, c, d in generate(dict(axe, shape=h["shape"]), GAME_DENSITY):
            out.append(f"                ({q}, {r}, {fmt(tinted(c, h['tint']))}, {d:.6g}),")
        out += ["            ],", "            bones: ["]
        out += bones_ron(axe)
        out += ["            ],", "        ),"]
    out += ["    ],", ")", ""]
    return "\n".join(out)


def icon(tool):
    """A tool's 16 px slot icon, drawn from its hexes: flat, the handle on the
    diagonal from bottom left to top right, scaled to fit. A pixel takes the
    colour of the hex under its centre, or, for thin parts, under one of four
    points a fifth of a pixel out; nothing there, transparent."""
    s = 1.0 / GAME_DENSITY
    cells = {(q, r): c for q, r, c, _ in generate(tool, GAME_DENSITY)}
    along = (1 / 2 ** 0.5, -1 / 2 ** 0.5)       # image: right and up
    up = (-1 / 2 ** 0.5, -1 / 2 ** 0.5)         # the drawing's +y: up and left
    pts = [pos(q, r, s) for q, r in cells]
    img = [(x * along[0] + y * up[0], x * along[1] + y * up[1]) for x, y in pts]
    lo = (min(p[0] for p in img), min(p[1] for p in img))
    hi = (max(p[0] for p in img), max(p[1] for p in img))
    k = 15.0 / max(hi[0] - lo[0], hi[1] - lo[1])
    mid = ((lo[0] + hi[0]) / 2, (lo[1] + hi[1]) / 2)

    def hex_at(u, v):
        # Image to tool: inverse of the rotation above, which is orthonormal.
        du, dv = (u - 8.0) / k + mid[0], (v - 8.0) / k + mid[1]
        x = du * along[0] + dv * along[1]
        y = du * up[0] + dv * up[1]
        # The nearest hex: axial rounding.
        rq = y / (-s * S3 / 2)
        qq = x / s - rq / 2
        cx, cz = round(qq), round(rq)
        cy = round(-qq - rq)
        if abs(cx - qq) > abs(cy + qq + rq) and abs(cx - qq) > abs(cz - rq):
            cx = -cy - cz
        elif abs(cz - rq) > abs(cy + qq + rq):
            cz = -cx - cy
        return cells.get((cx, cz))

    keys = sorted(COL)
    chars = {c: chr(ord("a") + i) for i, c in enumerate(keys)}
    rows = []
    for py in range(16):
        row = ""
        for px in range(16):
            hit = None
            for du, dv in ((0, 0), (0.2, 0), (-0.2, 0), (0, 0.2), (0, -0.2)):
                hit = hex_at(px + 0.5 + du, py + 0.5 + dv)
                if hit:
                    break
            row += chars[hit] if hit else "."
        rows.append(row)
    return rows, {chars[c]: COL[c] for c in keys}


def write_outputs(check):
    """The game's model file and the four tool icons, or check them."""
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    from gen_item_icons import png
    want = {MODEL: model_ron().encode("utf-8")}
    for t in TOOLS:
        want[os.path.join(ICONS, f"{t['id']}.png")] = png(*icon(t))
    for name, rows in hand_textures().items():
        want[os.path.join(HAND_TEX, f"{name}.png")] = png_rgb(rows)
    stale = []
    for path, data in want.items():
        if check:
            if not os.path.exists(path) or open(path, "rb").read() != data:
                stale.append(os.path.relpath(path, ROOT))
        else:
            os.makedirs(os.path.dirname(path), exist_ok=True)
            with open(path, "wb") as f:
                f.write(data)
    if stale:
        sys.exit("stale (run tools/gen_held_tools.py): " + ", ".join(stale))
    print(("checked " if check else "wrote ") + "the held-tool model file, the four tool icons and the hand's textures")


def write_mockup(check):
    with open(MOCKUP, encoding="utf-8") as f:
        page = f.read()
    a, b = page.index(BEGIN) + len(BEGIN), page.index(END)
    blob = json.dumps(data(), separators=(",", ":"))
    fresh = page[:a] + blob + page[b:]
    if check:
        if fresh != page:
            sys.exit("the mockup's held-tool data is stale: run tools/gen_held_tools.py")
        print("held-tool data is current")
        return
    with open(MOCKUP, "w", encoding="utf-8") as f:
        f.write(fresh)
    print(f"wrote {len(blob)} bytes of held-tool data into {os.path.relpath(MOCKUP, ROOT)}")


# ---- Blender -------------------------------------------------------------------
NEIGHBOUR = [(1, -1), (0, -1), (-1, 0), (-1, 1), (0, 1), (1, 0)]  # edge k faces 60 + 60k degrees, y up


def hex_mesh(hexes, s):
    """Vertices and faces (with a colour role each) of a tool's hexes."""
    R = s / S3
    cells = {(q, r): (c, d) for q, r, c, d in hexes}
    verts, faces = [], []

    def face(points, role):
        base = len(verts)
        verts.extend(points)
        faces.append((list(range(base, base + len(points))), role))

    for (q, r), (c, d) in cells.items():
        cx, cy = pos(q, r, s)
        half = d / 2
        corner = [(cx + math.cos(math.radians(30 + 60 * k)) * R, cy + math.sin(math.radians(30 + 60 * k)) * R) for k in range(6)]
        face([(x, y, half) for x, y in corner], c)
        face([(x, y, -half) for x, y in reversed(corner)], c)
        for k in range(6):
            nb = cells.get((q + NEIGHBOUR[k][0], r + NEIGHBOUR[k][1]))
            n_half = nb[1] / 2 if nb else -1
            if n_half >= half:
                continue
            (ax, ay), (bx, by) = corner[k], corner[(k + 1) % 6]
            spans = [(-half, half)] if n_half < 0 else [(n_half, half), (-half, -n_half)]
            for z0, z1 in spans:
                face([(ax, ay, z0), (bx, by, z0), (bx, by, z1), (ax, ay, z1)], c)
    return verts, faces


def render(out_dir):
    import bpy
    from mathutils import Matrix, Quaternion, Vector

    os.makedirs(out_dir, exist_ok=True)
    blob = data()
    skin = SKINS[0]
    roles = dict(COL, skin=skin, knuckle="#c4916d", cuff=CUFF, sleeve=SLEEVE)

    def srgb(h):
        v = [int(h[i:i + 2], 16) / 255 for i in (1, 3, 5)]
        return [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in v] + [1.0]

    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 24
    scene.cycles.use_denoising = False
    scene.render.film_transparent = False
    world = bpy.data.worlds.new("sky")
    world.use_nodes = True
    world.node_tree.nodes["Background"].inputs[0].default_value = (0.42, 0.55, 0.70, 1)
    world.node_tree.nodes["Background"].inputs[1].default_value = 0.8
    scene.world = world
    scene.view_settings.view_transform = "Standard"

    mats = {}

    def mat(role):
        if role not in mats:
            m = bpy.data.materials.new(role)
            m.use_nodes = True
            bsdf = m.node_tree.nodes["Principled BSDF"]
            bsdf.inputs["Base Color"].default_value = srgb(roles[role])
            bsdf.inputs["Roughness"].default_value = 0.8
            mats[role] = m
        return mats[role]

    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 3.2
    sun.rotation_euler = (math.radians(-55), math.radians(25), 0)  # from above, a little behind
    scene.collection.objects.link(sun)

    ground = bpy.data.meshes.new("ground")
    ground.from_pydata([(-200, -1.7, 200), (200, -1.7, 200), (200, -1.7, -200), (-200, -1.7, -200)], [], [(0, 1, 2, 3)])
    g = bpy.data.objects.new("ground", ground)
    gm = bpy.data.materials.new("grass")
    gm.use_nodes = True
    gm.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = srgb("#4a6f31")
    ground.materials.append(gm)
    scene.collection.objects.link(g)

    def make_object(name, verts, faces):
        me = bpy.data.meshes.new(name)
        me.from_pydata(verts, [], [f for f, _ in faces])
        order = sorted({role for _, role in faces})
        for role in order:
            me.materials.append(mat(role))
        for poly, (_, role) in zip(me.polygons, faces):
            poly.material_index = order.index(role)
        me.validate()
        ob = bpy.data.objects.new(name, me)
        scene.collection.objects.link(ob)
        return ob

    def prism(p):
        axis = Vector(p["axis"]).normalized()
        u = Vector(p.get("across") or axis.orthogonal()).normalized()
        v_ = axis.cross(u)
        w = p.get("w", p["r"])
        verts, faces = [], []
        for zi, z in enumerate((-p["len"] / 2, p["len"] / 2)):
            for k in range(6):
                a = math.radians(60 * k)
                v = u * (math.cos(a) * w) + v_ * (math.sin(a) * p["r"]) + axis * z + Vector(p["at"])
                verts.append(tuple(v))
        faces.append((list(range(0, 6))[::-1], p["c"]))
        faces.append((list(range(6, 12)), p["c"]))
        for k in range(6):
            k1 = (k + 1) % 6
            faces.append(([k, k1, 6 + k1, 6 + k], p["c"]))
        return verts, faces

    def held(tool, size, density=4):
        t = next(x for x in blob["tools"] if x["id"] == tool)
        pz = t["poses"][str(size)]
        verts, faces = hex_mesh(t["hexes"][str(density)], 1.0 / density)
        for p in pz["hand"]:
            v, f = prism(p)
            base = len(verts)
            verts += v
            faces += [([i + base for i in idx], role) for idx, role in f]
        ob = make_object(tool, verts, faces)
        x, y, z, w = pz["q"]
        ob.rotation_mode = "QUATERNION"
        ob.rotation_quaternion = Quaternion((w, x, y, z))
        ob.scale = (pz["scale"],) * 3
        ob.location = pz["grip"]
        return ob, t, pz

    cam = bpy.data.objects.new("eye", bpy.data.cameras.new("eye"))
    cam.data.sensor_fit = "VERTICAL"
    cam.data.angle_y = math.radians(GAME_FOV_DEG)
    cam.data.clip_start = 0.01
    scene.collection.objects.link(cam)
    scene.camera = cam

    def shoot(path, w=960, h=600):
        scene.render.resolution_x, scene.render.resolution_y = w, h
        scene.render.filepath = path
        bpy.ops.render.render(write_still=True)
        print("rendered", os.path.relpath(path, ROOT) if path.startswith(ROOT) else path)

    def look(at, eye):
        cam.location = eye
        direction = Vector(at) - Vector(eye)
        cam.rotation_mode = "QUATERNION"
        cam.rotation_quaternion = direction.to_track_quat("-Z", "Y")

    for t in blob["tools"]:
        ob, _, pz = held(t["id"], 2)
        # First person: the eye at the origin, looking down -z.
        cam.location = (0, 0, 0)
        cam.rotation_mode = "QUATERNION"
        cam.rotation_quaternion = Quaternion()
        shoot(os.path.join(out_dir, f"fp-{t['id']}.png"))
        if t["id"] == "pickaxe":
            # Round the hand: the fist's centre in eye space, from four sides.
            fist = Vector(pz["grip"]) + (ob.rotation_quaternion @ (Vector((next(x for x in TOOLS if x["id"] == "pickaxe")["fist"], 0, 0)) * pz["scale"]))
            for name, off in {"front": (0, 0, 0.5), "right": (0.5, 0.03, 0), "top": (0, 0.5, 0.03),
                              "left": (-0.46, 0.08, -0.12), "three-quarter": (0.3, 0.25, 0.3)}.items():
                look(fist, tuple(Vector(fist) + Vector(off)))
                cam.data.angle_y = math.radians(40)
                shoot(os.path.join(out_dir, f"hand-{name}.png"), 600, 600)
            cam.data.angle_y = math.radians(GAME_FOV_DEG)
        bpy.data.objects.remove(ob)


if __name__ == "__main__":
    if "--render" in sys.argv:
        render(os.path.abspath(sys.argv[sys.argv.index("--render") + 1]))
    else:
        write_mockup("--check" in sys.argv)
        write_outputs("--check" in sys.argv)
