"""Stroma's colour themes from VS Code's own colours (issue #28).

Every colour token in src/app.css's :root (the Dark+ values, written by hand with their sources) is mapped here to
the VS Code theme colour it stands for (TOKENS), or to a formula over other tokens (DERIVED). The colours themselves
come from VS Code, read live per theme by tools/parity/checks/theme_dump_bg.py (tools/parity/out/themes/*.json):
the resolved values VS Code draws, defaults and derived colours included.

    python tools/themes/gen_themes.py            # check Dark+ against app.css, write src/lib/themes.generated.css and
                                                 # the text editor's themes, src/lib/editor/themes.generated.ts
    python tools/themes/gen_themes.py --check    # only the check

The check is the proof of the mapping: Dark+ generated from it must give app.css's values exactly (within rounding);
any difference is listed and nothing is written. The other themes come out of the same table.
"""
import json
import os
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
APP_CSS = ROOT / 'src' / 'app.css'
DUMPS = ROOT / 'tools' / 'parity' / 'out' / 'themes'
OUT = ROOT / 'src' / 'lib' / 'themes.generated.css'
EDITOR_OUT = ROOT / 'src' / 'lib' / 'editor' / 'themes.generated.ts'

# The themes Stroma ships (decided in #28) besides Dark+, which is app.css's :root.
THEMES = ['light-plus', 'dark-hc', 'light-hc']

# The tokens a theme's preview card draws with (the first start's theme picker, Onboarding.svelte), for every theme
# Dark+ included: `[data-theme-preview='<theme>']` sets them on the card whatever theme the window has.
PREVIEW = ['--shell', '--editor-bg', '--activity-fg', '--tabs-strip', '--tab-fg', '--tab-active-fg', '--fg',
           '--fg-description', '--checkbox-bg', '--checkbox-border', '--checkbox-fg', '--focus', '--contrast-border']

