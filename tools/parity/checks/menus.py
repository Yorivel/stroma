"""Menus: pointers, glass and edge, Stroma against VS Code (issue #16 / #17).

Expected (VS Code 1.146, Modern UI, frosted glass, checked 2026-11-14): menu bar titles show the arrow, menu items the
hand; over 20 px colour stripes the menu lets through about 47-75 / 52-64 / 39-76 (R / G / B); the menu-bar drop-down
has no shadow (the pixels right outside its border equal what is under it).

VS Code's positions are its window's as laid out now: pass them if yours differ.
    python tools/parity/checks/menus.py [--code-help X Y]
"""
import argparse
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import (OUT, App, InputLock, Stroma, channel_ranges, edge_profile, keys, side_by_side,  # noqa: E402
                    stripes_image)

parser = argparse.ArgumentParser()
parser.add_argument('--code-help', type=int, nargs=2, default=(385, 18), help="VS Code's Help menu title")
parser.add_argument('--code-cli', default=str(Path.home() / 'AppData/Local/Programs/Microsoft VS Code/bin/code.cmd'))
args = parser.parse_args()

stroma, code = Stroma(), App('Code')
results = {}

# Stroma: stripes under where its menus open, then the Mods menu over them.
title = stroma.centre('.menubar .menu', 2)  # (Mods)
stroma.stripes(40, 30, 460, 160)
try:
    with InputLock():
        stroma.front()
        stroma.move(900, 600)
        under = stroma.grab(0, 0, 520, 200)
        results['stroma title pointer'] = stroma.pointer_at(*title)
        stroma.click(*title, settle=0.6)
        item = stroma.box('.monaco-menu-container .action-menu-item')
        results['stroma item pointer'] = stroma.pointer_at(item[0] + 40, item[1] + item[3] // 2)
        stroma.move(900, 600, 0.3)
        menu = stroma.grab(0, 0, 520, 200)
        mx, my, mw, mh = stroma.box('.monaco-menu-container')
        keys('Escape')
        keys('Escape')
finally:
    stroma.stripes(0, 0, 0, 0, on=False)

gap_y = my + mh - 6  # (inside the menu, below its last item)
results['stroma glass R/G/B'] = channel_ranges(menu, (mx + 4, gap_y - 2, mx + mw - 4, gap_y + 2), below=150)
results['stroma edge'] = edge_profile(menu, under, my + mh // 2, mx + mw - 4, mx + mw + 14)

# VS Code: the stripes as an image in its editor, its Help menu over them.
image = stripes_image(OUT / 'stripes.png')
subprocess.run([args.code_cli, '-r', str(image)], check=False, shell=True)
time.sleep(2.5)
with InputLock():
    code.front()
    code.move(1500, 700)
    results['code title pointer'] = code.pointer_at(*args.code_help)
    code.click(*args.code_help, settle=0.8)
    results['code item pointer'] = code.pointer_at(args.code_help[0] + 60, args.code_help[1] + 50)
    code.move(1500, 700, 0.3)
    code_menu = code.grab(300, 0, 700, 400)
    keys('Escape')
    keys('Escape')
results['code glass R/G/B'] = channel_ranges(code_menu, (200, 128, 400, 132), below=150)  # (over the stripes only: the image starts at x 183)

for k, v in results.items():
    print(f'{k:22} {v}')
path = side_by_side([menu, code_menu], ['Stroma: Mods menu over stripes', 'VS Code: Help menu over stripes'],
                    OUT / 'menus.png')
print('captures:', path)
print('(close the stripes.png tab in VS Code when done)')
