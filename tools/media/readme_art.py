"""Draws the README's film: Stroma's logo opens into its three layers, and a mod is ticked off and on.

    python tools/media/readme_art.py

assets/layers-dark.svg and layers-light.svg, for GitHub's two looks. They move by themselves (CSS in the picture), stand still for people who want
less movement, and their text is drawn as shapes, so that it looks the same everywhere. The card GitHub shows for a shared link goes to
testing/readme-art/social-preview.png; GitHub takes it only by hand (Settings, General, Social preview).

It needs uharfbuzz, fonttools and brotli for the text, and for the card what nexus_page.py needs.
"""
import io
import tempfile
from pathlib import Path

import uharfbuzz
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

from nexus_page import ICONS, ROOT, SOURCE, picture, sections, work_folder

WIDTH, HEIGHT = 1020, 556
HALF, SIDE = 30, 6  # a file is 60 wide and 30 high: the logo's slope, two across and one down
TALL = HALF * SIDE  # of a layer of 6 by 6 files, which is twice as wide
MIDDLE, TOP, APART = 838, 42, 156
LOGO = ("#1f9cf0", "#007acc", "#0065a9")
MODS = (("#0078d4", ((1, 1), (2, 1), (1, 2), (2, 2), (0, 2))), ("#2490e8", ((4, 0), (4, 1), (5, 1))), ("#4daafc", ((4, 3), (4, 4), (3, 4), (5, 4))))
LOOKS = {
    "dark": {"text": "#f1f1f1", "soft": "#a9a9a9", "file": "#33373e", "edge": "#4a4f58", "empty": "#3a3f47", "box": "#77777d"},
    "light": {"text": "#1f2328", "soft": "#59636e", "file": "#dfe3e8", "edge": "#c3c9d0", "empty": "#c9ced5", "box": "#8c959f"},
}
SAYS = ("Stroma's logo opens into three layers: at the bottom your game, whose own files are never replaced; on it your mods, where one tick puts "
        "a mod in; on top what you play, both as one.")

# The film, in seconds: what each part does when. Between two times it goes from one to the other.
LENGTH = 9
PRESSES = (2.85, 4.65)
OFF, ON, CLOSING, OPENING = (2.95, 3.25), (4.75, 5.05), (6.3, 6.9), (8.1, 8.7)


def font(file: Path, **axes: float) -> uharfbuzz.Font:
    plain = io.BytesIO()
    opened = TTFont(file)
    opened.flavor = None
    opened.save(plain)
    made = uharfbuzz.Font(uharfbuzz.Face(plain.getvalue()))
    made.set_variations(axes)
    return made


def words(text: str, x: float, y: float, size: float, letters: uharfbuzz.Font, fill: str, spacing: float = 0) -> str:
    """Text as one shape, its line at `y`. `spacing`: more room between the letters, as a part of the size."""
    buffer, pen, scale = uharfbuzz.Buffer(), SVGPathPen(None, ntos=lambda value: f"{value:.1f}".removesuffix(".0")), size / letters.face.upem
    buffer.add_str(text)
    buffer.guess_segment_properties()
    uharfbuzz.shape(letters, buffer)
    for info, place in zip(buffer.glyph_infos, buffer.glyph_positions):
        letters.draw_glyph_with_pen(info.codepoint, TransformPen(pen, (scale, 0, 0, -scale, x + place.x_offset * scale, y)))
        x += place.x_advance * scale + spacing * size
    return f'<path fill="{fill}" d="{pen.getCommands()}"/>'


def shape(u: float, v: float, size: float, y: float = 0) -> str:
    """A square of the layer, seen in the logo's slope."""
    corners = ((u, v), (u + size, v), (u + size, v + size), (u, v + size))
    return "M" + "L".join(f"{MIDDLE + (a - b) * HALF:g} {y + (a + b) * HALF / 2:g}" for a, b in corners) + "z"


def files(places, fill: str, edge: str, more: str = "") -> str:
    shapes = "".join(shape(u + 0.06, v + 0.06, 0.88) for u, v in places)
    return f'<path fill="{fill}" stroke="{edge}" stroke-linejoin="round" {more}d="{shapes}"/>'


def moves(name: str, what: str, *times: tuple[float, str]) -> str:
    return f"@keyframes {name}{{" + "".join(f"{100 * second / LENGTH:.2f}%{{{what}:{value}}}" for second, value in times) + "}"


def between(name: str, what: str, first: str, second: str, there: tuple[float, float], back: tuple[float, float]) -> str:
    """From the first to the second and back again."""
    return moves(name, what, (0, first), (there[0], first), (there[1], second), (back[0], second), (back[1], first), (LENGTH, first))


