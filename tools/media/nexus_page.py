"""Builds and checks Stroma's Nexus Mods page from docs/nexus/: the text, its artwork and a preview. Publishes nothing.

    python tools/media/nexus_page.py           check the text, make the artwork and the preview
    python tools/media/nexus_page.py --check   only check the text

page.bbcode is the source: {{name}} is filled from numbers.toml, [art]name[/art] is a picture made from art.html, [shot]file[/shot] one of the
guide's. It all goes to testing/nexus-page/: preview.html to look at, description.bbcode and summary.txt for Nexus Mods, and media/ for the `nexus`
branch, where the page loads its pictures from: they show on Nexus Mods only once they are there. The covers come from Steam's own cache, so the
games have to be in your library.
"""
import html
import json
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[2]
SOURCE, OUT = ROOT / "docs" / "nexus", ROOT / "testing" / "nexus-page"
GUIDE_PAGES = ROOT / "guide"
SHOTS = GUIDE_PAGES / ".gitbook" / "assets"
ICONS = ROOT / "node_modules" / "@vscode" / "codicons" / "dist"
STEAM = Path(r"C:\Program Files (x86)\Steam\appcache\librarycache")
EDGE = Path(r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe")
MEDIA = "https://raw.githubusercontent.com/Yorivel/stroma/nexus/media/"
GUIDE = "https://github.com/Yorivel/stroma/blob/main/guide/"
TAGS = {"b", "i", "center", "size", "color", "url", "img", "list", "*", "line", "spoiler"}
VISIBLE_WORDS = 480  # outside spoilers
SHEET = 10  # frames of a film taken at once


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
    pieces = set(re.findall(r'<section id="(\w+)"', (SOURCE / "art.html").read_text(encoding="utf-8")))
    found += [f"no artwork {name}" for name in re.findall(r"\[art\](\w+)\[/art\]", text) if name not in pieces]
    found += [f"no picture {name}" for name in re.findall(r"\[shot\]([^\[]+)\[/shot\]", text) if not (SHOTS / name).is_file()]
    if "{{" in text:
        found.append("a number isn't filled in")
    words = len(plain(re.sub(r"\[spoiler\].*?\[/spoiler\]", "", text, flags=re.S)).split())
    print(f"{words} words in sight, {len(plain(text).split())} with the spoilers, {text.count('[spoiler]')} spoilers")
    if words > VISIBLE_WORDS:
        found.append(f"{words} words in sight, more than {VISIBLE_WORDS}")
    return found


def plain(text: str) -> str:
    return re.sub(r"\[[^\]]*\]", " ", re.sub(r"\[(art|shot)\].*?\[/\1\]", "", text))


def work_folder(folder: Path) -> None:
    """Puts art.html and all it names into one folder."""
    source = (SOURCE / "art.html").read_text(encoding="utf-8")
    (folder / "numbers.js").write_text("window.NUMBERS=" + json.dumps(measured()), encoding="utf-8")
    for path in (SOURCE / "art.html", ROOT / "assets" / "logo-small.svg", SOURCE / "Inter.woff2", ICONS / "codicon.css", ICONS / "codicon.ttf"):
        shutil.copyfile(path, folder / path.name)
    for app in set(re.findall(r"\b(\d{5,7})\.jpg", source)):
        covers = [path for part in ("library_600x900.jpg", "library_capsule.jpg") for path in (STEAM / app).rglob(part)]
        if not covers:
            raise SystemExit(f"Steam has no cover of {app} on this PC")
        shutil.copyfile(covers[0], folder / f"{app}.jpg")


def picture(piece: str, width: int, height: int, frame: int, folder: Path, count: int = 1) -> Image.Image:
    """One picture, or `count` frames of a film from `frame` on, below each other."""
    to = folder / f"{piece}{frame}.png"
    address = (folder / "art.html").as_uri() + f"?piece={piece}&frame={frame}&from={frame}&count={count}"
    subprocess.run([str(EDGE), "--headless=new", "--disable-gpu", f"--user-data-dir={folder / f'profile-{piece}{frame}'}", "--no-first-run",
                    "--allow-file-access-from-files", "--hide-scrollbars", "--default-background-color=00000000", "--force-device-scale-factor=1",
                    f"--window-size=1200,{height * count}", "--virtual-time-budget=4000", f"--screenshot={to}", address], check=True, capture_output=True, timeout=60)
    with Image.open(to) as image:
        return image.convert("RGBA").crop((0, 0, width, height * count))


def artwork(names: list[str]) -> None:
    source = (SOURCE / "art.html").read_text(encoding="utf-8")
    pieces = {match[1]: dict(re.findall(r'data-(\w+)="(\d+)"', match[0])) for match in re.finditer(r'<section\s+id="(\w+)"[^>]*>', source)}
    with tempfile.TemporaryDirectory(ignore_cleanup_errors=True) as folder, ThreadPoolExecutor(4) as pool:
        work_folder(Path(folder))
        jobs = {}
        for name in names:
            piece = {key: int(value) for key, value in pieces[name].items()}
            width, height, film = piece.get("width", 1016), piece["height"], piece.get("film", 0)
            sheets = [(at, min(SHEET, film - at)) for at in range(0, film, SHEET)] or [(at, 1) for at in range(piece.get("frames", 1))]
            jobs[name] = height, [pool.submit(picture, name, width, height, at, Path(folder), count) for at, count in sheets]
        done = {name: [sheet.crop((0, top, sheet.width, top + height)) for sheet in (shot.result() for shot in shots) for top in range(0, sheet.height, height)]
                for name, (height, shots) in jobs.items()}
        empty = [name for name, images in done.items() if any(image.getextrema()[3][1] == 0 for image in images)]
        if empty:
            raise SystemExit(f"{', '.join(empty)} came out empty: something is missing, or the text needs more room than the picture has")
        for name, images in done.items():
            more = {}
            if len(images) > 1:  # (an animated PNG: soft edges on any ground, where a GIF has hard ones)
                pace = [int(pieces[name]["hold"])] + [int(pieces[name]["ms"])] * (len(images) - 1) if "film" in pieces[name] else 1800
                more = {"save_all": True, "append_images": images[1:], "duration": pace, "loop": 0, "blend": 0, "disposal": 0}
            to = OUT / "media" / f"page-{name}.png"
            images[0].save(to, optimize=True, **more)
            print(f"{to.name}: {len(images)} picture(s), {to.stat().st_size // 1024} KB")


def drawn(text: str) -> str:
    """The page as HTML, near enough to look at. Nexus Mods' own look is only sketched."""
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
    shutil.rmtree(OUT / "media", ignore_errors=True)  # (made anew: no picture stays that the page no longer uses)
    (OUT / "media").mkdir(parents=True)
    artwork(sorted(set(re.findall(r"\[art\](\w+)\[/art\]", text))))
    for name in re.findall(r"\[shot\]([^\[]+)\[/shot\]", text):
        shutil.copyfile(SHOTS / name, OUT / "media" / name)
    text = re.sub(r"\[art\](\w+)\[/art\]", rf"[img]{MEDIA}page-\1.png[/img]", text)
    text = re.sub(r"\[shot\]([^\[]+)\[/shot\]", rf"[img]{MEDIA}\1[/img]", text)
    (OUT / "description.bbcode").write_text(text, encoding="utf-8")
    shutil.copyfile(SOURCE / "summary.txt", OUT / "summary.txt")
    shutil.copyfile(SOURCE / "Inter.woff2", OUT / "Inter.woff2")  # (Nexus Mods' own font, for the preview)
    (OUT / "preview.html").write_text("""<!doctype html><meta charset="utf-8"><title>Stroma on Nexus Mods (preview)</title><style>
@font-face{font-family:Inter;src:url(Inter.woff2);font-weight:100 900}
body{background:#29292e;color:#d4d4d8;font:16px/1.55 Inter,"Segoe UI",sans-serif;margin:0}main{max-width:1020px;margin:0 auto;padding:32px 24px}
img{max-width:100%;vertical-align:middle}.center{text-align:center}a{color:#4daafc}hr{border:0;border-top:1px solid #3f3f46;margin:26px 0}
.s1{font-size:12px}.s2{font-size:14px}.s3{font-size:16px}.s4{font-size:19px}.s5{font-size:25px}.s6{font-size:32px}ul,ol{margin:8px 0;padding-left:26px}
details{margin:6px 0 16px;border:1px solid #3f3f46;border-radius:6px}summary{cursor:pointer;padding:7px 14px;color:#a1a1aa}details>div{padding:4px 16px 14px}
</style><main>""" + drawn(text) + "</main>", encoding="utf-8")
    print(f"{OUT / 'preview.html'} written")


if __name__ == "__main__":
    main()