# Token -> VS Code theme colour id.
TOKENS = {
    '--shell': 'modernUI.shellBackground',
    '--title-fg': 'titleBar.activeForeground',
    '--title-border': 'titleBar.border',
    '--title-active-bg': 'titleBar.activeBackground',  # (the modal header: active even in a background window)
    '--title-active-fg': 'titleBar.activeForeground',
    '--surface': 'surface.background',
    '--surface-border': 'surface.border',
    '--editor-bg': 'editor.background',
    '--activity-bg': 'activityBar.background',
    '--activity-fg': 'activityBar.inactiveForeground',
    '--activity-badge-bg': 'activityBarBadge.background',
    '--activity-badge-fg': 'activityBarBadge.foreground',
    '--activity-active-bg': 'modernActivityBarItem.activeBackground',
    '--activity-hover-bg': 'modernActivityBarItem.hoverBackground',
    '--activity-active-fg': 'modernActivityBarItem.activeForeground',
    '--fg': 'foreground',
    '--editor-fg': 'editor.foreground',
    '--fg-description': 'descriptionForeground',
    '--fg-disabled': 'disabledForeground',
    '--fg-icon': 'icon.foreground',
    '--fg-side-title': 'sideBarTitle.foreground',
    '--fg-deemphasized': 'list.deemphasizedForeground',
    '--list-invalid-fg': 'list.invalidItemForeground',
    '--fg-link': 'textLink.foreground',
    '--fg-link-active': 'textLink.activeForeground',
    '--text-preformat-fg': 'textPreformat.foreground',
    '--text-preformat-bg': 'textPreformat.background',
    '--fg-error': 'errorForeground',
    '--toolbar-hover': 'toolbar.hoverBackground',
    '--toolbar-active': 'toolbar.activeBackground',
    '--toolbar-toggled': 'actionBar.toggledBackground',  # (a pressed toggle button: the modal's Maximize)
    '--button-bg': 'button.background',
    '--button-hover': 'button.hoverBackground',
    '--button-fg': 'button.foreground',
    '--button-secondary-bg': 'button.secondaryBackground',
    '--button-secondary-hover': 'button.secondaryHoverBackground',
    '--button-secondary-fg': 'button.secondaryForeground',
    '--button-secondary-border': 'button.secondaryBorder',
    '--progress': 'progressBar.background',
    '--cc-border': 'commandCenter.border',
    '--cc-fg': 'commandCenter.foreground',
    '--list-hover': 'list.hoverBackground',
    '--list-selected': 'list.activeSelectionBackground',
    '--list-selected-fg': 'list.activeSelectionForeground',
    '--list-selected-inactive': 'list.inactiveSelectionBackground',
    '--list-drop': 'list.dropBackground',
    '--list-drop-between': 'list.dropBetweenBackground',
    '--list-highlight': 'list.highlightForeground',
    '--list-focus-highlight': 'list.focusHighlightForeground',
    '--tree-indent-guide': 'tree.indentGuidesStroke',
    '--picker-group-border': 'pickerGroup.border',
    '--section-border': 'sideBarSectionHeader.border',
    '--input-bg': 'input.background',
    '--input-border': 'input.border',
    '--button-border': 'button.border',
    '--input-placeholder': 'input.placeholderForeground',
    '--input-selection': 'editor.selectionBackground',
    '--checkbox-bg': 'checkbox.background',
    '--checkbox-border': 'checkbox.border',
    '--checkbox-fg': 'checkbox.foreground',
    '--toggle-hover': 'inputOption.hoverBackground',
    '--toggle-on-bg': 'inputOption.activeBackground',
    '--toggle-on-border': 'inputOption.activeBorder',
    '--toggle-on-fg': 'inputOption.activeForeground',
    '--validation-error-bg': 'inputValidation.errorBackground',
    '--validation-error-border': 'inputValidation.errorBorder',
    '--keybinding-bg': 'keybindingLabel.background',
    '--keybinding-fg': 'keybindingLabel.foreground',
    '--keybinding-border': 'keybindingLabel.border',
    '--keybinding-bottom-border': 'keybindingLabel.bottomBorder',
    '--badge-bg': 'badge.background',
    '--badge-fg': 'badge.foreground',
    '--keybinding-table-header-bg': 'keybindingTable.headerBackground',
    '--keybinding-table-rows-bg': 'keybindingTable.rowsBackground',
    '--table-columns-border': 'tree.tableColumnsBorder',
    '--button-separator': 'button.separator',
    '--profiles-sash-border': 'profiles.sashBorder',
    '--charts-blue': 'charts.blue',
    '--charts-purple': 'charts.purple',
    '--charts-lines': 'charts.lines',
    '--git-added': 'gitDecoration.untrackedResourceForeground',
    '--git-modified': 'gitDecoration.modifiedResourceForeground',
    '--diff-added': 'diffEditor.insertedLineBackground',
    '--diff-removed': 'diffEditor.removedLineBackground',
    # (High Contrast's dashed outlines in place of the fills: none in Dark+ and Light+)
    '--diff-added-border': 'diffEditor.insertedTextBorder',
    '--diff-removed-border': 'diffEditor.removedTextBorder',
    '--widget-shadow': 'widget.shadow',
    '--widget-bg': 'editorWidget.background',
    '--widget-border': 'widget.border',
    '--editor-drop': 'editorGroup.dropBackground',
    '--notifications-header-bg': 'notificationCenterHeader.background',
    '--notifications-border': 'notifications.border',
    '--widget-resize': 'editorWidget.border',
    '--hover-border': 'editorHoverWidget.border',
    '--quick-title-bg': 'quickInputTitle.background',
    '--match-bg': 'editor.findMatchHighlightBackground',
    '--editor-selection': 'editor.selectionBackground',
    '--match-current-bg': 'editor.findMatchBackground',
    '--info': 'notificationsInfoIcon.foreground',
    '--warning': 'notificationsWarningIcon.foreground',
    '--error': 'notificationsErrorIcon.foreground',
    '--tabs-strip': 'editorGroupHeader.connectedTabsBackground',
    '--tabs-border': 'editorGroupHeader.tabsBorder',
    '--tab-fg': 'tab.inactiveForeground',
    '--pane-tab-fg': 'panelTitle.inactiveForeground',
    '--pane-tab-active-fg': 'panelTitle.activeForeground',
    '--pane-tab-active-border': 'panelTitle.activeBorder',
    '--panel-section-border': 'panelSection.border',
    '--panel-section-drop': 'panelSection.dropBackground',
    '--side-bar-drop': 'sideBar.dropBackground',
    '--activity-drop': 'activityBar.dropBorder',
    '--pane-tabs-border': 'modernPanel.border',
    '--panel-bg': 'panel.background',
    '--tab-drop-border': 'tab.dragAndDropBorder',
    '--tab-active-fg': 'modernEditorTab.activeForeground',  # (Modern UI draws the active tab with it: Dark+ #cccccc)
    '--group-border': 'editorGroup.border',
    '--tab-divider': 'tab.border',
    '--breadcrumb-fg': 'breadcrumb.foreground',
    '--breadcrumb-focus-fg': 'breadcrumb.focusForeground',
    '--breadcrumb-picker-bg': 'breadcrumbPicker.background',
    '--settings-header-fg': 'settings.headerForeground',
    '--settings-row-hover': 'settings.rowHoverBackground',
    '--settings-row-focus': 'settings.focusedRowBackground',
    '--settings-row-focus-border': 'settings.focusedRowBorder',
    '--settings-modified': 'settings.modifiedItemIndicator',
    '--dropdown-bg': 'settings.dropdownBackground',
    '--dropdown-fg': 'settings.dropdownForeground',
    '--dropdown-border': 'settings.dropdownBorder',
    '--select-bg': 'dropdown.background',  # (selectBackground: the Tools view's start item)
    '--select-border': 'dropdown.border',
    '--debug-start': 'debugIcon.startForeground',
    '--picker-group-fg': 'pickerGroup.foreground',
    '--pill-active-bg': 'modernTab.activeBackground',
    '--pill-active-fg': 'modernTab.activeForeground',
    '--pill-hover-bg': 'modernTab.hoverBackground',
    '--pill-hover-fg': 'modernTab.hoverForeground',
    '--status-bg': 'statusBar.noFolderBackground',
    '--status-fg': 'statusBar.noFolderForeground',
    '--status-item-hover': 'statusBarItem.hoverBackground',
    '--status-item-active': 'statusBarItem.activeBackground',
    '--status-focus': 'statusBar.focusBorder',
    '--status-item-focus': 'statusBarItem.focusBorder',
    '--scrollbar': 'scrollbarSlider.background',
    '--scrollbar-hover': 'scrollbarSlider.hoverBackground',
    '--scrollbar-active': 'scrollbarSlider.activeBackground',
    '--scrollbar-shadow': 'scrollbar.shadow',
    '--menu-bg': 'menu.background',
    '--menu-border': 'menu.border',
    '--menu-separator': 'menu.separatorBackground',
    '--focus': 'focusBorder',
    '--sash-grip': 'modernSash.gripForeground',
    '--activity-focus-fg': 'activityBar.foreground',
    # (High Contrast's outlines: none in Dark+ and Light+)
    '--contrast-border': 'contrastBorder',
    '--contrast-active-border': 'contrastActiveBorder',
}

