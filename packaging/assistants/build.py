"""Makes the pictures of the AIs that the sidebar shows, with VectorCraft.

    python3 -I packaging/assistants/build.py          writes app/assistants/*.png

Each file is named after the command that starts the program. The drawings are from Lobe Icons 1.107.0
(@lobehub/icons-static-svg), whose licence is beside this file. The marks belong to those who make the programs.
Qt can't draw the masks and blurs in some of them, so they become pictures here, large enough for any screen.
"""
import subprocess
import tempfile
from pathlib import Path

HERE = Path(__file__).parent
OUT = HERE.parent.parent / "app/assistants"
SIZE = 96
# Marks of one colour are light by night and dark by day. The others are the same twice.
INKS = {"-night": "#ffffff", "-day": "#15181e"}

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
