"""Makes the pictures of the AIs that the sidebar shows, with VectorCraft.

    python3 -I packaging/assistants/build.py          writes app/assistants/*.png

Each file is named after the command that starts the program. The drawings are from Lobe Icons 1.107.0
(@lobehub/icons-static-svg), whose licence is beside this file. The marks belong to those who make the programs.
Qt can't draw the masks and blurs in some of them, so they become pictures here, large enough for any screen.
Each has a grey one beside it, NAME-night-rests.png and NAME-day-rests.png, for while the AI rests. That needs Pillow.
"""
import subprocess
import tempfile
from pathlib import Path

from PIL import Image

HERE = Path(__file__).parent
OUT = HERE.parent.parent / "app/assistants"
SIZE = 96
# Marks of one colour are light by night and dark by day. The others are the same twice.
INKS = {"-night": "#ffffff", "-day": "#15181e"}

# The grey of a mark, and that of the ground inside it, if it has one.
GREYS = {"-night": ((146, 151, 163), (54, 58, 70)), "-day": ((100, 105, 117), (214, 218, 226))}


def at_rest(picture, end):
    """Draws a mark in grey. One with a ground keeps its shape on it."""
    image = Image.open(picture).convert("RGBA")
    pixels = [image.getpixel((x, y)) for y in range(image.height) for x in range(image.width)]
    light = [(0.2126 * red + 0.7152 * green + 0.0722 * blue) / 255 for red, green, blue, _ in pixels]
    solid = [here for here, pixel in zip(light, pixels) if pixel[3] > 200]
    least, most = min(solid), max(solid)
    grey, ground = GREYS[end]
    if most - least < 0.45:
        ground = grey
    drawn = []
    for here, pixel in zip(light, pixels):
        share = (here - least) / ((most - least) or 1)
        share = min(1, max(0, share if end == "-night" else 1 - share))
        drawn.append((*(round(low + (high - low) * share) for low, high in zip(ground, grey)), pixel[3]))
    image.putdata(drawn)
    image.save(picture.with_name(f"{picture.stem}-rests.png"), optimize=True)


if __name__ == "__main__":
    OUT.mkdir(exist_ok=True)
    for source in sorted(HERE.glob("*.svg")):
        drawing = source.read_text(encoding="utf-8").replace('"1em"', f'"{SIZE}"')
        for end, ink in INKS.items():
            with tempfile.NamedTemporaryFile("w", suffix=".svg", encoding="utf-8") as one:
                one.write(drawing.replace("currentColor", ink))
                one.flush()
                picture = OUT / f"{source.stem}{end}.png"
                subprocess.run(["vectorcraft-cli", "convert", one.name, picture, "--width", str(SIZE), "--background", "transparent"], check=True)
                at_rest(picture, end)