# Syntax colours (the Output view's log lines, VS Code's `log` grammar): token -> TextMate scope. VS Code takes
# these from the theme's tokenColors, not from its workbench colours, so they are read from the theme files in VS Code's
# source (VSCODE_SOURCE, default the reference checkout); the Dark+ ones were measured live too (2026-12-12).
SYNTAX = {
    '--log-date': 'comment',  # log.date, log.verbose
    '--log-info': 'markup.inserted',
    '--log-warning': 'markup.deleted',
    '--log-debug': 'markup.changed',
    '--log-constant': 'constant.language',
    '--log-string': 'string',
}

# The text editor's (Monaco, src/lib/editor): the workbench colours it draws with, by the start of their id, and its token
# names -> the scope VS Code's grammars give the same text. (Monaco's own tokenizers name fewer things than TextMate's.)
EDITOR_COLOURS = ('contrast', 'disabledForeground', 'editor', 'errorForeground', 'focusBorder', 'foreground', 'icon',
                  'input', 'keybindingLabel', 'list', 'menu', 'pickerGroup', 'quickInput', 'scrollbar', 'textLink',
                  'toolbar', 'widget')
EDITOR_BASES = {'dark-plus': 'vs-dark', 'light-plus': 'vs', 'dark-hc': 'hc-black', 'light-hc': 'hc-light'}
EDITOR_TOKENS = {
    'comment': 'comment',
    'string': 'string',
    'number': 'constant.numeric',
    'keyword': 'keyword',
    'tag': 'entity.name.tag',
    'metatag': 'entity.name.tag',
    'attribute.name': 'entity.other.attribute-name',
    'attribute.value': 'string',
    'attribute.value.xml': 'string.quoted.double.xml',
    'delimiter.xml': 'punctuation.definition.tag',
    'delimiter.html': 'punctuation.definition.tag',
    'string.key.json': 'support.type.property-name.json',
    'string.value.json': 'string',
    'keyword.json': 'constant.language.json',
    'metatag.ini': 'entity.name.section.group-title.ini',
    'key': 'keyword.other.definition.ini',
    'type.yaml': 'entity.name.tag.yaml',
}
SOURCE = Path(os.environ.get('VSCODE_SOURCE', r'F:\Reference\vscode-1.146.0')) / 'extensions' / 'theme-defaults' / 'themes'
THEME_FILES = {'dark-plus': 'dark_plus.json', 'light-plus': 'light_plus.json', 'dark-hc': 'hc_black.json',
               'light-hc': 'hc_light.json'}


