"""Draws the Seaglass icon: a tumbled piece of glass with a prompt cut into it.

    python3 -I packaging/logo/build.py          writes the SVG files beside this one, and with VectorCraft
                                                the pictures of every size

Its rules: a tile of 1024 with corners of 232, lit from above;
one pale object lit from the top left; a second layer cut into it with a thin edge of shadow; a flatter and larger
drawing for 16 to 24 px; no blur, no glow, no shadow under the object.
"""
import math
import shutil
import struct
import subprocess
from pathlib import Path

HERE = Path(__file__).parent

TILE = ("#17407F", "#0A1B41")
RIM = "#5B8FC9"  # the glass's own edge, seen where the light doesn't reach
PALE = ((0, "#FDFFFE"), (0.5, "#D9ECF8"), (1, "#8FB8E2"))
WALL = "#1D4C93"  # the wall of what is cut into the glass
DEEP = ((0, "#93E4EE"), (0.5, "#4DB6DF"), (1, "#2273C4"))
AMBER = ((0, "#FFD48A"), (0.45, "#FFB52E"), (1, "#F28A1B"))
AMBER_WALL = "#A9580F"
CAUGHT = "#FFE2AE"  # the cursor's light, where the far side of the glass catches it

# How a round piece is worn: a swell on two sides and one on three.
WORN = {"h2": 0.055, "p2": 0.5, "h3": 0.075, "p3": 2.2}

GLASS = (512, 512, 360)
PROMPT = ((362, 354), (540, 516), (362, 678))
STROKE = 100
CURSOR = (574, 638, 200, 90, 24)
EDGE = (15, 21)  # how much of the glass's thickness is seen, to the right and below
LIGHT = (100, 84, 74)  # how far the shade is moved up and left, and how much larger it is

GLASS_SMALL = (512, 512, 440)
PROMPT_SMALL = ((306, 320), (506, 510), (306, 700))
STROKE_SMALL = 136
CURSOR_SMALL = (552, 636, 300, 142, 26)


def worn(cx, cy, r, n=14):
    """The outline of a tumbled piece of glass."""
    h2, p2, h3, p3 = WORN["h2"], WORN["p2"], WORN["h3"], WORN["p3"]

    def at(t):
        q = r * (1 + h2 * math.cos(2 * t - p2) + h3 * math.cos(3 * t - p3))
        d = r * (-2 * h2 * math.sin(2 * t - p2) - 3 * h3 * math.sin(3 * t - p3))
        c, s = math.cos(t), math.sin(t)
        return (cx + q * c, cy + q * s), (d * c - q * s, d * s + q * c)

    step = 2 * math.pi / n
    k = step / 3
    (x, y), v = at(0)
    out = f"M{x:.1f} {y:.1f}"
    for i in range(1, n + 1):
        (x2, y2), v2 = at(i * step)
        out += (
            f"C{x + v[0] * k:.1f} {y + v[1] * k:.1f} {x2 - v2[0] * k:.1f} {y2 - v2[1] * k:.1f} {x2:.1f} {y2:.1f}"
        )
        x, y, v = x2, y2, v2
    return out + "Z"


def prompt(points, stroke):
    """The outline of a prompt with round ends and a round tip."""
    (ax, ay), (bx, by), (cx, cy) = points
    h = stroke / 2

    def side(x1, y1, x2, y2):
        length = math.hypot(x2 - x1, y2 - y1)
        return (y2 - y1) / length * h, -(x2 - x1) / length * h

    n1, n2 = side(ax, ay, bx, by), side(bx, by, cx, cy)
    # Where the two inner sides meet.
    along = math.atan2(by - ay, bx - ax)
    inner = bx - h / math.sin(abs(along))
    return (
        f"M{ax + n1[0]:.1f} {ay + n1[1]:.1f}L{bx + n1[0]:.1f} {by + n1[1]:.1f}"
        f"A{h:g} {h:g} 0 0 1 {bx + n2[0]:.1f} {by + n2[1]:.1f}L{cx + n2[0]:.1f} {cy + n2[1]:.1f}"
        f"A{h:g} {h:g} 0 0 1 {cx - n2[0]:.1f} {cy - n2[1]:.1f}L{inner:.1f} {by:.1f}"
        f"L{ax - n1[0]:.1f} {ay - n1[1]:.1f}A{h:g} {h:g} 0 0 1 {ax + n1[0]:.1f} {ay + n1[1]:.1f}Z"
    )


def box(x, y, w, h, r):
    """A rounded box as an outline, so that it can be cut out."""
    return (
        f"M{x + r} {y}H{x + w - r}A{r} {r} 0 0 1 {x + w} {y + r}V{y + h - r}A{r} {r} 0 0 1 {x + w - r} {y + h}"
        f"H{x + r}A{r} {r} 0 0 1 {x} {y + h - r}V{y + r}A{r} {r} 0 0 1 {x + r} {y}Z"
    )


def shade(name, stops, x1, y1, x2, y2):
    marks = "".join(f'<stop offset="{at}" stop-color="{colour}"/>' for at, colour in stops)
    place = f'gradientUnits="userSpaceOnUse" x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}"'
    return f'<linearGradient id="{name}" {place}>{marks}</linearGradient>'


