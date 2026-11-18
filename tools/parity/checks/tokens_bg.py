"""Every colour token in app.css against VS Code's live value, in the background (issue #16).

VS Code puts every theme colour on its workbench as a CSS variable (`--vscode-foreground`, `--vscode-list-hoverBackground`,
...). app.css names the colour each token carries in its comment (`--fg: #cccccc; /* foreground */`); where a group's
comment covers several tokens, KEYS below names them. For each token: Stroma's live value (from its page), VS Code's
live value of each named colour (from the sandbox), both as rgba; a token matches when it equals one of them. Tokens
with no VS Code colour (sizes, fonts, Windows' own buttons, shadows, Stroma's own) are listed apart.

    python tools/parity/checks/tokens_bg.py
"""
import json
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from parity import DEVTOOLS_PORT, CodeSandbox, Page  # noqa: E402

APP_CSS = Path(__file__).resolve().parents[3] / 'src/app.css'

# Tokens whose comment doesn't name their colour (a group comment above covers them), or names it loosely.
KEYS = {
    'button-hover': ['button.hoverBackground'], 'button-fg': ['button.foreground'],
    'cc-border': ['commandCenter.border'], 'cc-fg': ['commandCenter.foreground'],
    'list-hover': ['list.hoverBackground'], 'list-selected-fg': ['list.activeSelectionForeground'],
    'tree-indent-guide': ['tree.indentGuidesStroke', 'tree.inactiveIndentGuidesStroke'],
    'input-placeholder': ['input.placeholderForeground'], 'input-selection': ['editor.selectionBackground', 'selection.background'],
    'checkbox-border': ['checkbox.border'], 'checkbox-fg': ['checkbox.foreground'],
    'toggle-on-border': ['inputOption.activeBorder'], 'toggle-on-fg': ['inputOption.activeForeground'],
    'validation-error-bg': ['inputValidation.errorBackground'], 'validation-error-border': ['inputValidation.errorBorder'],
    'info': ['notificationsInfoIcon.foreground'], 'warning': ['notificationsWarningIcon.foreground'],
    'error': ['notificationsErrorIcon.foreground'],
    'tab-active-fg': ['tab.activeForeground'], 'breadcrumb-fg': ['breadcrumb.foreground'],
    'breadcrumb-focus-fg': ['breadcrumb.focusForeground'], 'status-fg': ['statusBar.foreground', 'statusBar.noFolderForeground'],
    'status-item-hover': ['statusBarItem.hoverBackground'], 'status-item-active': ['statusBarItem.activeBackground'],
    'scrollbar': ['scrollbarSlider.background'], 'scrollbar-hover': ['scrollbarSlider.hoverBackground'],
    'scrollbar-active': ['scrollbarSlider.activeBackground'], 'scrollbar-shadow': ['scrollbar.shadow'],
    'toolbar-active': ['toolbar.activeBackground'], 'progress': ['progressBar.background'],
    'quick-title-bg': ['quickInputTitle.background'], 'match-bg': ['editor.findMatchHighlightBackground'],
    'match-current-bg': ['editor.findMatchBackground'], 'menu-bg': ['menu.background'],
    'widget-resize': ['editorWidget.resizeBorder', 'editorWidget.border'],
    'activity-active-fg': ['activityBar.foreground', 'foreground'],
    # (the window may not have focus while a check runs: the inactive title bar's colours count too)
    'shell': ['modernUI.shellBackground', 'titleBar.activeBackground', 'titleBar.inactiveBackground'],
    'title-fg': ['titleBar.activeForeground', 'titleBar.inactiveForeground'],
    # (purple with no game set up, the normal blue once one is: app.css :root.has-game)
    'status-bg': ['statusBar.noFolderBackground', 'statusBar.background'],
    'tab-active-fg': ['modernTab.activeForeground', 'tab.activeForeground'],
}
# Not VS Code theme colours: Windows' own window buttons, Stroma's own derivations, measured values.
NOT_THEME = {'window-button-hover', 'window-button-pressed', 'close-hover', 'close-pressed', 'close-hover-fg',
             'title-dim', 'tab-hover-bg', 'activity-focus-fg', 'shadow-lg', 'shadow-xl', 'glass-blur', 'glass-opacity'}