def jsonc(text: str):
    """A theme file (JSON with comments and trailing commas)."""
    out, i, in_string = [], 0, False
    while i < len(text):
        c = text[i]
        if in_string:
            out.append(c)
            if c == '\\':
                out.append(text[i + 1])
                i += 1
            elif c == '"':
                in_string = False
        elif c == '"':
            in_string = True
            out.append(c)
        elif text.startswith('//', i):
            while i < len(text) and text[i] != '\n':
                i += 1
            continue
        elif text.startswith('/*', i):
            i = text.index('*/', i) + 2
            continue
        else:
            out.append(c)
        i += 1
    return json.loads(re.sub(r',(\s*[}\]])', r'\1', ''.join(out)))


def token_rules(file: str) -> list:
    """A theme file's tokenColors, after those of the file it includes."""
    d = jsonc((SOURCE / file).read_text(encoding='utf-8'))
    return (token_rules(d['include']) if d.get('include') else []) + d.get('tokenColors', [])


def scope_colour(name: str, scope: str):
    """The foreground the theme gives `scope`: the rule with the longest matching selector (TextMate's rank), the
    later one on a tie."""
    best = None
    for rule in token_rules(THEME_FILES[name]):
        selectors = rule.get('scope') or []
        for sel in (x.strip() for s in ([selectors] if isinstance(selectors, str) else selectors) for x in s.split(',')):
            if (scope == sel or scope.startswith(sel + '.')) and 'foreground' in rule.get('settings', {}):
                if best is None or len(sel) >= best[0]:
                    best = (len(sel), rule['settings']['foreground'])
    return rgba(best[1]) if best else None


