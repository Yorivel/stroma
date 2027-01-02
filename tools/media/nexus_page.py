"""Builds and checks Stroma's Nexus Mods page from docs/nexus/: the text, its artwork and a preview. Publishes nothing.

    python tools/media/nexus_page.py             check the text, make the artwork and the preview
    python tools/media/nexus_page.py hero app    the same, but only these pictures anew: the others stay as the last run made them
    python tools/media/nexus_page.py --check     only check the text

page.bbcode is the source: {{name}} is filled from numbers.toml, [art]name[/art] is a picture made from art.html (sign_name: one of VS Code's icons,
to stand in front of a line), [shot]file[/shot] one of the guide's. It all goes to testing/nexus-page/: preview.html to look at, description.bbcode and
summary.txt for Nexus Mods, and media/ for the `nexus` branch, where the page loads its pictures from: they show on Nexus Mods only once they are
there. The covers come from Steam's own cache, so the games have to be in your library.

It needs Pillow and Playwright with a browser of its own (pip install pillow playwright, then playwright install chromium): never one that is
in use on the PC.
"""
import html
import io
import json
import re
import shutil
import sys
import tempfile
import tomllib
from concurrent.futures import ThreadPoolExecutor
from itertools import pairwise
from pathlib import Path

from PIL import Image, ImageChops, ImageFilter
from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[2]
SOURCE, OUT = ROOT / "docs" / "nexus", ROOT / "testing" / "nexus-page"
GUIDE_PAGES = ROOT / "guide"
SHOTS = GUIDE_PAGES / ".gitbook" / "assets"
ICONS = ROOT / "node_modules" / "@vscode" / "codicons" / "dist"
STEAM = Path(r"C:\Program Files (x86)\Steam\appcache\librarycache")
MEDIA = "https://raw.githubusercontent.com/Yorivel/stroma/nexus/media/"
GUIDE = "https://github.com/Yorivel/stroma/blob/main/guide/"
TAGS = {"b", "i", "center", "size", "color", "url", "img", "list", "*", "line", "spoiler"}
VISIBLE_WORDS = 550  # outside spoilers, with the small print
SHEET = 10  # frames of a film taken at once
OUTSIDE = ("tile", "banner")  # uploaded on Nexus Mods by hand: the picture in its lists, and the page's banner
PAGE = (41, 41, 46, 255)  # Nexus Mods' own ground


def measured() -> dict:
    return tomllib.loads((SOURCE / "numbers.toml").read_text(encoding="utf-8"))


def filled() -> str:
    """The page's text with the numbers in it."""
    numbers = measured()

    def value(match):
        found = numbers[match[1]]
        return f"{found[0]:.1f} to {found[1]:.1f}" if isinstance(found, list) else found

    return re.sub(r"\{\{(\w+)\}\}", value, (SOURCE / "page.bbcode").read_text(encoding="utf-8"))


def faults(text: str) -> list[str]:
    """What is wrong with the text: tags, links into the guide, pictures, length."""
    found, open_tags = [], []
    for match in re.finditer(r"\[(/?)([a-z*]+)(?:=([^\]]*))?\]", text):
        closing, tag = match[1], match[2]
        line = text.count("\n", 0, match.start()) + 1
        if tag in ("art", "shot"):
            continue
        if tag not in TAGS:
            found.append(f"line {line}: [{tag}] isn't a tag this page uses")
        elif tag in ("*", "line"):
            if tag == "*" and (not open_tags or open_tags[-1] != "list"):
                found.append(f"line {line}: [*] outside a list, or inside an open tag")
        elif not closing:
            if tag == "spoiler" and open_tags:
                found.append(f"line {line}: a spoiler inside [{open_tags[-1]}]")  # Nexus Mods refuses wrongly nested ones
            open_tags.append(tag)
        elif not open_tags or open_tags.pop() != tag:
            found.append(f"line {line}: [/{tag}] closes something else")
    found += [f"[{tag}] is never closed" for tag in open_tags]
    for page in re.findall(re.escape(GUIDE) + r"([^\]#]+)", text):
        if not (GUIDE_PAGES / page).is_file():
            found.append(f"the guide has no page {page}")
    known = sections()
    signs = (ICONS / "codicon.css").read_text(encoding="utf-8")
    for name in re.findall(r"\[art\](\w+)\[/art\]", text):
        if name not in known and f".codicon-{sign(name)}:" not in signs:
            found.append(f"no artwork {name}")
    found += [f"no picture {name}" for name in re.findall(r"\[shot\]([^\[]+)\[/shot\]", text) if not (SHOTS / name).is_file()]
    if "{{" in text:
        found.append("a number isn't filled in")
    words = len(plain(re.sub(r"\[spoiler\].*?\[/spoiler\]", "", text, flags=re.S)).split())
    print(f"{words} words in sight, {len(plain(text).split())} with the spoilers, {text.count('[spoiler]')} spoilers")
    if words > VISIBLE_WORDS:
        found.append(f"{words} words in sight, more than {VISIBLE_WORDS}")
    return found


