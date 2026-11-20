"""Every colour VS Code draws, per theme (issue #28): the sandbox VS Code switched to each of Stroma's four themes and
its resolved theme colours read off the workbench (`--vscode-*` custom properties: theme file values, registry
defaults and derived colours alike), plus a few colours VS Code sets outside them (the window controls' hovers).

The theme changes through the sandbox's own settings.json (`workbench.colorTheme`, which VS Code applies at once);
the user's VS Code is never touched. Dark+ is put back at the end.

    python tools/parity/checks/theme_dump_bg.py
-> tools/parity/out/themes/<theme id>.json  ({"--vscode-foreground": "#cccccc", ...})
"""
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import OUT, CodeSandbox  # noqa: E402

# Stroma's theme id -> VS Code's theme label
THEMES = {
    'dark-plus': 'Dark+',
    'light-plus': 'Light+',
    'dark-hc': 'Default High Contrast',
    'light-hc': 'Default High Contrast Light',
}
DUMP = r"""(() => { const w = document.querySelector('.monaco-workbench'), out = {};
  for (const sh of document.styleSheets) { let rules; try { rules = sh.cssRules; } catch (e) { continue; }
    for (const r of rules) if (r.selectorText && r.selectorText.includes('.monaco-workbench') && r.style)
      for (const p of r.style) if (p.startsWith('--vscode-')) out[p] = getComputedStyle(w).getPropertyValue(p).trim(); }
  return JSON.stringify({kind: [...w.classList].filter(c => /^(vs|vs-dark|hc-black|hc-light)$/.test(c)), colors: out}); })()"""


def settings_path(sb: CodeSandbox) -> Path:
    return sb.HOME / 'data' / 'User' / 'settings.json'


def set_theme(sb: CodeSandbox, label: str) -> None:
    p = settings_path(sb)
    text = p.read_text(encoding='utf-8') if p.exists() else '{}'
    # (settings.json may hold comments: the one key is replaced or added by text, the rest left alone)
    import re
    if re.search(r'"workbench\.colorTheme"\s*:', text):
        text = re.sub(r'("workbench\.colorTheme"\s*:\s*)"[^"]*"', lambda m: m.group(1) + json.dumps(label), text)
    else:
        text = text.replace('{', '{\n    "workbench.colorTheme": ' + json.dumps(label) + ',', 1)
    p.write_text(text, encoding='utf-8')


sb = CodeSandbox()
sb.start()
out_dir = OUT / 'themes'
out_dir.mkdir(parents=True, exist_ok=True)
try:
    for tid, label in THEMES.items():
        set_theme(sb, label)
        want = {'dark-plus': 'vs-dark', 'light-plus': 'vs', 'dark-hc': 'hc-black', 'light-hc': 'hc-light'}[tid]
        for _ in range(40):  # (VS Code picks the change up from the file within a second or two)
            time.sleep(0.25)
            if sb.page.js(f"document.querySelector('.monaco-workbench').classList.contains({json.dumps(want)})"):
                break
        time.sleep(0.8)
        d = json.loads(sb.page.js(DUMP))
        (out_dir / f'{tid}.json').write_text(json.dumps(d['colors'], indent=1, sort_keys=True), encoding='utf-8')
        print(f'{tid:10} ({label}): {d["kind"]}, {len(d["colors"])} colours')
finally:
    set_theme(sb, 'Dark+')