# A colour a theme leaves unset (High Contrast leaves fills empty and outlines instead): VS Code draws nothing there,
# so it is transparent - except these text colours, which fall back to another token's (the text keeps its colour).
UNSET_FALLBACK = {
    '--fg-side-title': '--fg',
    '--list-selected-fg': '--fg',
    '--title-fg': '--title-fg',  # (window-inactive: the title stays as it is)
    '--status-focus': '--focus',  # (Dark HC sets none: the focus ring's colour)
    '--status-item-focus': '--focus',
}
TRANSPARENT = (0, 0, 0, 0.0)


def rgba(v: str) -> tuple[int, int, int, float] | None:
    """A CSS colour as (r, g, b, a), or None (not a colour)."""
    v = ' '.join(v.split()).lower()
    if v == 'transparent':
        return (0, 0, 0, 0.0)
    m = re.fullmatch(r'#([0-9a-f]{3,8})', v)
    if m:
        h = m.group(1)
        if len(h) in (3, 4):
            h = ''.join(c * 2 for c in h)
        r, g, b = (int(h[i:i + 2], 16) for i in (0, 2, 4))
        a = int(h[6:8], 16) / 255 if len(h) == 8 else 1.0
        return (r, g, b, a)
    m = re.fullmatch(r'rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)\s*(?:,\s*([\d.]+)\s*)?\)', v)
    if m:
        return (int(m.group(1)), int(m.group(2)), int(m.group(3)), float(m.group(4)) if m.group(4) else 1.0)
    return None


def css(c: tuple[int, int, int, float]) -> str:
    r, g, b, a = c
    return f'#{r:02x}{g:02x}{b:02x}' if a >= 0.999 else f'rgba({r}, {g}, {b}, {round(a, 3):g})'  # (:g: 0, not 0.0, as Prettier writes it)


def mix(fg, bg, amount: float):
    """`amount` of fg over an opaque bg (VS Code's Color.blend for an opaque result)."""
    return tuple(round(fg[i] * amount + bg[i] * (1 - amount)) for i in range(3)) + (1.0,)


# Tokens computed from others (their formula holds in every theme): name -> (formula, its source).
def toward_contrast(bg, amount: float):
    """Chromium's BlendTowardMaxContrast as a translucent layer: white over a dark colour, black over a light one."""
    lum = sum(c * w for c, w in zip(bg[:3], (0.2126, 0.7152, 0.0722))) / 255
    return (255, 255, 255, amount) if lum < 0.5 else (0, 0, 0, amount)


DERIVED = {
    # (the editor tab hovered: 6 % of the foreground over the strip; measured live in Dark+, see app.css)
    '--tab-hover-bg': (lambda t: mix(t['--fg'], t['--tabs-strip'], 0.06), 'mix(--fg 6 %, --tabs-strip)'),
    # Windows' caption buttons, drawn by Chromium (app.css: measured 2026-11-15): the title bar blended toward the
    # most contrast by 34/255 hovered and 65/255 pressed; the close button's red is Windows' own.
    '--window-button-hover': (lambda t: toward_contrast(t['--shell'], 0.133), 'toward contrast 34/255 over --shell'),
    '--window-button-pressed': (lambda t: toward_contrast(t['--shell'], 0.255), 'toward contrast 65/255 over --shell'),
    '--close-hover': (lambda t: (232, 17, 35, 1.0), "Windows' #E81123"),
    '--close-pressed': (lambda t: (232, 17, 35, 0.6), "Windows' #E81123 at 60 %"),
    '--close-hover-fg': (lambda t: (255, 255, 255, 1.0), 'white'),
}


