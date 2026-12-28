"""Makes guide/.gitbook/assets/supported-games.png: a card for each game Stroma starts with mods.

python tools/media/supported_games.py    (the covers come from Steam's own cache, so the games have to be in your library)
"""

import base64
import subprocess
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OUT = ROOT / "guide" / ".gitbook" / "assets" / "supported-games.png"
STEAM = Path(r"C:\Program Files (x86)\Steam\appcache\librarycache")
EDGE = r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe"
ICONS = ROOT / "node_modules" / "@vscode" / "codicons" / "dist"

# Name, Steam's number, which part of the cover shows (from the top), and what works.
GAMES = [
    ("Crimson Desert", 3321460, "92%", ["Also from Steam", "DMM mods as they are", ".json, .merge, .patch", "ASI without a loader"]),
    ("Cyberpunk 2077", 1091500, "14%", ["Also from Steam", "CET, redscript, RED4ext", "ArchiveXL, TweakXL", "Conflicts in .archive"]),
    ("The Witcher", 20900, "68%", ["Also from Steam", "Files find their place", "Textures and models", "Saves for each profile"]),
    ("The Witcher 3", 292030, "32%", ["Also from Steam", "Merges scripts itself", "Merges tables, menus", "Updates old scripts"]),
    ("Skyrim SE", 489830, "30%", ["SKSE, also from Steam", "Plugins per profile", "Conflicts in .bsa", "LOOT, SSEEdit and more"]),
    ("Hogwarts Legacy", 990080, "20%", ["Also from Steam", "Your order decides", "UE4SS script mods", "The game's own mods"]),
]
OTHER = [("check", "Install, organise"), ("check", "Downloads, updates"), ("add", "Starts: game by game"), ("comment-discussion", "Ask on GitHub")]

STYLE = """
@font-face { font-family: codicon; src: url(data:font/ttf;base64,FONT) }
* { box-sizing: border-box; margin: 0; padding: 0 }
body { width: 1840px; height: 650px; background: #1f1f1f; color: #ccc; font: 16px 'Segoe UI'; padding: 40px;
  border-bottom: 8px solid #0078d4; overflow: hidden }
h1 { font-size: 38px; font-weight: 600; color: #fff; line-height: 50px }
p { font-size: 18px; color: #9d9d9d; margin: 4px 0 24px }
main { display: grid; grid-template-columns: repeat(7, 1fr); gap: 14px }
section { background: #252526; border: 1px solid #3c3c3c; border-radius: 6px; overflow: hidden; height: 444px }
.cover { height: 246px; background: #2d2d2d center / cover; display: grid; place-items: center; color: #6e7681 }
.cover i { font-size: 120px }
h2 { font-size: 20px; font-weight: 600; color: #fff; margin: 18px 16px 8px }
li { list-style: none; display: flex; align-items: center; gap: 9px; margin-left: 15px; height: 30px; font-size: 15px; white-space: nowrap }
i { font: normal 16px codicon; color: #73c991 }
.add, .comment-discussion { color: #3794ff }
"""


def main():
    names = dict(line.split(",")[::2] for line in (ICONS / "codicon.csv").read_text("utf8").splitlines()[1:])
    icon = lambda name: f'<i class="{name}">&#x{names[name].strip()};</i>'
    in_text = lambda path: base64.b64encode(path.read_bytes()).decode()
    cards = ""
    for name, app, top, lines in GAMES:
        covers = [path for part in ("library_600x900.jpg", "library_capsule.jpg") for path in (STEAM / str(app)).rglob(part)]
        cover = f"background-image: url(data:image/jpeg;base64,{in_text(covers[0])}); background-position: 50% {top}"
        items = "".join(f"<li>{icon('check')}{line}</li>" for line in lines)
        cards += f'<section><div class="cover" style="{cover}"></div><h2>{name}</h2><ul>{items}</ul></section>'
    items = "".join(f"<li>{icon(sign)}{line}</li>" for sign, line in OTHER)
    pad = f'<div class="cover">{icon("game").replace("<i ", "<i style=color:inherit ")}</div>'
    cards += f"<section>{pad}<h2>Other Steam games</h2><ul>{items}</ul></section>"
    style = STYLE.replace("FONT", in_text(ICONS / "codicon.ttf"))
    page = f"""<!doctype html><meta charset=utf8><style>{style}</style><h1>Supported games</h1>
<p>Stroma launches these games with their mods. Every Steam game can have its mods installed and organised.</p><main>{cards}</main>"""
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as tmp:
        (Path(tmp) / "page.html").write_text(page, "utf8")
        subprocess.run(
            [EDGE, "--headless=new", "--disable-gpu", f"--user-data-dir={tmp}/edge", "--window-size=1840,650",
             "--hide-scrollbars", f"--screenshot={OUT}", (Path(tmp) / "page.html").as_uri()],
            check=True, capture_output=True, timeout=60,
        )  # fmt: skip


main()