def layers(look: dict[str, str]) -> str:
    """The three, drawn apart; the movements of `style` bring them together to the logo."""
    everywhere = [(u, v) for u in range(SIDE) for v in range(SIDE)]
    kept, switched = [mod for mod in MODS[:2]], MODS[2]
    game = files(everywhere, look["file"], look["edge"])
    mods = "".join(files(places, colour, colour) for colour, places in kept)
    one = files(switched[1], switched[0], switched[0], 'class="a {}" ')
    inside = (game + mods + one.format("off"), files(everywhere, "none", look["empty"]) + mods + one.format("off up"), game)
    drawn = []
    for number, content in enumerate(inside):
        whole = f'<g class="a files">{content}</g><path class="a logo" opacity="0" fill="{LOGO[number]}" d="{shape(0, 0, SIDE)}"/>'
        cut = f'<g mask="url(#cut)">{whole}</g>' if number else whole
        drawn.append(f'<g transform="translate(0 {TOP + number * APART})"><g class="a l{number}">{cut}</g></g>')
    # (each layer is cut where the one above it is, with some room between, as in the logo)
    around = f'x="0" y="-{APART}" width="{WIDTH}" height="{APART + TALL + 9}"'
    return (f'<mask id="cut" maskUnits="userSpaceOnUse" {around}><path fill="#fff" d="M0-{APART}h{WIDTH}v{APART + TALL + 9}H0z"/>'
            f'<path class="a cut" d="{shape(0, 0, SIDE, 9 - APART)}"/></mask>' + "".join(reversed(drawn)))


def style() -> str:
    closed = [TALL / 4 + number * (TALL / 2 - APART) for number in range(3)]
    rules = [between(f"l{number}", "transform", "none", f"translateY({down:g}px)", CLOSING, OPENING) for number, down in enumerate(closed)]
    rules += [between("cut", "transform", "none", f"translateY({APART - 9 - TALL / 4:g}px)", CLOSING, OPENING),
              between("files", "opacity", "1", "0", CLOSING, OPENING), between("logo", "opacity", "0", "1", CLOSING, OPENING),
              between("off", "opacity", "1", "0", OFF, ON), between("up", "transform", "none", "translateY(-14px)", OFF, ON),
              between("hand", "transform", "translate(500px,470px)", "translate(9px,321px)", (2.3, 2.8), (5.6, 6)),
              moves("press", "transform", (0, "none"), *((when + late, size) for when in PRESSES for late, size in ((-0.05, "none"), (0, "scale(.84)"), (0.1, "none"))),
                    (LENGTH, "none"))]
    names = [f"l{number}" for number in range(3)] + ["cut", "files", "logo", "off", "hand", "press"]
    return ("".join(rules) + f".a{{animation:{LENGTH}s ease-in-out infinite}}" + "".join(f".{name}{{animation-name:{name}}}" for name in names)
            + ".off.up{animation-name:off,up}.hand{transform:translate(500px,470px)}@media(prefers-reduced-motion:reduce){.a{animation:none}}")


def film(look: dict[str, str]) -> str:
    bold, plain, half = (font(SOURCE / "Inter.woff2", wght=weight) for weight in (700, 400, 600))
    icons = font(ICONS / "codicon.ttf")
    drawn = [f'<svg x="0" y="6" width="30" height="30" viewBox="0 0 16 16"><path fill="{LOGO[0]}" d="M8 0l8 4-8 4-8-4z"/>'
             f'<path fill="{LOGO[1]}" d="M0 6l8 4 8-4v2l-8 4-8-4z"/><path fill="{LOGO[2]}" d="M0 10l8 4 8-4v2l-8 4-8-4z"/></svg>',
             words("Stroma", 41, 28.5, 21, half, look["text"], -0.01), words("Mod Manager", 124, 28.5, 21, plain, look["soft"], -0.01)]
    lines = (("What you play.", "Both as one, while the game runs."), ("Your mods.", "Tick one and it's in."), ("Your game.", "Its own files are never replaced."))
    for number, (large, small) in enumerate(lines):
        y = TOP + number * APART
        drawn += [words(large, -3, y + 88, 62, bold, look["text"], -0.045), words(small, 31 if number else 0, y + 133, 20, plain, look["soft"])]
    box = f'x=".5" y="{TOP + APART + 116.5}" width="19" height="19" rx="4"'
    drawn += [f'<rect {box} fill="none" stroke="{look["box"]}"/><g class="a off"><rect {box} fill="#0078d4" stroke="#0078d4"/>'
              + words("\ueab2", 2, TOP + APART + 134, 16, icons, "#fff") + "</g>", words("\uea75", 0, TOP + 2 * APART + 136, 20, icons, look["soft"]), layers(look),
              '<g class="a hand"><path class="a press" fill="#fff" stroke="#1b1b1d" stroke-width="1.6" stroke-linejoin="round" '
              'd="M2 2v21l5.2-4.7 3.5 8.2 3.9-1.7-3.5-8h7.5z"/></g>']
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {WIDTH} {HEIGHT}" width="{WIDTH}" height="{HEIGHT}" role="img"><title>{SAYS}</title>'
            f"<style>{style()}</style>{''.join(drawn)}</svg>\n")


def main() -> None:
    for name, look in LOOKS.items():
        to = ROOT / "assets" / f"layers-{name}.svg"
        to.write_text(film(look), encoding="utf-8", newline="\n")
        print(f"{to.name}: {to.stat().st_size // 1024} KB")
    card, to = sections()["social"], ROOT / "testing" / "readme-art" / "social-preview.png"
    to.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as made:
        work_folder(Path(made))
        around = f"{MIDDLE - TALL - 4} {TOP - 4} {2 * TALL + 8} {2 * APART + TALL + 8}"
        (Path(made) / "sheets.svg").write_text(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{around}">{layers(LOOKS["dark"])}</svg>', encoding="utf-8")
        picture("social", (card["width"], card["height"], 1), 0, 1, Path(made)).convert("RGB").save(to, optimize=True)
    print(f"{to.name}: {to.stat().st_size // 1024} KB")


if __name__ == "__main__":
    main()