# The app's states with colours of their own (app.css's `:root.<state>` blocks): state classes -> token -> VS Code id.
# (`window-inactive`: the window lost focus, the frame dims; `has-game`: a game is set up, the status bar turns from
# VS Code's "no folder" purple to its blue; `game-running`: its debugging orange.)
STATES = {
    'window-inactive': {'--shell': 'modernUI.inactiveShellBackground', '--title-fg': 'titleBar.inactiveForeground'},
    'has-game': {'--status-bg': 'statusBar.background'},
    'window-inactive.has-game': {'--status-bg': 'statusBar.inactiveBackground'},
    # (a game running: the status bar is VS Code's while debugging, also in an inactive window)
    'has-game.game-running': {'--status-bg': 'statusBar.debuggingBackground', '--status-fg': 'statusBar.debuggingForeground'},
}


def block(selector: str) -> dict[str, str]:
    """The custom properties of one of app.css's rule blocks (`:root {`, `:root.has-game {`)."""
    s = APP_CSS.read_text(encoding='utf-8')
    at = s.index('\n' + selector + ' {') + 1
    body = s[at:s.index('\n}\n', at)]
    return {n: ' '.join(v.split()) for n, v in re.findall(r'(--[\w-]+):\s*([^;]+);', body, re.S)}


def app_tokens() -> dict[str, str]:
    return block(':root')


def state(name: str, cls: str, base: dict[str, tuple] | None = None) -> tuple[dict[str, tuple], list[str]]:
    dump = json.loads((DUMPS / f'{name}.json').read_text(encoding='utf-8'))
    out, missing = {}, []
    for tok, vid in STATES[cls].items():
        v = dump.get('--vscode-' + vid.replace('.', '-'))
        if v is None:
            missing.append(f'{cls} {tok} ({vid})')
            out[tok] = base[UNSET_FALLBACK[tok]] if base and tok in UNSET_FALLBACK else TRANSPARENT
        else:
            out[tok] = rgba(v)
    return out, missing


def theme(name: str, app: dict[str, str]) -> tuple[dict[str, tuple], list[str]]:
    dump = json.loads((DUMPS / f'{name}.json').read_text(encoding='utf-8'))
    out, missing = {}, []
    for tok, vid in TOKENS.items():
        v = dump.get('--vscode-' + vid.replace('.', '-'))
        if v is None:
            missing.append(f'{tok} ({vid})')
        out[tok] = rgba(v) if v is not None else TRANSPARENT
    for tok, vid in TOKENS.items():  # (unset text colours: another token's)
        if dump.get('--vscode-' + vid.replace('.', '-')) is None and tok in UNSET_FALLBACK:
            out[tok] = out[UNSET_FALLBACK[tok]]
    for tok, (f, _) in DERIVED.items():
        out[tok] = f({**{k: rgba(v) for k, v in app.items() if rgba(v)}, **out})
    for tok, scope in SYNTAX.items():
        out[tok] = scope_colour(name, scope) or out['--editor-fg']
        if scope_colour(name, scope) is None:
            missing.append(f'{tok} ({scope})')
    return out, missing


def close(a, b) -> bool:
    return a is not None and b is not None and all(abs(a[i] - b[i]) <= 1 for i in range(3)) and abs(a[3] - b[3]) <= 0.012


app = app_tokens()
colours = {k: v for k, v in app.items() if rgba(v) is not None}
unmapped = [k for k in colours if k not in TOKENS and k not in DERIVED and k not in SYNTAX]
dark, missing = theme('dark-plus', app)
diffs = [(k, app[k], css(dark[k])) for k in dark if k in colours and not close(rgba(app[k]), dark[k])]
print(f'{len(colours)} colour tokens in app.css; {len(TOKENS)} mapped to VS Code, {len(DERIVED)} derived, {len(SYNTAX)} syntax')
for k in unmapped:
    print(f'  NOT MAPPED   {k}: {app[k]}')
for m in missing:  # (unset in Dark+: app.css must say transparent / the fallback, which the comparison checks)
    print(f'  (unset in Dark+: {m})')
for k, a, g in diffs:
    print(f'  DIFFERS      {k}: app.css {a}, from VS Code {g}')