NORMALISE = r"""(values => { const p = document.createElement('i'); document.body.append(p); const out = {};
  for (const [k, v] of Object.entries(values)) { p.style.color = ''; p.style.color = v; out[k] = p.style.color ? getComputedStyle(p).color : null; }
  p.remove(); return out; })"""


def tokens():
    text = APP_CSS.read_text(encoding='utf-8')
    root = text[text.index(':root {'):text.index('\n}', text.index(':root {'))]
    found = {}
    for m in re.finditer(r'--([a-z0-9-]+):\s*([^;]+);(?:\s*/\*(.*?)\*/)?', root, re.S):
        name, comment = m.group(1), m.group(3) or ''
        keys = KEYS.get(name) or re.findall(r'\b([a-z][A-Za-z]*\.[A-Za-z][A-Za-z.]*)', comment)
        one_word = re.match(r'\s*([a-z][A-Za-z]*)\b(?!\.)', comment)  # (a one-word colour: `/* foreground */`)
        if not keys and one_word:
            keys = [one_word.group(1)]
        found[name] = [k.rstrip('.') for k in keys]
    return found


stroma = Page(DEVTOOLS_PORT)
sandbox = CodeSandbox()
sandbox.start()
code = sandbox.page

table = tokens()
ours = stroma.js("(names => Object.fromEntries(names.map(n => [n, getComputedStyle(document.documentElement).getPropertyValue('--' + n).trim()])))"
                 f"({json.dumps(list(table))})")
ours_rgba = stroma.js(f'({NORMALISE})({json.dumps(ours)})')
all_keys = sorted({k for ks in table.values() for k in ks})
theirs = code.js("(keys => { const s = getComputedStyle(document.querySelector('.monaco-workbench')); return Object.fromEntries(keys.map(k => [k, s.getPropertyValue('--vscode-' + k.replace(/\\./g, '-')).trim()])); })"
                 f"({json.dumps(all_keys)})")
theirs_rgba = code.js(f'({NORMALISE})({json.dumps(theirs)})')

# Colours VS Code works out rather than reading from the theme (an inactive window's status bar): what it draws.
DRAWN = {'status-bg': ('.part.statusbar', 'background-color')}
drawn = code.js("(d => Object.fromEntries(Object.entries(d).map(([k, [sel, prop]]) => [k, getComputedStyle(document.querySelector(sel)).getPropertyValue(prop)])))"
                f"({json.dumps(DRAWN)})")


def same(a, b):
    """Equal colours, to a level per channel and 1 % of alpha (hex alphas round differently: #5a5d5e50 is .314)."""
    na, nb = [list(map(float, re.findall(r'[\d.]+', c))) for c in (a, b)]
    na += [1.0] * (4 - len(na))
    nb += [1.0] * (4 - len(nb))
    return all(abs(x - y) <= 1 for x, y in zip(na[:3], nb[:3])) and abs(na[3] - nb[3]) <= 0.01


match, differ, unknown, skipped = [], [], [], []
for name, keys in table.items():
    mine = ours_rgba.get(name)
    if name in NOT_THEME or mine is None:
        skipped.append(name)
        continue
    live = [(k, theirs_rgba.get(k)) for k in keys if theirs_rgba.get(k)]
    if not live:
        unknown.append((name, ours[name], keys))
    elif any(same(v, mine) for _, v in live) or (name in DRAWN and same(drawn[name], mine)):
        match.append(name)
    else:
        differ.append((name, mine, live))

print(f'{len(match)} tokens match VS Code live')
print(f'\n{len(differ)} differ:')
for name, mine, live in differ:
    print(f'  --{name}: Stroma {mine}; VS Code ' + '; '.join(f'{k} {v}' for k, v in live))
print(f'\n{len(unknown)} name no colour VS Code defines here:')
for name, value, keys in unknown:
    print(f'  --{name}: {value}  (comment names: {", ".join(keys) or "nothing"})')
print(f'\nnot colours or not VS Code theme colours: {", ".join(skipped)}')