def write(name, title, body, defs=""):
    text = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">\n'
    text += f"  <title>{title}</title>\n"
    text += f"  <defs>{defs}</defs>\n" if defs else ""
    (HERE / f"{name}.svg").write_text(f"{text}  {body}\n</svg>\n", encoding="utf-8")


def caught(reach):
    """The cursor's light in the far edge of the glass, drawn with an edge of its own and not as a haze."""
    x, y, r = GLASS
    dx, dy, grown = reach
    return (
        f'<mask id="far" maskUnits="userSpaceOnUse" x="0" y="0" width="1024" height="1024"><path d="M0 0H1024V1024H0Z" fill="#fff"/>'
        f'<path d="{worn(x - dx, y - dy, r + grown)}"/></mask>'
        f'<path mask="url(#far)" fill="{CAUGHT}" d="{worn(x, y, r)}"/>'
    )


def full(name="seaglass", light=LIGHT):
    x, y, r = GLASS
    piece, cut = worn(x, y, r), prompt(PROMPT, STROKE)
    cx, cy, cw, ch, cr = CURSOR
    defs = (
        shade("tile", ((0, TILE[0]), (1, TILE[1])), 0, 0, 0, 1024)
        + shade("glass", PALE, 280, 170, 750, 850)
        + shade("deep", DEEP, 320, 300, 570, 720)
        + shade("lit", AMBER, cx + 20, cy, cx + cw - 20, cy + ch)
        + f'<clipPath id="in"><path d="{piece}"/></clipPath><clipPath id="cut"><path d="{cut}"/></clipPath>'
    )
    write(
        name,
        "Seaglass",
        '<rect width="1024" height="1024" rx="232" fill="url(#tile)"/>'
        f'<path d="{piece}" fill="{RIM}"/>'
        f'{caught(light)}<g clip-path="url(#in)"><path d="{worn(x - EDGE[0], y - EDGE[1], r)}" fill="url(#glass)"/></g>'
        f'<path d="{cut}" fill="{WALL}"/>'
        f'<g clip-path="url(#cut)"><path d="{cut}" fill="url(#deep)" transform="translate(9 15)"/></g>'
        f'<path d="{box(cx, cy, cw, ch, cr)}" fill="{AMBER_WALL}"/>'
        f'<path d="{box(cx + 5, cy + 10, cw - 5, ch - 10, cr - 3)}" fill="url(#lit)"/>',
        defs,
    )


def small(name="seaglass-small"):
    middle = "#" + "".join(f"{(int(TILE[0][i:i + 2], 16) + int(TILE[1][i:i + 2], 16)) // 2:02X}" for i in (1, 3, 5))
    write(
        name,
        "Seaglass, for 16 to 24 px",
        f'<rect width="1024" height="1024" rx="232" fill="{middle}"/><path d="{worn(*GLASS_SMALL)}" fill="{PALE[1][1]}"/>'
        f'<path d="{prompt(PROMPT_SMALL, STROKE_SMALL)}" fill="{DEEP[2][1]}"/><path d="{box(*CURSOR_SMALL)}" fill="#FFA51F"/>',
    )


def plain(name, colour, title, tiny=False):
    """One colour: the prompt and the cursor are holes in the glass."""
    if tiny:
        piece, cut, bar = worn(512, 512, 470), prompt(PROMPT_SMALL, STROKE_SMALL), box(*CURSOR_SMALL)
    else:
        piece, cut, bar = worn(512, 512, 440), prompt(((322, 316), (540, 514), (322, 712)), 108), box(580, 662, 246, 104, 26)
    write(name, title, f'<path fill="{colour}" fill-rule="evenodd" d="{piece}{cut}{bar}"/>')


def for_windows():
    """All sizes in the one file that Windows wants."""
    pictures = [(size, (HERE / f"seaglass-{size}.png").read_bytes()) for size in (16, 24, 32, 48, 64, 256)]
    at = 6 + 16 * len(pictures)
    head, body = struct.pack("<HHH", 0, 1, len(pictures)), b""
    for size, picture in pictures:
        head += struct.pack("<BBBBHHII", size % 256, size % 256, 0, 0, 1, 32, len(picture), at + len(body))
        body += picture
    (HERE.parent / "windows/seaglass.ico").write_bytes(head + body)


if __name__ == "__main__":
    full()
    small()
    plain("seaglass-dark", "#0E2A57", "Seaglass, one colour")
    plain("seaglass-white", "#FFFFFF", "Seaglass, one colour, for dark grounds")
    plain("seaglass-black-small", "#000000", "Seaglass, one colour, for 16 to 24 px", True)
    if vectorcraft := shutil.which("vectorcraft-cli"):
        for size in (16, 22, 24, 32, 48, 64, 72, 96, 128, 192, 256, 512):
            drawing = HERE / ("seaglass-small.svg" if size < 32 else "seaglass.svg")
            picture = HERE / f"seaglass-{size}.png"
            subprocess.run([vectorcraft, "convert", drawing, picture, "--width", str(size), "--background", "transparent"], check=True)
    for_windows()