for cls in STATES:  # (the state blocks too)
    have = block(':root.' + cls)
    got, miss = state('dark-plus', cls)
    missing += miss
    for k, v in got.items():
        if not close(rgba(have.get(k, '')), v):
            diffs.append((f':root.{cls} {k}', have.get(k), css(v)))
            print(f'  DIFFERS      :root.{cls} {k}: app.css {have.get(k)}, from VS Code {css(v)}')
if unmapped or diffs:
    print('Dark+ does not reproduce app.css: nothing written.')
    sys.exit(1)
print('Dark+ reproduces app.css.')
if '--check' in sys.argv:
    sys.exit(0)

blocks = []
for name in THEMES:
    t, miss = theme(name, app)
    if miss:
        print(f'{name}: unset in VS Code (transparent or its fallback): {", ".join(m.split(" ")[0] for m in miss)}')
    lines = '\n'.join(f'  {k}: {css(v)};' for k, v in t.items())
    blocks.append(f":root[data-theme='{name}'] {{\n{lines}\n}}")
    for cls in STATES:  # (after the theme's block, more specific: they win in their state)
        got, miss = state(name, cls, t)
        if miss:
            print(f'{name}: unset in VS Code (transparent or its fallback): {", ".join(miss)}')
        if got:
            lines = '\n'.join(f'  {k}: {css(v)};' for k, v in got.items())
            blocks.append(f":root[data-theme='{name}'].{cls} {{\n{lines}\n}}")
for name in ['dark-plus', *THEMES]:  # (the preview cards' colours, last: a card inside a themed window keeps its own)
    t, _ = theme(name, app)
    lines = '\n'.join(f'  {k}: {css(t[k])};' for k in PREVIEW)
    blocks.append(f"[data-theme-preview='{name}'] {{\n{lines}\n}}")
OUT.write_text('/* Generated by tools/themes/gen_themes.py from VS Code\'s own colours (tools/parity/out/themes): do not edit.\n'
               '   Dark+ is app.css\'s :root; each theme here sets the same tokens, and every theme\'s preview card its own few. */\n' + '\n'.join(blocks) + '\n',
               encoding='utf-8', newline='\n')
print(f'wrote {OUT.relative_to(ROOT)} ({", ".join(THEMES)})')


def editor_theme(name: str) -> dict:
    """The text editor's theme, as Monaco's defineTheme takes it."""
    dump = json.loads((DUMPS / f'{name}.json').read_text(encoding='utf-8'))
    ids = {k.removeprefix('--vscode-').replace('-', '.'): rgba(v) for k, v in dump.items()}
    hexed = {k: '#' + ''.join(f'{round(x):02x}' for x in (*c[:3], *([c[3] * 255] if c[3] < 0.999 else [])))
             for k, c in sorted(ids.items()) if c and k.startswith(EDITOR_COLOURS)}
    text = ids['editor.foreground']
    rules = [{'token': tok, 'foreground': hexed_rule(scope_colour(name, scope) or text)} for tok, scope in EDITOR_TOKENS.items()]
    return {'base': EDITOR_BASES[name], 'inherit': True, 'rules': rules, 'colors': hexed}


def hexed_rule(c) -> str:
    return ''.join(f'{round(x):02x}' for x in c[:3])


EDITOR_OUT.parent.mkdir(exist_ok=True)
EDITOR_OUT.write_text(
    "/* Generated by tools/themes/gen_themes.py from VS Code's own colours: do not edit. The text editor's themes, by the\n"
    "   name in <html data-theme> (Dark+: none there). */\n"
    "import type { editor } from 'monaco-editor/editor/editor.api.js';\n\n"
    'export const EDITOR_THEMES: Record<string, editor.IStandaloneThemeData> = '
    + json.dumps({n: editor_theme(n) for n in EDITOR_BASES}, indent=2) + ';\n', encoding='utf-8', newline='\n')
os.system(f'npx prettier --write "{EDITOR_OUT}"')
print(f'wrote {EDITOR_OUT.relative_to(ROOT)}')
