"""Makes guide/.gitbook/assets/supported-games.webp: the covers of the games Stroma starts with mods, side by side.

    python tools/media/supported_games.py

Without words and on no ground of its own, so that it fits any page, dark or light. The covers come from Steam's own cache: the games have to be in
your library. A game goes in with the release that brings it, as the README shows the picture too. It needs Pillow.
"""
from pathlib import Path

from PIL import Image, ImageDraw

OUT = Path(__file__).resolve().parents[2] / "guide" / ".gitbook" / "assets" / "supported-games.webp"
STEAM = Path(r"C:\Program Files (x86)\Steam\appcache\librarycache")
GAMES = {"Skyrim Special Edition": 489830, "Cyberpunk 2077": 1091500, "The Witcher 3": 292030, "Crimson Desert": 3321460, "Hogwarts Legacy": 990080,
         "The Witcher": 20900}
WIDTH, HEIGHT, GAP, ROUND = 300, 450, 22, 12


def cover(app: int) -> Image.Image:
    """A game's cover with round corners."""
    found = [path for part in ("library_600x900.jpg", "library_capsule.jpg") for path in (STEAM / str(app)).rglob(part)]
    if not found:
        raise SystemExit(f"Steam has no cover of {app} on this PC")
    with Image.open(found[0]) as image:
        made = image.convert("RGB").resize((WIDTH, HEIGHT), Image.Resampling.LANCZOS).convert("RGBA")
    mask = Image.new("L", (WIDTH * 4, HEIGHT * 4))
    ImageDraw.Draw(mask).rounded_rectangle((0, 0, WIDTH * 4 - 1, HEIGHT * 4 - 1), ROUND * 4, fill=255)
    made.putalpha(mask.resize((WIDTH, HEIGHT), Image.Resampling.LANCZOS))
    return made


def main() -> None:
    row = Image.new("RGBA", (len(GAMES) * (WIDTH + GAP) - GAP, HEIGHT))
    for place, app in enumerate(GAMES.values()):
        row.paste(cover(app), (place * (WIDTH + GAP), 0))
    row.save(OUT, quality=86, method=6)
    print(f"{OUT.name}: {row.width} x {row.height}, {OUT.stat().st_size // 1024} KB")


if __name__ == "__main__":
    main()