def sign(name: str) -> str:
    """The icon a piece called sign_... stands for."""
    return name.removeprefix("sign_").replace("_", "-") if name.startswith("sign_") else "?"


def sections() -> dict[str, dict]:
    """The pictures art.html has, with their sizes. `times`: a film's milliseconds, frame by frame (45*5 is five of 45)."""
    source, found = (SOURCE / "art.html").read_text(encoding="utf-8"), {}
    for match in re.finditer(r'<section\s+id="(\w+)"[^>]*>', source):
        piece = dict(re.findall(r'data-(\w+)="([^"]+)"', match[0]))
        times = [part.split("*") for part in piece.get("times", "").split()]
        found[match[1]] = {"width": int(piece.get("width", 1020)), "height": int(piece["height"]), "scale": int(piece.get("scale", 1)),
                           "times": [int(ms) for ms, *often in times for _ in range(int(often[0]) if often else 1)]}
    return found


def plain(text: str) -> str:
    return re.sub(r"\[[^\]]*\]", " ", re.sub(r"\[(art|shot)\].*?\[/\1\]", "", text))


def work_folder(folder: Path) -> None:
    """Puts art.html and all it names into one folder."""
    source = (SOURCE / "art.html").read_text(encoding="utf-8")
    (folder / "numbers.js").write_text("window.NUMBERS=" + json.dumps(measured()), encoding="utf-8")
    for path in (ROOT / "assets" / "logo-small.svg", ICONS / "codicon.css", ICONS / "codicon.ttf", *SOURCE.iterdir()):
        shutil.copyfile(path, folder / path.name)
    for app in set(re.findall(r"\b(\d{5,7})['.]", source)):
        covers = [path for part in ("library_600x900.jpg", "library_capsule.jpg") for path in (STEAM / app).rglob(part)]
        if not covers:
            raise SystemExit(f"Steam has no cover of {app} on this PC")
        shutil.copyfile(covers[0], folder / f"{app}.jpg")


def picture(piece: str, size: tuple[int, int, int], first: int, count: int, folder: Path) -> Image.Image:
    """One picture, or `count` frames of a film from `first` on, below each other. `size`: width, height, and how much larger it is taken."""
    width, height, scale = size
    with sync_playwright() as play:
        browser = play.chromium.launch(args=["--allow-file-access-from-files"])
        page = browser.new_page(viewport={"width": 1300, "height": height * count}, device_scale_factor=scale)
        page.goto((folder / "art.html").as_uri() + f"?piece={piece}&from={first}&count={count}")
        page.wait_for_function("document.documentElement.dataset.drawn", timeout=30_000)
        taken = page.screenshot(omit_background=True)
        browser.close()
    return Image.open(io.BytesIO(taken)).convert("RGBA").crop((0, 0, width * scale, height * scale * count))


def steady(frames: list[Image.Image]) -> list[Image.Image]:
    """A film's frames, each with the one before it but where something changed: the browser draws soft light with other specks every time,
    and each of them would be saved."""
    ground = Image.new("RGBA", frames[0].size, PAGE)
    before = Image.alpha_composite(ground, frames[0])
    for last, frame in pairwise(frames):
        red, green, blue, _ = ImageChops.difference(before, Image.alpha_composite(ground, frame)).split()
        most = ImageChops.lighter(ImageChops.lighter(red, green), blue)
        # (with some pixels around it: the soft edge of a shadow changes too little to be told from specks. Looked for at an eighth of the
        # size, as that is much quicker)
        small = most.point(lambda value: 255 * (value > 8)).reduce(8).point(lambda value: 0 if value else 255)
        frame.paste(last, mask=small.filter(ImageFilter.MinFilter(3)).resize((small.width * 8, small.height * 8)).crop((0, 0, *frame.size)))
        before = Image.alpha_composite(ground, frame)
    return frames


def artwork(names: list[str]) -> dict[str, str]:
    """Makes the pictures. Which file each one is: PNG for signs and buttons, WebP (much smaller) for what has photos in it or moves."""
    known, files = sections(), {}
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder, ThreadPoolExecutor(4) as pool:
        work_folder(Path(folder))
        jobs = {}
        for name in names:
            piece = known.get(name) or {"width": 30, "height": 26, "scale": 1, "times": []}
            size, frames = (piece["width"], piece["height"], piece["scale"]), len(piece["times"]) or 1
            jobs[name] = piece, [pool.submit(picture, name, size, at, min(SHEET, frames - at), Path(folder)) for at in range(0, frames, SHEET)]
        done = {}
        for name, (piece, shots) in jobs.items():
            tall = piece["height"] * piece["scale"]
            done[name] = [sheet.crop((0, top, sheet.width, top + tall)) for sheet in (shot.result() for shot in shots) for top in range(0, sheet.height, tall)]
        empty = [name for name, images in done.items() if any(image.getextrema()[3][1] == 0 for image in images)]
        if empty:
            raise SystemExit(f"{', '.join(empty)} came out empty: something is missing, or the text needs more room than the picture has")

        def saved(name: str) -> str:
            images, times = done[name], jobs[name][0]["times"]
            small = name not in known or known[name]["height"] < 60 or name in OUTSIDE
            to = OUT / "media" / f"page-{name}.{'png' if small else 'webp'}"
            if small:
                images[0].save(to, optimize=True)
            else:
                # (kmax 0: no whole picture again every few frames)
                more = {"save_all": True, "append_images": steady(images)[1:], "duration": times, "loop": 0, "kmin": 0, "kmax": 0} if times else {}
                images[0].save(to, quality=86 if times else 88, method=4 if times else 6, **more)
            print(f"{to.name}: {f'{len(images)} frames, {sum(times) / 1000:.1f} s' if times else 'still'}, {to.stat().st_size // 1024} KB")
            return to.name

        files = dict(zip(names, pool.map(saved, names)))
    return files


