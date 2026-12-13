"""Builds Stroma's app icons from the logo drawings in assets/.

`tauri icon` makes every size from one file. The logo is drawn on a 16 px grid, and the app icon file
(assets/logo.svg) keeps a margin around it, which would put the small icons off the grid; so this runs it for both
files and builds icon.ico from the two: 16, 24 and 32 px from the edge-to-edge file (assets/logo-small.svg), 48 px
and up from the one with the margin. The 32 px PNG Tauri uses comes from the edge-to-edge file too, and so do the
interface's own small logo images (static/logo-16.png, logo-32.png: Logo.svelte shows them at 16 px, made exactly as
the taskbar's icon is, which looks smoother there than the browser drawing the vector at 16 px).

Run from the repository root: python scripts/make_icons.py   (needs Node for `npx tauri icon`, and Pillow)
"""
import shutil
import subprocess
import tempfile
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
ICONS = ROOT / 'src-tauri' / 'icons'
SMALL_SIZES = (16, 24, 32)
LARGE_SIZES = (48, 64, 128, 256)


def tauri_icon(svg: Path, out: Path) -> None:
    subprocess.run(['npx', 'tauri', 'icon', str(svg), '-o', str(out)], cwd=ROOT, check=True, shell=True,
                   stdout=subprocess.DEVNULL)


def logo_images(small: Image.Image) -> None:
    """The interface's 16 px logo, for screens at 100 % and at 200 %."""
    for s in (16, 32):
        small.resize((s, s), Image.LANCZOS).save(ROOT / 'static' / f'logo-{s}.png')


def main() -> None:
    tauri_icon(ROOT / 'assets' / 'logo.svg', ICONS)
    with tempfile.TemporaryDirectory() as tmp:
        small_dir = Path(tmp)
        tauri_icon(ROOT / 'assets' / 'logo-small.svg', small_dir)
        small = Image.open(small_dir / 'icon.png').convert('RGBA')
        large = Image.open(ICONS / 'icon.png').convert('RGBA')
        frames = [small.resize((s, s), Image.LANCZOS) for s in SMALL_SIZES]
        logo_images(small)
        frames += [large.resize((s, s), Image.LANCZOS) for s in LARGE_SIZES]
        frames[-1].save(ICONS / 'icon.ico', format='ICO', sizes=[f.size for f in frames], append_images=frames[:-1])
        shutil.copy(small_dir / '32x32.png', ICONS / '32x32.png')
    for platform in ('android', 'ios'):  # (desktop only)
        shutil.rmtree(ICONS / platform, ignore_errors=True)
    shutil.copy(ICONS / '32x32.png', ROOT / 'static' / 'favicon.png')
    print('icons written to', ICONS)


if __name__ == '__main__':
    main()