def drawn(text: str) -> str:
    """The page as HTML, near enough to look at: text sizes, colours and width as measured on Nexus Mods, spoilers only sketched."""
    page = html.escape(text, quote=False).replace(MEDIA, "media/")
    page = re.sub(r"\[img\](.*?)\[/img\]", r'<img src="\1" alt="">', page)
    page = re.sub(r"\[url=(.*?)\]", r'<a href="\1">', page).replace("[/url]", "</a>")
    page = re.sub(r"\[color=(.*?)\]", r'<span style="color:\1">', page).replace("[/color]", "</span>")
    page = re.sub(r"\[size=(\d)\]", r'<span class="s\1">', page).replace("[/size]", "</span>")
    page = page.replace("[center]", '<div class="center">').replace("[/center]", "</div>").replace("[line]", "<hr>")
    page = page.replace("[spoiler]", "<details><summary>Spoiler: &nbsp;Show</summary><div>").replace("[/spoiler]", "</div></details>")
    page = re.sub(r"\[(/?[bi])\]", r"<\1>", page)
    page = re.sub(r"\[list(=1)?\](.*?)\[/list\]", lambda m: ("<ol>" if m[1] else "<ul>") + "".join(f"<li>{item.strip()}</li>" for item in m[2].split("[*]")[1:])
                  + ("</ol>" if m[1] else "</ul>"), page, flags=re.S)
    return re.sub(r"\n?(<hr>|</?[uo]l>|</?details>|</?div[^>]*>)\n?", r"\1", page).replace("\n", "<br>\n")


def main() -> None:
    text = filled()
    wrong = faults(text)
    if wrong:
        raise SystemExit("\n".join(wrong))
    if "--check" in sys.argv:
        return
    names = sorted(set(re.findall(r"\[art\](\w+)\[/art\]", text)))
    there = {path.stem.removeprefix("page-"): path.name for path in (OUT / "media").glob("page-*")} if sys.argv[1:] else {}
    files = {name: there[name] for name in names if name in there and name not in sys.argv[1:]}
    made = [name for name in names if name not in files]
    made += [name for name in OUTSIDE if name in sys.argv[1:] or not sys.argv[1:]]
    for path in (OUT / "media").glob("*"):  # (no picture stays that the page no longer uses)
        if path.name not in files.values():
            path.unlink()
    (OUT / "media").mkdir(parents=True, exist_ok=True)
    files |= artwork(made)
    for name in re.findall(r"\[shot\]([^\[]+)\[/shot\]", text):
        shutil.copyfile(SHOTS / name, OUT / "media" / name)
    text = re.sub(r"\[art\](\w+)\[/art\]", lambda m: f"[img]{MEDIA}{files[m[1]]}[/img]", text)
    text = re.sub(r"\[shot\]([^\[]+)\[/shot\]", rf"[img]{MEDIA}\1[/img]", text)
    (OUT / "description.bbcode").write_text(text, encoding="utf-8")
    shutil.copyfile(SOURCE / "summary.txt", OUT / "summary.txt")
    shutil.copyfile(SOURCE / "Inter.woff2", OUT / "Inter.woff2")  # (Nexus Mods' own font, for the preview)
    (OUT / "preview.html").write_text("""<!doctype html><meta charset="utf-8"><title>Stroma on Nexus Mods (preview)</title><style>
@font-face{font-family:Inter;src:url(Inter.woff2);font-weight:100 900}
body{background:#29292e;color:#f1f1f1;font:14px/1.5 Inter,"Segoe UI",sans-serif;margin:0}main{max-width:1020px;margin:0 auto;padding:32px 24px}
img{max-width:100%;vertical-align:baseline}.center{text-align:center}a{color:#8db4ff}hr{border:0;border-top:1px solid #e1e1e1;margin:26px 0}
.s1{font-size:10px}.s2{font-size:13px}.s3{font-size:16px}.s4{font-size:18px}.s5{font-size:24px}.s6{font-size:32px}ul,ol{margin:8px 0;padding-left:26px}
details{margin:6px 0 16px;border:1px solid #55555c}summary{cursor:pointer;padding:7px 14px;color:#cfcfd4}details>div{padding:4px 16px 14px}
</style><main>""" + drawn(text) + "</main>", encoding="utf-8")
    print(f"{OUT / 'preview.html'} written")


if __name__ == "__main__":
    main()
