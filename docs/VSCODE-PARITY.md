# VS Code parity

Stroma's interface is VS Code's, rebuilt from its source. This file lists, per part, the values and behaviour to
match and where they come from, and tracks what is done. Audited on 2026-11-14 against **VS Code 1.146.0** (commit
`69047191`), the version the reference machine runs, with its defaults: **Modern UI on** (density default, view
headers not uppercase, editor tabs **connected**, frosted glass on), theme **Dark+**, Windows 11, custom title bar.

Source paths are relative to `src/vs/` of microsoft/vscode at that commit. Colours are resolved for Dark+
(`extensions/theme-defaults/themes/dark_plus.json` → `dark_vs.json`, then the colour registry defaults). Size tokens
come from `platform/theme/common/sizes/baseSizes.ts`: spacing `sizeNN` = NN/10 px, corner radius small 4, medium 6,
large 8, stroke 1. VS Code's code is MIT licensed; rules taken from it are credited in `THIRD_PARTY_NOTICES.md`.

Method for every part: read the source, port its rules and logic, then check against a capture of the running VS Code.

**VS Code 1.147.0** (commit `8a14f0cc`, the reference machine's version since 2026-11-19) was reviewed against 1.146
for every part listed here (Modern UI, floating panels, menus, menu bar, quick input, lists, scrollbars, hovers,
notifications, find, sash, status bar, title bar, the colour and size registries, `filters.ts`): nothing
changes what Stroma shows with these defaults. 1.147's changes there are horizontal pane tab strips (Panel and side
bar headers with several views; Stroma's activity bar is vertical, which 1.147 leaves as it was), per-area corner
radius and `panels.spacing` settings whose defaults are the old values, high-contrast menu outlines, an open menu
lifted above the quick input (z-index 2575), status bar items keeping Enter / Space from other keybindings, an empty
query matching as `{0,0}` in `filters.ts` (no visible difference), and codicons 0.0.46-51 (below). The values in
this file still cite 1.146's lines; they hold for 1.147.

**VS Code 1.150.0** (commit `c1c08d4b`, the reference machine's version by 2026-12-12; fetched into the same
reference folder): every theme colour Stroma maps was read again from the sandbox (`theme_dump_bg.py`) and none
changed. The Settings editor below was measured on 1.150. The rest of the parts haven't been reviewed against 1.150
yet; its Modern UI folder changed (edge scrollbars, sidebar colours, tests), which is a review of its own.

## Icons

- Codicons at VS Code's own version, `@vscode/codicons` **0.0.46-51** (1.147's `package.json`; 1.146 had -49, and
  only the VS Code and Insiders logo glyphs changed); the font file is
  byte-identical to the one VS Code ships. An older font draws some glyphs smaller (the close icon at 8 px instead of 12) and others differently (regex): keep the version in step with VS Code.

## Shared tokens

| Token                                                                | Value                                                                                                                                                | Source                                                             |
| -------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------ |
| Title bar / frame (shell)                                            | `#3C3C3C`, inactive window `#323233`                                                                                                                 | `workbench/common/theme.ts:781`, `dark_vs.json:27`                 |
| Title bar text                                                       | `#CCCCCC`, inactive `#CCCCCC99`, and the title bar's children at opacity .6 when inactive                                                            | `theme.ts:767,774`, `titlebarpart.css:150`                         |
| Card border (`surface.border`, `editor.border`, activity bar border) | `#252526`                                                                                                                                            | `dark_vs.json:44,47`, `theme.ts:696`                               |
| Side bar / widget background                                         | `#252526`                                                                                                                                            |                                                                    |
| Editor background                                                    | `#1E1E1E`                                                                                                                                            |                                                                    |
| Toolbar hover / pressed                                              | `#5A5D5E50` / that lightened by .1                                                                                                                   | `editorColors.ts:350`, `workbench/browser/media/style.css:355-363` |
| Focus border                                                         | `#007FD4`                                                                                                                                            | `baseColors.ts:37`                                                 |
| Disabled foreground                                                  | `#CCCCCC80`                                                                                                                                          | `baseColors.ts:21`                                                 |
| Description foreground                                               | `rgba(204,204,204,.7)`                                                                                                                               |                                                                    |
| Widget border                                                        | `#303031`                                                                                                                                            | `dark_vs.json:37`                                                  |
| Shadows                                                              | `--shadow-lg: 0 0 12px rgba(0,0,0,.14)`, `--shadow-xl: 0 0 20px rgba(0,0,0,.15)`                                                                     | `workbench/browser/media/style.css:60`                             |
| Frosted glass                                                        | `color-mix(in srgb, <background> 80%, transparent)` + `backdrop-filter: blur(12px)` on `::before`; solid while Windows' transparency effects are off | `contrib/modernUI/browser/media/frostedGlass.css`                  |
| Font                                                                 | `"Segoe WPC","Segoe UI",sans-serif`, 13px, line-height 1.4em                                                                                         | `workbench/browser/media/style.css:18,48-50`                       |

- Checked live 2026-11-19 (`tools/parity/checks/tokens_bg.py`: every colour token in app.css against the sandbox's
  `--vscode-*` value of the colour its comment names; inactive-window colours count, as a check runs unfocused, and an
  inactive status bar is compared as drawn): all 82 colour tokens match (to a level per channel, 1 % of alpha: hex
  alphas round differently). `modernActivityBar.activeBackground` / `hoverBackground` are deprecated names for
  `modernActivityBarItem.*` (theme.ts). Sizes, corners, the gap and the shadows: `--vscode-shadow-lg` / `-xl`,
  `cornerRadius-*`, `spacing-size40` read live, the same.

## Frame and cards

- Gutters 4px at the sides and above the status bar, none under the title bar (`floatingPanels.css:24-29`).
- Cards have a real 1px border (not an outline), radius 8 (`floatingPanels.css:41-55`, `editorBorder.css`).
- Activity bar and side bar are two cards: activity bar 44px border-box, border 1px `#252526` on all sides, radius
  `8 0 0 8` (8 all round with the side bar hidden); side bar border 1px with a transparent left side, radius
  `0 8 8 0` (`floatingPanels.css:62-69,224-245,265-269,296`).

- Checked live 2026-11-19 (`tools/parity/checks/frame_bg.py`): every gap (4px from the window's edges and between the
  cards; activity bar and side bar joined), each card's corners per side, border, background and no shadow, the
  activity bar 44px wide and the status bar 28px: all match. The title bar is 34px against VS Code's 35 on purpose
  (see app.css: Windows draws its border over VS Code's top row).

## Title bar

- 35px from the window's top edge, where Windows draws its 1px border over it; Stroma's page starts below that border,
  so `--title-height` is 34px and every row below lines up (checked live: both windows' top rows read border, 34 rows of
  `#3C3C3C`, the card's edge). Columns left/right `width 20%; flex-grow 2`, centre `width 60%; max-width fit-content; margin 0 10px`;
  line-height 22 (`titlebarpart.css:43-98`).
- Menus: `padding 0 8px; border-radius 5px`, height 22, hover/open/keyboard-focus `#5A5D5E50` (hover only while the
  menu bar has no focus), keyboard focus 1px `#007FD4` outline offset -1 (`menubar.css:25-57`,
  `menubarControl.css:44-57`). Alt focuses the menu bar with mnemonics; Left/Right, Down/Enter; hovering another title
  while one is open switches.
- Command center: back / forward (22×22, padding 3, radius 4, hover `#5A5D5E50`, disabled colour `#CCCCCC80`), gap 4;
  the box `height 22; width 38vw; max-width 600; margin 0 6px; radius 6; border 1px rgba(204,204,204,.2); background
rgba(255,255,255,.05)`, hover `.08` / border `.3`; inside, centred: `codicon-search` 14px opacity .8 margin `auto 3px`
  - label (ellipsis); inactive window: border `rgba(204,204,204,.15)` (`titlebarpart.css:136-251`,
    `theme.ts:827-874`). Click opens the quick pick.
- Layout toolbar: `padding-right 4px`, buttons as the arrows.
- What VS Code 1.146 actually shows there (checked by capture): the chat agents' status pill in compact mode
  (`chat/browser/agentSessions/experiments/media/agenttitlebarstatuswidget.css` + `modernUI/commandCenter.css`):
  transparent at rest with the command center's border, `padding 0 10px`, the label on the left at opacity .6, no
  search icon; no hover fill (the pill's `:hover` fill loses to Modern UI's `transparent !important`, checked live:
  only the hand cursor and the tooltip). Stroma shows the game's name where VS Code shows the
  workspace's, and leaves out the agent status icons.
- Window controls: Windows' own caption buttons as VS Code shows them (through Chromium), measured live with
  `tools/parity/checks/titlebar.py`: 46 x 33px from the window's top edge; hover `#3C3C3C` blended toward white by
  34/255 (86), pressed by 65/255 (110); close `#E81123`, pressed at 60%; the hover fades in over ~150ms (ease-out)
  and goes at once; the glyph stays `#CCCCCC` (white on the close red). Pointer: the arrow.
- Windows 11's layouts over Maximize (VS Code has them from Windows' own buttons, `titleBarOverlay`): a window of nothing
  over the page's button answers Windows' `WM_NCHITTEST` with `HTMAXBUTTON` (`maximize_button.rs`, as Windows Terminal
  does), takes the click and tells the page when to draw the button hovered or pressed. Not seen on Windows 11 yet.
- Checked live with the tool (2026-11-15): bar `#3C3C3C`; menu title hover 38 x 22 at the same row, fill
  69,70,70, rounded; the search box has no hover fill, hand pointer; layout toggle hover box and tooltip identical.
- Right-click (checked live): on the empty bar, Windows' own window menu at the pointer (Restore greyed and Maximize
  default while not maximised); on the app icon, the same below it; on a menu title or the back / forward arrows, the
  title bar menu (Menu Bar, Command Center, Navigation Controls, Layout Controls; VS Code adds its agent and browser
  items, and Configure Keybinding on the arrows); on a layout button, its own menu (Hide '...', Toggle ...); on the
  search box and the window buttons, nothing.
- Layout controls (checked by `layout_bg.py`, 1.146): Toggle Primary Side Bar (Ctrl+B), Toggle Panel (Ctrl+J), Toggle
  Secondary Side Bar (Ctrl+Alt+B), in VS Code's order and places from the window's right edge, 22x22, 26px apart; each
  icon its `-off` glyph while its part is hidden, `aria-pressed` while shown; Customize Layout... before them.
- Inactive window (checked live): only the title bar's 0.6 opacity dims; the search box keeps its active border
  (`rgba(204,204,204,.2)`) and label colour (`#CCCCCC` at .6), so it reads border 69, label 105 over `#323233`.
- Pressed toolbar button: `toolbar.activeBackground` = the hover colour lightened by 10%, same alpha
  (`rgba(99,102,104,.314)`, 72 over `#3C3C3C`). Alt alone: access letters underlined, the first title focused (ring).

## Update button (title bar)

- Its own toolbar before the layout buttons, 4px from them (`titlebarpart.css:415-418`); 22px high, padding `0 8px`,
  12px, radius 4, 1px border; "Update" (available / downloaded / ready) as a primary button `#0E639C` (hover `#1177BB`),
  "Downloading..." / "Installing..." with a 1px line 1px under the label, `#0E70C0` up to the percentage and at 25 %
  after it, "Checking..." / "Restarting..." with a moving line (1.5s); clicking downloads, installs or restarts by state
  (`contrib/update/browser/updateTitleBarEntry.*`).
- Not as VS Code: a background download shows too (VS Code shows only one the user asked for), and a failed one leaves
  "Update" to try again (VS Code goes back to nothing). On a slow connection an update was found and nothing to see.
- Check for Updates... (then Download Update / Restart to Update, by state) is in the Manage and the Help menu, and in
  the palette.
- Checked against VS Code's own markup in the sandbox's update toolbar (its CSS, live): boxes 56.8 × 22 ("Update") and
  96.6 × 22 ("Downloading..."), colours, border, progress line, the gap. VS Code can't be given a real update without
  editing its install's `product.json`, which the user's VS Code shares.

- Not checkable live: VS Code shows the button only while a real update is pending, and the sandbox can't fake one.
  Its values and states are from the source (above); "Developer: Simulate Update" walks Stroma's through them.

## Menus

- `base/browser/ui/menu/menu.ts` (getMenuWidgetCSS), checked against VS Code's File menu: frosted glass over
  `menu.background #252526`, border `#454545` 1px, radius 8, shadow-lg on context menus only (menu bar drop-downs have none: `menubar.ts:1021`, `menu.ts:1376-1395`, checked live), padding `4px 0`, min-width 160, 13px; items 24
  high, `margin 0 4px`, radius 6, label `padding 0 2em`, shortcut `padding 0 2em` 13px at .7 (its column in every row, empty too: the menu's width
  counts its 52px; measured live 1.150 on the status bar's, the panel tab's and the Output gear's menus); hover / keyboard focus
  in the list hover colour `#2A2D2E` (as captured; text stays `#CCCCCC`); separators 1px `#454545`, `margin 5px 0`;
  check column 2em; opens with `scale(.97) -> 1` over 250ms `cubic-bezier(0.22,1,0.36,1)` (Modern UI's
  frosted-glass-menu-motion-open on the glass layer and the content alike), growing from the corner at its anchor (the
  context view's `left` / `right`, `top` / `bottom`: a menu placed above its anchor from its bottom edge, one placed
  left of it or right-aligned from its right edge); submenus show at once (`.monaco-submenu` has no motion), all
  measured live 1.150.
  Checked in the background (`tools/parity/checks/menus_bg.py`, 2026-11-15): items x 5, 24px, radius 6, label padding
  26px; separators 1px `#454545` with 5px around; hover 43,45,46; pointers arrow on titles, hand on items. Keys: Down /
  Up from nothing go to the first / last item and wrap; Home / End; Right / Left open the next menu with its first
  item highlighted; Escape returns to the title, Escape again gives the focus back to what had it before the menu bar.
  Right-click menus are anchored to a 2px box at the pointer: below and right of it, flipping left / above when they
  don't fit (layout2d); menu-bar drop-downs open below their title. Cursor: the hand on items,
  the arrow on disabled ones (menu.ts:1187-1196) and on the menu bar's titles (menubar.css:29), checked live.
- Submenus (`menu.ts` SubmenuMenuActionViewItem), checked live against View > Appearance
  (`tools/parity/checks/accounts_bg.py`, 2026-12-12): `chevron-right` (`menu-submenu`) at the row's right end, 16px,
  `padding 0 1.8em`, the glyph `margin-right -20px`, .7 (.4 disabled); hovering opens one after 250ms, a click, Right or
  Enter at once (from the keyboard with its first item highlighted); Left / Escape close it back to its item, and the
  focus staying out of it closes it after 750ms. It opens at the menu's inner edge (4px right of the item), its top
  4px above the item's; left of it / bottom-aligned when it doesn't fit (`calculateSubmenuMenuLayout`). The item whose
  submenu is open stays highlighted. Submenus nest (View > Appearance > Activity Bar Position): a press anywhere in
  the open menus is inside them.
- View > Appearance (`layoutActions.ts`, checked live 2026-12-12): Full Screen, Menu Bar, Primary Side Bar, Secondary
  Side Bar, Status Bar, Panel (ticked while shown, with their keys), then Activity Bar Position (Default / Hidden), and
  last Zoom In, Zoom Out and Reset Zoom (a level is a fifth larger, `window.zoomLevel`; kept in State.toml). VS Code's
  Zen Mode, Centered Layout and its editor items aren't there. After Panel: Move Primary Side
  Bar Right (Left while it is right), then Activity Bar Position, Panel Position (Top, Left, Right, Bottom) and Align
  Panel (Center, Justify, Left, Right).
- Menus that don't fit go into a last one, "..." (`menubar.ts` updateOverflowAction): the search box gives way first.
- The menu bar opens a menu on click and switches on hover while one is open; Left / Right move between menus. The
  title bar's right-click menu: Menu Bar / Command Center / Layout Controls toggles (Alt+Space keeps Windows' own
  window menu).

- Open motion (`menu.ts` 1749-1785): the container stays still; its glass layer (`::before`) and its content (the
  border and shadow on `.monaco-menu`) each scale 0.97 to 1 over 250ms from the anchor corner. Scaling the whole card
  drew its 1px border faint (column value 42 against 69) until the end: measured frame by frame, now 69 from the first
  frame, as VS Code's.
- Menu buttons (`dropdown.ts` BaseDropdown; `lib/menubutton.ts`): every "...", Manage, Accounts, Settings' gear and
  filter, Output's gear and the notification centre's open their menu on the press (measured live: VS Code's side bar
  "..." draws 62ms into a 120ms press), and a press while it is open closes it; Enter / Space open it with the first
  item highlighted. A row's Manage gear (the Extensions view's action) and "Additional Views" open on the click, as
  VS Code's do. Right-click menus open on the release (`contextmenu`), as VS Code's: both draw in the first frame
  after it, and a right-click elsewhere while one is open closes it on the press and opens the new one on the release.

## Activity bar

- The highlight box: 32px, 2px in from the left AND the top (activityBar.css says `top: 0`, but VS Code draws it 2px down: box 2..33 in the 36px item, centred on the icon; measured live 2026-11-19, `tools/parity/checks/activity_centre_bg.py`).

- Items 36×36, 8 apart, icon 24px; content shifted 3px left, 3px top margin (`activitybarPart.ts:55-71`,
  `floatingPanels.css:326-346`).
- Indicator box 32×32 at the top of the item, left 2, radius 4; checked `#1E1E1E` with icon `#CCCCCC`; hover on an
  unchecked item `#1E1E1E66` with icon `#CCCCCC`; rest icon `#FFFFFF66` (`modernUI/activityBar.css:17-45`).
- Keyboard focus: icon `#FFFFFF` and a 2px left bar `#007FD4`; checked + focus-visible: 1px outline
  (`activityaction.css:68-100`). Up/Down/Home/End move without wrapping; Right, or Down on the last view, goes to the
  bottom group, and Up/Left from its first item back to the last view (`activitybarPart.ts:575-597`); Enter/Space
  activate; a second click within 300ms is ignored. Clicking the open view hides the side bar, and then no item is
  checked (checked live).
- Badge: top 18, right 3, `min-width 8; height 16; line-height 16; padding 0 4px; radius 20`, 10px/400, `#007ACC` /
  `#FFFFFF`.
- Accounts (#32, `globalCompositeBar.ts` AccountsActivityActionViewItem) above Manage: `codicon-account`, or the
  account's picture (`img.accounts-avatar`, 1em round, no referrer; the icon back when it fails to load). Its menu
  opens as Manage's: "Loading..." (disabled) until known; signed out, Sign In to Nexus Mods... | What Signing In Is For, Open
  Nexus Mods. **Different on purpose** (#131): VS Code puts each account's entries into a submenu, as it can have several;
  Stroma has one, so they stand in the menu itself: "<name> · Free" or Premium (disabled), Account Status... | Open Nexus Mods
  Profile, Tracked Mods | Sign Out, confirmed first ("Sign out of '<name>'?", &Sign Out: `signOutOfAccountAction.ts`). With no
  request left "Requests Used Up for Now..." comes first. Without a client id the sign-in is GitHub's personal-access-token flow (`flows.ts` PatFlow): a modal
  ("Continue to ...", detail, the continue button), the token page in the browser, an input box with a prompt that
  stays open meanwhile (`ignoreFocusOut`). Ours masks the key (`password`), at the user's wish.
- Sign-in requested (`authenticationExtensionsService.ts`): when Nexus refuses the kept sign-in (a 401, at start or
  any later request), the Accounts item gets VS Code's number badge ("1", the gear's look), its title "Accounts - Sign
  in requested", and the menu "Sign In Again... (1)" at its top (VS Code's "Sign in with {0} to use {1} (1)", under the
  accounts there). No notification (the user's choice). The next accepted request clears it. The browser
  sign-in waits in a notification, "Signing in to Nexus Mods...", whose Cancel ends it (VS Code's GitHub sign-in's
  "Signing in to github.com..."); cancelled, nothing more is said.
- Every item has its "View: Show ..." command, in the View menu in the bar's order (VS Code's View menu lists its
  views so): Explorer Ctrl+Shift+E, Conflicts Ctrl+Shift+F (the Search view's key: it is laid out as Search), Tools
  Ctrl+Shift+D, Collections Ctrl+Shift+X; Mods, Downloads and Saves & Settings without a key (VS Code's views beyond
  its five have none), bindable on the Keyboard Shortcuts page. After them the Nexus Mods tab, Browse Nexus Mods.

## Side bar and sections

- Title 32px, padding `0 4px`; label padding-left 8, 12px/600, `#BBBBBB`, not uppercase; actions padding-left 4,
  items 4 apart (last 0), 22×22 radius 4, always visible (`padding.css:51-104`, `fontRamp.css:63-66`).
- Section header: 28px, `margin 0 4px; padding-left 4px; radius 4`, background `#252526`, no hover tint in the side bar (paneHeaders.css:82-87 outranks its 98-101 hover rule: checked live), text
  `#CCCCCC` 12px/600, not uppercase; separator `::before` 1px `#CCCCCC33` from 4 to 4 inside the header, none on the
  first; chevron 16px, swapped (right / down), `margin 0 2px`, `translateY(1px)` when open; actions only when open and
  the pane is hovered or focused, 20×20 radius 4, 4 apart; mouse focus has no ring, keyboard ring offset -2
  (`paneview.css:25-84`, `paneHeaders.css:37-119`). Enter/Space toggle, Left/Right collapse/expand, Up/Down move;
  open/close animates 0.15s on CSS `ease-out` (cubic-bezier(0, 0, .58, 1); `lib/easing.ts`, not Svelte's `cubicOut`).
- Default width 300, minimum 170; dragging below it snaps the side bar closed, and it opens again at the width from before the drag; double-click resets to 300.
- Checked in the background (`tools/parity/checks/sidebar_bg.py`, 2026-11-15): activity bar items, indicator and
  icon colours (rest, hover, checked), pointers; side bar title, label and actions; section headers (box, separator,
  chevron, title, actions, no hover tint); the sash (place, pointer, highlight colour and delay).
- A view being read (`components/LoadState.svelte`): VS Code's progress line along its top (`viewPane.ts`
  `getProgressIndicator`, `progressbar.css`: 2 px, `progressBar.background`, a bit running across in 4 s), shown after
  800 ms. A failure is told in the view as VS Code's editors do (`editorPlaceholder.ts`): the reason and Try Again.

## Secondary Side Bar (#32)

- VS Code's auxiliary bar (`browser/parts/auxiliarybar/auxiliaryBarPart.ts`, `auxiliaryBarPart.css`; Stroma's
  `Panel.svelte` in the `secondary-place` after the editor, checked by `layout_bg.py` against 1.146, 2026-12-12): a
  card right of the editor, 4px from the window's edge and the status bar, right under the title bar; 1px border,
  8px corners, `sideBar.background` (`#252526`, card and border alike); hidden at first, 300px by default (the card
  296: it takes the window-edge gap, see Customize Layout)
  (`auxiliaryBar.size`), at least 170 (`minimumWidth`), dragged under half that it closes; its sash on its left edge
  (w-resize while it can only grow). Title strip 32px, kept with no views; the view's actions, a 1px separator, then
  Maximize Secondary Side Bar (codicon screen-full; pressed and "Restore Secondary Side Bar" while maximized) and Hide
  Secondary Side Bar (codicon close, "Hide Secondary Side Bar (Ctrl+Alt+B)"), 53 and 27px from the card's right edge;
  no separator when the view has no actions. With no views it still opens (Ctrl+Alt+B, checked live with Chat turned
  off in the sandbox) and shows VS Code's empty-part message "Drag a view here to display." (`paneCompositePart.css`:
  centred, 12px margin), with Maximize and Hide alone in the strip. The panel and it hide when their last view goes
  (`paneCompositePart.ts` onDidDeregister: no container with views left hides the part; a download's page closes with
  its game or its archive) and start hidden with none to restore (`layout.ts` initLayoutState).
- Maximized (`layout.ts` setAuxiliaryBarMaximized): it takes the editor's place, the side bar and the panel hidden,
  the activity bar kept; Restore (the button, Ctrl+F4 / Ctrl+W, "View: Restore Secondary Side Bar") gives back what
  showed. Showing the side bar or the panel, or hiding the secondary side bar, restores first. Commands "View:
  Maximize Secondary Side Bar", "View: Restore Secondary Side Bar", "View: Toggle Maximized Secondary Side Bar".
  Checked live 2026-12-13 against the sandbox: every part's box maximized and after each way back. Kept in
  `State.toml` (`[secondary-side-bar]`: visible, width; while maximized `[secondary-side-bar.maximized]`, what
  showed before), as VS Code keeps `auxiliaryBar.size`, `auxiliaryBar.wasLastMaximized` and
  `auxiliaryBar.lastNonMaximizedVisibility`: it opens maximized again and Restore gives the rest back.
- Command "View: Toggle Secondary Side Bar Visibility" (Ctrl+Alt+B; View > Secondary Side Bar, checked while shown),
  and the title bar's "Toggle Secondary Side Bar (Ctrl+Alt+B)" (codicon layout-sidebar-right, `-off` while hidden;
  pressed while shown). Not yet: Views and More Actions, moving it left.

## Dragging views

- View tabs (`compositeBarActions.ts`, `paneCompositeBar.ts`, `dnd.ts`; `lib/viewdrag.svelte.ts`) drag between the
  panel and the secondary side bar and reorder within one. Pointer events, not HTML5 drag and drop (Tauri's file
  drop swallows it in WebView2); a 4px threshold starts it, Escape cancels.
- Insertion line (measured live): 2x24, `#e7e7e7`, 4px down in the 32px tab; at the tab's left -1 between tabs, at 0
  before the first, right -2 after the last. The outer 40% of a tab picks its side, the middle keeps the last side.
  Resting 800ms on a tab opens it (`DelayedDragHandler`).
- An empty part takes the drop on its title and its message (`editorGroup.dropBackground`, rgba(83,89,93,0.5)). A
  part a drop leaves empty hides itself. "View: Reset View Locations" puts every view home. Where views live is kept
  in `State.toml` (`[views]`: each part's containers, and the views of those that changed).
- View containers (`viewDescriptorService.ts`, `viewPaneContainer.ts`; `lib/views.ts`, `ViewPanes.svelte`): a tab
  or activity bar item is a container. Dropped on a container's content, its views join it as panes: the half of the
  pane under the pointer (top / bottom; left / right in the bottom panel) shows the drop overlay
  (`panelSection.dropBackground` / `sideBar.dropBackground`, Dark+ rgba(83,89,93,0.5); min 19x22; after its first
  place it glides, 70ms ease-out: `paneview.css` 147-160), past the last pane the room left takes them at the end.
  One view: no pane header, its actions in the part's title. Several: 28px pane headers, actions on hover or focus,
  a header drags its view out; in the bottom panel they sit side by side (1px `panelSection.border` left of all but
  the first, a line over every header, a folded pane a 28px column), equal shares, a 4px sash between open panes
  (min body 200px across, 120px stacked). The side bar's own containers (Mods, Downloads, Conflicts, Saves & Settings) take
  views among their sections and only move along the activity bar.
- Activity bar drops (`activityaction.css` 11-42, `compositeBarActions.ts`): a container dropped there moves to the
  side bar, a view gets a container of its own (its icon, "Output (Ctrl+Shift+U)" on hover). The line is 2px, the
  bar's width, `activityBar.dropBorder` (#ffffff): at the top of the item it goes before, the bottom of the last;
  the 40% edges force the side. No item hover box and no hovers while dragging; resting 800ms opens an item.
- Tabs that don't fit fold into "Additional Views" (`compositeBar.ts` updateCompositeSwitcher; `fitTabs()`): tabs
  while they fit, the open one always (in place of the one before it), then room for the "..." item (44 in the
  panel, 40 in the secondary side bar), down to the "..." alone. The room is the title less 16, the secondary side
  bar's 1 px border and the toolbars (each item + 4, then 8; at least 50: `layoutCompositeBar`, `getToolbarWidth`);
  Stroma counts the channel picker at its full 170. The item: 28 x 32, padding 0 6px, a 16 px `codicon-more` in
  `icon.foreground`, on hover the foreground and a 24 x 24 pill at (2, 4), radius 4, in `modernTab.hoverBackground`;
  its menu, from its bottom-left corner, lists the folded views, the open one checked. Measured live (1.146: the
  panel at 548 shows Problems, Terminal, "..."; the secondary side bar at 292 only "...").
- A view leaving a part opens the next one there.
- Not yet: dropping onto a part's content (VS Code's pane overlay, merging views), onto the activity bar.
- The drag image: the tab itself, its top-left corner on the pointer (`setDragImage(element, 0, 0)`,
  `CompositeDragAndDropObserver.registerDraggable`): Stroma draws a copy with every computed style, pseudo-elements
  too (`snapshot()`), checked pixel for pixel against the tab. Its 60% opacity is a guess: the browser's own drag
  ghost only shows in a real drag on screen (DevTools intercepts it), so it is unmeasured.

## Sash

- 4px; highlight `::before` 4px, radius 2, `#007FD4` after 300ms, 0.1s ease-out, stops 4px above the bottom; grip of
  three 2px dots 5px apart `#CCCCCC66`, fading out over .15s on hover; cursor `e-resize` / `w-resize` at the limits
  and `e-resize` while the side bar is snapped closed. Checked live (`tools/parity/checks/sidebar_keys_bg.py`): drag,
  double-click back to 300, the snap point below 170, the pointer
  (`sash.css`, `sashHandles.css`, `floatingPanels.css:167-195`).
- Corners (`sash.ts` orthogonalStartSash / orthogonalEndSash, `sash.css` orthogonal-drag-handle): where a sash ends
  on a crossing one, an 8px handle centred on the crossing, cursor `all-scroll`; dragging it moves both sashes (the
  cursor `all-scroll` the whole drag), resting on it lights both, a double-click resets both. In the workbench the
  panel's sash, across, ends on the vertical sashes beside the columns it covers, and a covered vertical sash ends on
  the panel's: centred, both ends of the panel's sash; aligned left or right, one end of it and the covered side
  bar's; justified, the two side bars' sashes; none with the panel left or right. Checked live 2026-12-13 against
  the sandbox in every alignment, at the top and the bottom: the handles' places, the hover on both, a drag of
  (+40, -50) giving the side bar 40px and the panel 50px as in VS Code, and back.

## Editor tabs (connected)

- Strip `#303031` with a 1px bottom seam; row 31px (tab 24 + 2×4 − 1) + 1.
- Tab: padding `0 30.5px 0 6px` on every tab (the close button's room is reserved, so hovering never changes the width:
  `connectedEditorTabs.css:556-558`, checked live), 13px, line-height 24; inactive text `#A6A6A6`, active and hover `#CCCCCC`; inactive
  hover pill `#39393A` radius 4 covering the row and the seam; dividers 1×16 `#252526` between two inactive tabs.
- Active tab: fill `#1E1E1E` from 1px above to 1px below the row, radius 7 at the top, 7×7 concave shoulders on both
  sides (none on the first tab); the last tab has margin-right 8 (`modernUI/connectedEditorTabs.css`).
- Close button: overlay 24px at right 4.5, icon 20×20 radius 4; hidden (opacity 0, no pointer events) on clean
  inactive tabs unless hovered or focused; a dot on dirty tabs.
- The open tab is brought into view when another opens or the strip's width changes, not for a click on a half visible one
  (`multiEditorTabsControl.ts:2590-2660`).
- Activate on mouse-down (left button) and focus the editor, never the tab (`multiEditorTabsControl.ts:1087-1130`);
  Enter / Space on a focused tab also focus the editor; middle-click closes; double-click pins a preview tab; Left/Right/Home/End move;
  the wheel scrolls the strip; 3px overlay scrollbar at the top.
- A tab per profile (#29): the game's name as the title, and when the game has another tab open the profile after it
  as VS Code tells two files of one name apart (`.label-description`: .9em, .7, .5em after; measured live 2026-12-15
  with two `Crimson.txt` from different folders). Picking an open profile switches to its tab, as opening an open
  file does. New Tab (Ctrl+N, VS Code's New Text File key) is Home. Open Profile...: a quick pick of every game's profiles,
  the game as the description (as Quick Open names a file's folder) and matched too (`matchOnDescription`), then
  Add a Game... under a line (a separator without a label).
- Preview tabs (#29; workbench.editor.enablePreview, checked live 2026-12-15): a profile clicked in the side bar opens
  in a preview tab, its label italic (this VS Code's only mark: `font-style: italic` on `.label-name`, no class); the
  next one clicked takes its place. A double-click on the profile or the tab, the tab menu's Keep Open (Ctrl+K Enter,
  View: Keep Editor), dragging it to another place on the strip or any edit in it keeps it. Clicking an open profile only switches to it. New tabs open right of
  the open one (openPositioning "right"), a new preview there too. Open Profile... and Home open kept tabs.
- The side bar's Profiles (#29): the profile shown carries VS Code's Profiles editor mark for the one in use, a tick
  and "Active" (`.profile-list-item-description`: .9em, opacity .7, 2 px after the name's 5 px margin, the tick
  16 px; measured live 2026-12-15, equal to the pixel). The number after each profile says what it is in its hover:
  "2 of 4 mods on". Rename and New Profile / Duplicate type the name in its row (`RenameBox`, the mod list's box), a
  new one's in a row after the profile shown (New Profile: empty, every mod off) or the one it copies (Duplicate). A tab shown again is read again: another of the game's tabs may have
  changed its profiles or mods.
  Every tab whose game is still there comes back with the next start (editorGroupModel.ts serialize): profiles, files, a
  collection's page and a game's Nexus Mods tab; what they show is read when they first show. They come back kept (VS
  Code keeps the preview state; not worth a stored field here).
- Editor actions: padding `0 4px`, 4 apart, 22×22 radius 4.
- Dragging a tab along the strip (`multiEditorTabsControl.ts` onDragStart / computeDropTarget, Modern UI
  `tabs.css:837-845`; `lib/viewdrag.svelte.ts`, as view tabs): the tab's halves pick the side; the line is 2 px the
  tab's full height in `tab.dragAndDropBorder` (`#FFFFFF`), between two tabs 3 px left of the next one's edge, at the
  first tab's left edge, 2 px past the last; the dragged tab's own edges count; a tab rested on opens after 1500 ms; the strip scrolls with the pointer near its ends;
  only the editors' strips take it (a view's tab shows "no" there). Measured live 2026-12-13 against three untitled
  editors. Into other groups: "Groups of tabs".
- Checked in the background (`tools/parity/checks/tabs_bg.py`, 2026-11-15): strip, fills, hover pill `#39393A`, divider,
  seam, close button (box, hover `#434445`), label colours, text rows and width to the subpixel, pointers, keys.

## Groups of tabs (#165)

VS Code's editor groups (`editorPart.ts`, `editorGroupView.ts`, `editorCommands.ts`; measured live in the sandbox
2027-01-02). `lib/grouplayout.ts` has the tree and its sizes, `workbench/editorgroups.svelte.ts` the groups,
`workbench/groupcommands.ts` the commands and menus. Side by side: `tools/parity/checks/groups_bg.py`.

- Splitting: the button at the right of the tabs (Split Editor Right, with Alt held Down), Ctrl+\ and Ctrl+K Ctrl+\, the tab's
  menu (Split Up, Down, Left, Right; Split & Move), View > Editor Layout. The new group has the same tab and is active.
- The line between two groups is 1 px `editorGroup.border`, what takes the mouse 4 px; a group is at least 220 × 70;
  a double click makes the two beside the line even. Where two lines meet, both can be dragged at once.
- Only the active group shows its buttons; the others keep "More Actions...". Its tabs look the same:
  the Modern UI points its `unfocused` tab colours at the active group's (measured), whatever `tab.unfocused*` says.
- Keys: Ctrl+1 to Ctrl+8 go to a group, one past the last makes a new one; Ctrl+K Ctrl+M maximizes; Ctrl+Alt+Left / Right
  moves the tab; Ctrl+PageUp / PageDown go through the tabs of all groups; Ctrl+W closes an empty group.
- A locked group takes no tab that is opened elsewhere.
- The group closes with its last tab. A tab already open in the active group is shown there, else a second one opens, as
  VS Code does without `workbench.editor.revealIfOpen`.
- Two lists of one profile, or of two profiles of a game, are read again after a change in either.
- One file in two groups is one text with one undo, and is asked about only when its last tab closes.
- Dragging (`editorDropTarget.ts`, `multiEditorTabsControl.ts`; `lib/viewdrag.svelte.ts`, `GroupDrop.svelte`, the zones in
  `grouplayout.ts` dropSide): over what a group shows, a sheet in `editorGroup.dropBackground` under its tabs, which
  fades in and out in 150 ms and glides in 70. At the outer 10 % it covers that half and a new group comes there; left and
  right win over the outer thirds of the top and bottom edge; else it covers all and the tab goes in. Over another strip: the line
  between two tabs. Ctrl copies, Alt keeps it from splitting, Escape gives up. A group's only tab isn't taken by its own
  group, but for a copy. The empty end of a strip drags the whole group ("name (+2)"): to a side from 30 % on left and right, in
  the middle or on a strip its tabs join. A file dragged from the Explorer opens where it is dropped.
- **Ours, on purpose:** a profile dragged from the side bar opens where it is dropped, as a file does. Shift does nothing (VS Code hands the
  drop to the text then). Files from Windows are still taken by the whole window, to install them. An empty group shows Home and keeps its title row (VS Code: a watermark). Profiles' names stand on the tabs as soon as two of a game
  are open in any group. Title, side bar and status bar follow the active tab's game, and keep the other group's
  game while Home is active, so nothing moves away under the pointer. A row dragged from one list isn't taken by
  the other. Groups come after each other for the keyboard and screen readers in the order they were made.
- After a restart the groups are back with their shares of the room, tabs, locks, the active one and the maximized one (`State.toml`
  `tab-groups`; `tabs` still names them all, for an older Stroma). One whose tabs are all gone is left out.

## Breadcrumbs

- 22px; items `[icon 6px gap][label][chevron 16px]`, chevron hidden on the last, which has padding-right 8;
  colour `#CCCCCCCC`, hover/focus/selected `#E0E0E0`, focused/selected underlined; 3px overlay scrollbar; hand pointer
  on items (`breadcrumbsWidget.css:15-24`). VS Code 1.146 adds an editor-type chip at the row's right end
  (`breadcrumbscontrol.css:20-30`): not in Stroma, whose editors have no types to switch.
- Pickers (`breadcrumbsPicker.ts`, `breadcrumbsControl.ts:684-745`, measured live 2026-12-15): under the item, its left
  edge, 10px below the row; width (window - 8) / 4.17, at least 240; height the rows' (22px each, 2px above), at most
  70% of the window or 300px; `breadcrumbPicker.background`, 1px `widget.border`, radius 3, `shadow-lg`; an 8px arrow
  under the pointer. The tree has the focus, the item stays underlined; Escape gives the focus back to the item, a press
  elsewhere closes it. Stroma's own: the game's picker lists its folders (VS Code's a folder's siblings).

## Explorer view (#48, the game's folder since #78)

- VS Code's Explorer over one folder: the open profile's game folder as the game sees it, the mods merged in. First on
  the activity bar, `files`, "Explorer (Ctrl+Shift+E)", "View: Show Explorer", and in the View menu
  (`explorerViewlet.ts:265-275`). The title's actions are Refresh Explorer and Collapse Folders in Explorer
  (`explorerView.ts:1123-1208`); Stroma's own, as the user asked: with every folder closed that button is Expand Folders in
  Explorer (VS Code's stays Collapse), which reads the whole folder at once (`game_folders`). Folders first, then files, by name (`explorer.sortOrder` default); all start folded.
- Stroma's own, in the place of VS Code's file decorations: the winning mod at a file's end ("Mod B (over 1)" when it
  wins over others), the game's own files dimmed; the tooltip names the real file and the mods it wins over.
- Keys: Shift+Alt+R reveals the real file, Shift+Alt+C and Ctrl+C copy its path, Ctrl+Shift+Alt+C the path in the game's folder
  (VS Code's Copy Relative Path). Right-click: Show Mod, Go to Mod List and Hide in Mod for a mod's file, then Reveal and the
  two Copy Paths, VS Code's order.
- A double click or Enter opens a text file in a tab: a mod's to edit, the game's own read only (a lock icon, as VS Code's
  read-only editors); Game Output's to edit too; any other file shows in File Explorer. Differs (#130): a click only selects
  (VS Code's opens a preview at once, `listService.ts` ResourceNavigator), since the tab would take the mod list's place. While
  the open tab is one of these files, the selection is followed in a preview tab, as VS Code's; an open mod's page goes to
  the file's mod.
- The same in Saves & Settings (a settings file to edit, kept from saving while the game runs; saves show in File Explorer) and
  in Found Files (read only).
- Stroma's own files open in editor tabs (`FileEditor.svelte`), as VS Code opens settings.json, keybindings.json and
  the workspace's settings (Game.toml): a dot on the tab while there are changes (the close button on hover,
  `multieditortabscontrol.css`), VS Code's "Do you want to save the changes you made to ...?" before it closes.
- The libraries and Stroma's folders it showed before: the breadcrumb's game picker still lists them; each game's
  menus (its tab, its Home card, the Storage page) have Open Folder (Game Folder, Mods, Downloads, Profiles, Game
  Output, Logs).
- The Found Files pane (`FoundTree.svelte`, the user's request 2026-12-25) is at its bottom, folded at first, where VS
  Code has the Timeline with a file's older copies and Restore Contents (`timelinePane.ts`, Local History). It holds
  what Clean Up took out of the game's folder, by clean-up; Put Back is each row's button (codicon discard, as Git's
  Discard Changes), with Make a Mod, Reveal in File Explorer and Delete in the menu. Differs: the pane is there only
  while the game has some, since most never do; Restore Contents doesn't ask, Put Back does when it would replace a
  file or bring back one of the game's own from an older version.

## A mod's files (the mod window's Files tab)

- VS Code's Explorer on the mod's folder (`fileActions.contribution.ts`): New File..., New Folder... (on a folder and in
  the empty space; `\` or `/` in the name makes folders), Cut, Copy, Paste, Copy Path, Copy Relative Path, Rename... (F2,
  the name selected but for its ending), Delete (to the Recycle Bin). A copy beside the original is "a copy.txt", then
  "a copy 2.txt" (`incrementFileName`); cut files are dimmed until they are pasted, Escape gives them up. What was cut or
  copied goes into another mod of the same game too. Open tabs follow a renamed file, with what was typed in them.
- Its marks are the Git extension's decorations: M (changed), A (added), R (moved or renamed), a dot on a folder with
  such files in it, in `gitDecoration.modifiedResourceForeground` and `untrackedResourceForeground`.
- Stroma's own: Hide from the Game (the eye); nothing changes while the game runs; the folders of a mod's parts keep
  their names (profiles choose by them); the pencil among a mod's flags; and the question before an update, which makes
  the user's changes to the new version again.
- Dragged, with those selected, onto a folder, a file (its folder) or beside the rows (the top), after VS Code's question
  (`explorerViewer.ts` FileDragAndDrop); its "Do not ask me again" and Ctrl for a copy are left out.
- Files and folders from Windows, dropped on a folder, a file (its folder) or beside the rows, are copied in
  (`fileImportExport.ts` `ExternalFileImport`); those copied in Windows are pasted under names of their own, after VS Code's
  question (`explorer.confirmPasteNative`). Of what was copied here and in Windows, Paste takes the later. Not as VS Code:
  a dropped folder goes in among the files of the one with its name, as in Windows, instead of replacing it (a mod's
  `archive` would lose what it has), so the question names files; and the label says where a drop goes. An archive is
  copied in as a file here; on the mod list it installs.
- Left out: undo of these (planned).

## The mod list's table (#53)

- VS Code's table, as the Keyboard Shortcuts editor draws it (`table.css`, `tableWidget.ts`, `keybindingsEditor.ts`;
  measured live 2026-12-16): a 30px header in bold (on the list's own background, at the user's wish; that table's is `keybindingTable.headerBackground`), its 1px bottom line and the
  column lines fading in (0.2s ease-out, `tree.tableColumnsBorder`) while the pointer is over the table; rows 24px,
  square, edge to edge, cells 10px in; 4px sashes in the header that trade width between two neighbours. No striped
  rows (the user's word; the Keyboard Shortcuts editor has them).
- **Mods that are off, hidden (#167; VS Code's list has nothing of the kind, its Explorer's `files.exclude` is nearest):** per profile, in the View menu and the filters; not a filter, so Clear Filters leaves it. The count
  beside the View button is the sign and the way back. What was turned off, is new or was gone to stays until the list opens again. Moves by line or key go past the hidden ones.
- **A locked list (#147):** the codicon `lock-small` behind the name, in the tab and the profile's row, as VS Code marks a read-only file in both.
- **With icons (#157):** a mod's picture, 32 x 22 px, stands before its name in rows of 30 px (VS Code's rows have a 16 px file icon and keep 22 px,
  too small to know a picture by). Separators, a mod's parts and the files of a page's group stay at 24 px without one.
- **Grid (#157, Stroma's own; VS Code has no such list):** a row's cells laid out as a tile of at least 156px: the 16:9 picture, the name,
  then version, flags and priority. Windows Explorer's large icons are the model for the keys: all four arrows go to the neighbour, Up and Down
  keep their place across lines, Shift extends the range. Left and Right fold a separator first. Dragging draws its line between two tiles, at the
  one under the pointer where a line of tiles ends. Tracked and Endorsed don't show, there is no room for all six flags. No column headers.
- **On cards (#157, the user's choice of 2026-12-30, the default):** a separator and its mods stand on a card, 4% of the
  text's color over the editor's background, 8px corners, 4px around the rows and 8px to the next; in High Contrast it has
  the contrast border. The rows stand 14px in (6px in a list under 500px) with a tree's 4px corners, and the column lines
  stay in the header. Off: the table as described here, with 10px above each separator. Without column headers the rows
  stand 8px in, as a tree's, and the version is the name's description. Separators are semibold in all of them. The View
  button is at the right of the breadcrumbs, where VS Code has nothing.
- In it, the tree below. A separator runs across the columns, over their lines; a mod's checkbox sits 30px in, under
  the separator's name, its parts' checkboxes in the Name column.
- **A page's files (#146, Stroma's own):** neighbours of one Nexus Mods page under the same separator have a row over them
  that folds as a folder does, with a tri-state checkbox (`codicon-dash`, as the trees'), its files 10px further in. It
  stands for its files wherever a row is selected, dragged or acted on. It isn't renamed: the name is the page's. While
  dragging, the label says what happens to a group: joins, leaves, splits. Alt+Up and Alt+Down step over a whole group.
- The separator whose mods are at the top stays there, pushed up by the next one (the Explorer's sticky scroll, one
  level).
- Stroma's own: sorting (VS Code's tables don't sort), a small chevron beside the title; dragging titles; the column
  list on the header's right-click; flags, each in its own 20px place; a folded separator's sums of updates and checks.
- Sorted by another column than Priority ascending, mods are sorted inside their groups and can only be dropped on a
  separator (the end of its group); anywhere else the pointer shows it can't (the cursors of a dragged view).
- Dragging rows (`lib/drag.svelte.ts`, one engine for the mod list, the trees and Home; `list.ts` IListDragAndDrop): the
  whole selection goes when the dragged row is in it, in the load order, with "5 mods" at the pointer
  (`listWidget.ts:1370` getDragElements); a folded group rested on for 500 ms opens (`abstractTree.ts` autoExpand); the
  room under the last row is the end (`watchExpressionsView.ts:517`); the list scrolls near its edges and re-aims when
  the wheel moves it. No line where nothing would move.
- Stroma's own: a dragged separator takes its mods along and lands only at a group's edge (above a separator or at the
  end), so it never takes over another separator's mods (`load_order.rs` `move_entries`, `tree.ts` `landingAt`). One line
  is one place: right below the row above it, what a filter or a folded group hides there coming after. The label at
  the pointer says so in a filtered list ("below Gamma"), and why a drop is refused ("Sort by Priority to put it in
  order", "Cyberpunk 2077 is running"); VS Code shows only the cursor.
- Stroma's own: what is new goes in at a place. A row of Downloads, a card of the Nexus Mods tab or an archive from
  Windows dropped between two mods is installed there (`load_order.rs` `put_at`, in the step that turns it on; a mod that
  is installed already moves there). The place is kept as its neighbour's name, not a number, as the list may change
  meanwhile; with the neighbour gone it is the end of its group, and the notification says so. Until the mod is there a row
  stands in its place with what it waits for, and Cancel; with a free account that is the link from Nexus Mods, waited
  for until Stroma closes. From the tab of the Nexus Mods page, a card rests on the profile's tab to get to its list.
- Undo and Redo (`explorerService.ts` applyBulkEdit, `files.contribution.ts:685-710`: the Explorer's own Ctrl+Z): Ctrl+Z,
  Ctrl+Y and Ctrl+Shift+Z in the mod list, and in the Command Palette. A profile's last 50 changes until Stroma closes
  (`library/undo.rs`): order, on and off, separators, parts, winners in archives, ignored conflicts. Mods installed,
  renamed or deleted since stay so. What came back is selected. Stroma's own: a notification with Undo after a change
  to ten mods or more, gone with the next change. Not in the Edit menu, as the user decided.
- Collapse All / Expand All: one button (`FoldButton.svelte`, also the Conflicts, Saves & Settings and Explorer views') in the
  profile tab's title actions (after Launch), as Search's view title
  (searchActionsTopBar.ts): Collapse All while a separator is open, Expand All once all are collapsed, Collapse All
  disabled with none. Both are in the list's and a separator's right-click menus. Ctrl+Left still collapses all.
- The On column stays as wide as a checkbox needs (62px).
- Notes: a mod's first line of notes, all of them on hover; a double-click opens them.
- Game Output is the last row in every sorting (while it has files and nothing filters the list): VS Code's `output`
  icon where a checkbox would be, its name in italics, how many files it has.

## A mod's page (#54)

- VS Code's extension page (`extensionEditor.css`) in its modal editor: the picture (176 x 99, Nexus's are wide, not
  square), the name, the subtitle, the 22px label buttons with the Manage gear, the tabs. The same header styles as the
  page in the side bar (app.css `.mod-page`).
- Opened by a double-click on the mod or Enter, as an extension's page is from the Extensions view, but beside the list, in the
  Mod view (below), not over it. **On purpose (#130, the user's OK of 2026-12-29):** the order of the list decides who wins, so
  list and page are needed together. Game Output has a page of the same kind, with Files and Conflicts.
- Large (Ctrl+Enter, Maximize Secondary Side Bar; by itself when a list and a page don't fit side by side) it has Previous and
  Next with "3 of 12" in its title, as VS Code's modal editor (`modalEditorPart.ts:301-331`, `:418-427`; Alt+Up / Alt+Down,
  `editorCommands.ts:1687-1725`): through the mods as the list shows them, or all of the profile's when the open one is
  hidden there. The tab stays, and the list's active row follows. Escape goes back to the list (VS Code's maximized side bar
  has no key for it; its modal editor closes on Escape).
- Files: the shared tree, with several rows selected as in the Explorer (Ctrl and Shift clicks, Shift with the arrows,
  Ctrl+A). Stroma's own: the eye at a row's end (`eye` / `eye-closed`, as the layout picks' buttons), shown while the
  pointer is on the row, always on a hidden file, which is dimmed with all that is in it.
- Notes: a plain text box; web addresses are underlined and followed with Ctrl+click (the editor's links).
- Text Files: the editor is Monaco, VS Code's own, with VS Code's default settings but for the minimap (off), the glyph
  margin (off) and yellow boxes on letters of other scripts (off). Its colours are VS Code's for each of the four
  themes (`gen_themes.py`). The right-click menu is Stroma's, with VS Code's entries and Find, Replace, Save and Revert
  File. A right-click moves the cursor there unless it is on selected text (`contextmenu.ts`).
- Leaving with changes asks VS Code's question ("Do you want to save the changes you made to ...?": Save, Don't Save,
  Cancel), also when Stroma itself closes. A file changed on the disk meanwhile is only written over after asking (VS Code
  offers to compare the two instead).
- Nexus Mods: the description is drawn as the release notes are (VS Code's Markdown page: 22 px lines, at most 882 px
  wide, centred); the changelog and the files (Downloads) are beside it, and Ctrl+F finds in all three. Colours an author chose are lightened or darkened
  until they read on the theme, and left out in high contrast.
- Its tabs (and a mod page's, a collection page's): VS Code's NavBar (`extensionEditor.ts`), checked live 2026-12-20
  (#72): an action bar (`ul role=toolbar`, each tab a button, one roving Tab stop), Left/Right wrapping, Home/End,
  Enter or Space opens a tab and the focus stays on it, Tab comes back to the last one focused; a click moves the focus
  into the content (ours: the Notes tab's box takes it on opening either way). Ours marks the open one `aria-pressed`.

## The Mod view (#101, #85)

- Rename... (F2) is typed in the view's title while the mod list doesn't show, else in the mod's row (#129).
- A mod beside the open tab, so that showing one doesn't take the user away from what they do: VS Code opens to the side
  (`explorer.openToSide`, Ctrl+Enter, "Open to the Side": read in its code, 2026-12-26) and shows the details of what is
  selected in a view of their own (Outline, Timeline). Stroma's own: that it is a view of the secondary side bar, not a second
  editor group, which Stroma doesn't have. It moves as every view does.
- **Show Mod** (Enter, a double click, menus and buttons in the Conflicts view and tab, Explorer, Downloads, Plugins, Tools, the
  Nexus Mods tab, a collection, a notification) opens it, the tab and the keyboard staying where they are; in the mod
  list, when that is the open tab, the mod comes in sight. **Go to Mod List** (there: **Show in Mod List**, which selects it) is beside it in every menu and in the view's title.
  Going somewhere else is only for what asks for a place: Ctrl+P, a mod from Home, several mods just installed.
- **A conflict that is looked at** (a row of the Conflicts view, its tab or the page's Conflicts) marks its two mods in the mod list
  in the colours of the selected mod's conflicts, in place of those (`lookedAt`, #130). The list scrolls only when neither is in
  sight, as VS Code reveals what is out of its viewport. The marks go once the user goes on in the list, or that view is gone.
- Until its width is dragged it is 420 px where the window has 1500, else VS Code's 300.
- A click never opens it. Open, it follows the active row of the mod list, the Conflicts view and tab, Plugins and Downloads, and
  the card picked in the Nexus Mods tab.
- **Downloads have their page in it too** (#130; until 0.65.0 a Download view of its own, beside this one): where the mod is
  installed, the mod's page at Nexus Mods; else ModPage.svelte's, the same page with only that tab (#144). A double
  click or Enter opens it. VS Code opens an extension's page on one click, in the editor: here looking never changes the layout.
- Go Back and Go Forward (Alt+Left, Alt+Right) go through the mods shown as well as the tabs, as VS Code's history goes through
  places and not only files. Of the mods the selection only passed the last one counts; closing the view takes its mods out.
- **ReShade's tab (#80)** has no model in VS Code's extension page. Its presets are a tree as every other (F2, Delete, Enter, the menu), the
  one in use marked as the color theme picker marks the current one; its boxes are the Settings editor's. Not built: a preset dragged out to Windows.
- ModWindow.svelte draws it: the picture across the top as on a download's page, then, while the list doesn't show, where the mod stands in
  the list with the two rows on either side and Move Up / Move Down, then its tabs: Files, Conflicts
  (by the other mod, those it loses to first; the rows and their menu are the Conflicts tab's; it opens at this one), Nexus Mods,
  Notes. A text file opens in an editor tab. Not here: dragging a
  row in the few that show of the list; the mod list is for that.

## Lists (the mod list, the trees)

- Row 22, radius 4, inset 4px each side (`list.css`, `roundedCorners.css:48-50`, `padding.css:42-47`); the mod list's
  are a table's (above).
- Hover `#2A2D2E` (not while dragging); selected `#04395E` + white text when the list has focus, `#37373D` when not;
  focused row 1px `#007FD4` outline offset -1 (not after a mouse focus in the side bar).
- Tree: twistie 16px (padding-right 6, translateX 3) with padding-left `8 + (depth − 1) × 8` (`abstractTree.ts:444,
492`), `chevron-down` rotated -90° when collapsed; indent guides in a layer 16px into the row, one 8px step per level
  with a 1px left border, `#585858` while the pointer is over the list (`tree.css:16-38`, `abstractTree.ts:493, 550,
3083`). A group's label starts 30px into the row.
- Virtual, as VS Code's `listView.ts`: only the rows in view are in the page, plus 10 above and below (ours, so a
  quick scroll shows no gap), between two spacers the height of the rows left out; `aria-setsize` and
  `aria-posinset` give every rendered row its place in the whole list, and a keyboard move scrolls before it renders,
  so the focused row is always in the page. Checked 2026-12-14: the mod list, checkbox, drag and find checks read
  the same before and after; a 303-row profile kept 31 to 42 rows in the page at the top, middle and end (#31).
- Shared: the row look (row, colours, High Contrast outlines, focus, indent guides, twistie) is app.css's `.tree-list`,
  used by the mod list and the Conflicts tree; virtual rows, reveal and type to jump are `lib/tree.ts`'s. The mod
  list's computed styles read the same before and after the move (2026-12-14, every element of the Parity profile).
- Drop: between rows a 1px `#C5C5C5` line at the row's top or bottom (`::before` / `::after`, `listWidget.ts:1037-1050`),
  onto a row `#383B3D`; rows split into quarters; no fading of the dragged row; a drag leaves the selection as it was;
  drag image a pill (`dnd.css`). Checked in the background against Open Editors (`tools/parity/checks/drag_bg.py`,
  2026-11-15): which row carries the line at each point, its place, size and colour. Still to check with real input
  (Windows draws them during VS Code's native drag): the pointer while dragging and the drag image.
- Checkbox (tree, `views.css:164-187`, `toggle.css:54-64`): 15×15 at the top of a `3px 6px 3px 0` margin, radius 3,
  border `#6B6B6B`, background `#3C3C3C`, tick `#F0F0F0` 13px on a 15px line, not filled when on, no hover change; the
  same in a selected row (views.css:164's select colours lose to the widget's inline colours: checked live). Rows
  without children have no twistie, only the indent, (the mod list's is in its table's On column). A click
  on it toggles without selecting the row. Checked against an extension tree view in the sandbox
  (`tools/parity/checks/checkboxes_bg.py`, 2026-11-15): box, colours and the tick pixel for pixel.
- Deliberate: Space ticks the focused mod. In VS Code's trees Space only folds (`list.toggleExpand`) and a checkbox is
  reached with Tab; a mod list is toggled from the keyboard all the time.
- Keys (`listCommands.ts`, `listWidget.ts`): as in the Explorer (no `selectionNavigation`), Up/Down, PageUp/PageDown,
  Home/End, Left/Right (collapse / expand / parent / first child) and typing move the focus only; Shift+Up/Down add the
  row reached, or drop the row left when going back over the selection (221-257; Shift with other keys does nothing);
  Enter selects; Ctrl+Shift+Enter toggles the focused row; Ctrl+Left collapses all; Ctrl+A selects all; Escape clears
  the selection, and the focus too unless several rows were selected (793-818). Typing: letters within 800ms make a
  prefix, from the row after the focused one (517). Space ticks a mod or folds a separator. Ctrl+click / Shift+click
  select with an anchor. A folded group or a filter keeps its hidden rows selected (they show selected again).
- Checked in the background against the Explorer (`tools/parity/checks/modlist_bg.py`, 2026-11-15): row box, inset,
  corners, twistie, indent, label positions, the hover, selected (focused and not) and guide fills pixel for pixel, the
  focus outline, pointers, every key above.
- Deliberate: after Ctrl+Left VS Code leaves the focus on a hidden row (no outline anywhere); Stroma moves it to that
  row's separator, so the list's active row always exists for screen readers. Enter in the Explorer opens the file;
  a mod has nothing to open, so Enter only selects.

## Tools view (#65)

- VS Code's Run and Debug (`debugViewlet.css`, `debugActionViewItems.ts` StartDebugActionViewItem), its activity item
  (`debug-alt`, Ctrl+Shift+D) after Saves. The title holds the start item, then `+` (Add Tool..., as Add
  Configuration...) and `...`: a box in `dropdown.background`'s select colours with a 1 px `dropdown.border` border
  (the separator between its parts too), a green ▷ (`debug-start` in `debugIcon.startForeground`, 18 x 22, padding
  0 1 0 2, margin-left 1), then the chosen tool's name (12 px, ellipsis) and a 10 px chevron at 0.75, padding 0 4 0 6,
  gap 4. The dropdown opens the menu of the game and its tools (the chosen one ticked), a separator, Add Tool...
  (VS Code's select box: configurations, then Add Configuration...). Measured on Stroma 2026-12-19 against the source
  values above; the live side-by-side waits for the sandbox (VS Code was mid-update, its installer holding the
  `vscode-updating` lock).
- The list is the shared tree: the game first (its program as `%GAME%\...`), then the tools (their program dim after
  the name, "Without Mods" at the end of one that runs as it is). Enter, a double click or the row's inline ▷ runs it;
  a click chooses it for the title's ▷. Right-click: Run | Sees the Mods | Change Program..., Edit Arguments..., Change
  Start Folder..., Choose Output Mod... (a quick pick: Game Output, then the mods) | Move Up, Move Down | Reveal in File Explorer, Rename... (F2, typed in the row), Remove (Delete).
  Rows drag to reorder, a line showing where. With no tools, a hint under the game's row (VS Code's welcome view).
- The editor title's Launch is VS Code's run split button (`DropdownWithPrimaryActionViewItem`, `dropdown.css`): ▷
  then a 12 px chevron pulled 3 px in (15 px wide), hovering as one; the chevron opens the same menu.
- Stroma's own (VS Code has no tool mods): a mod's Files submenu has Use as a Tool, a submenu that says and changes
  where it runs (Run from Its Own Folder: the game gets none of its files / Run from the Game's Folder) and Not a Tool,
  and its row says "Tool" as a dim label description after its name (its hover says where the files go). In a mod's
  window, a program (`.exe`, `.bat`, `.cmd`, not hidden) has Run and Add to Tools first in its menu, as text files have
  Edit; Add to Tools says so in a notification with Show Tools.
- Add Tool... first lists the known tools that are installed (as Add Configuration... lists its templates), then Browse...; with none, the
  file picker opens at once. One picked that is known gets its name and arguments, any other has its name typed in its row.
- An archive with a program and nothing for the game: the window that sorts files has Install as Tool as its first button. A tool the
  game's file knows (`[[tool]]`) is installed as one without a question, told in a notification with Show Tools.
- A tool whose program isn't there is dimmed, with a warning mark at its row's end.
- Commands as VS Code's debug ones: Tools: Run Chosen Tool (Start Debugging; F5 left unbound, as a stray press would
  launch the game), Launch Profile (Run Without Debugging, Ctrl+F5: the profile shown), Tools: Select and Run... (Select and Start
  Debugging), Tools: Add Tool... (Add Configuration...); a Run menu in the menu bar holds them, with Check Game Files
  and Load Mods When Started Outside Stroma after them.

## Conflicts view (M4, #9)

- Laid out as the Search view's results tree (measured live in the sandbox, 2026-12-14): a mod row, its Winning and
  Losing groups, their files; twistie padding 8 / 16 / 24 by level and every row keeping the twistie's room (the text
  30 / 38 / 46 px into the row, as Search's folder, file and match line), a 19 px count badge 12 px from the row's
  end, a file's folder as the dim description after its name (`.label-description`: .9em at .7). At a file's end, the
  mods it wins over or loses to, dim and right-aligned as the Timeline view's times (our choice: Search has no such
  column). MO2's Conflicts tab is where the Winning / Losing split comes from.
- Keys as the mod list's tree (Up / Down / Home / End / Page Up / Page Down, Left and Right fold or move to the
  parent / first child, type to jump); one row focused and selected. Enter, a double click and the right-click menu's
  Show Mod show the mod ("The Mod view"). The menu (#42) is the Explorer's for a file, in its groups: Show
  Mod, Go to Mod List | Reveal in File Explorer (Shift+Alt+R, also a key in the view: a file as its mod has it, from the part
  the game gets it from; a mod row: its folder) | Copy Relative Path (a file's path in the game's folder). Game
  Output's rows have no Show Mod. Collapse All / Expand All in the title, as Search's.
- A file's row leads to the other mods: "Show 'Gamma'" for each (more than three in a submenu, "Show Other Mod"); on a loose
  file that loses, "Move Below 'Gamma'" makes the row's mod win it (Stroma's own; files in archives have Let This Mod
  Win). In the mod window's Conflicts tab too. Ctrl+Z and Ctrl+Y undo and redo the profile's changes here as in the mod list.
- Skyrim's archives (`.bsa`): the later plugin's wins, and a loose file over all of them. A file that loses to another
  archive has "Load A.esp After B.esp", grey where that can't be (its tooltip says why: B needs A, or A is a master file), and "Show
  A.esp in Plugins"; one that loses to a loose file says so in its tooltip.
- Ignore Conflict (#84, Stroma's own), after the winners' entries: hides that file between the row's mod and the mods at
  its end, here, in the mod's window and in the mod list's flags, counts and row colours; who wins stays. Per
  profile (`Load order.toml`, `[[ignored-conflict]]`). Show Ignored Conflicts in the title (`eye`), there once something is ignored, off by default and remembered (`State.toml`): they show
  dimmed, Ignore Conflict ticked. Not offered for packed files without a name: nothing would tell them apart.
- The Plugins view (Stroma's own; its model is Mod Organizer 2's plugin list, on VS Code's tree with checkboxes) is only on the
  activity bar for a game that has plugin files. What the game loads by itself is folded under a heading and can't be changed; a
  drop that the game wouldn't keep (a master file under the others) says why at the pointer.
- No status bar item (unlike VS Code's problems item): conflicts aren't problems to resolve, and the mod list's flags
  show them already (the user's call, 2026-12-20).
- The mod list: a flag in a mod's Flags column (`arrow-up` green: it wins files, `arrow-down` red: it loses some,
  `arrow-swap` yellow: both), its hover saying how many; a click on it, or the row's Show Conflicts, opens the view at
  the mod. In a narrow side bar a file's name gives way last.
- A mod every file of which other mods win (loose files to a later mod; an archive only when every file packed in it
  loses to another version) is dimmed like a switched-off mod (the user's choice over an icon of its own), and its
  loses arrow's hover says the game gets nothing from it. Files the game merges or doesn't read don't count. The filter
  Fully Overridden finds them. For archives the plugin tells how many files each holds (`packed::Holder::files`).
- A merged file (#103, Crimson Desert; `GamePlugin::clashes`) is a row only when two mods change the same thing in it, with a count, and folds out to
  a row per such place, as Search's file to its lines: open at first; the place, then what the game gets and what the other says. A file two mods merge
  the same way, or in different places, isn't there. It has no Always Win Over..., as a rule changes nothing in a merged file; and where moving the
  loser down wouldn't help (tried out by the plugin: `Settled`), no Move Below: its tooltip says why. What couldn't be read is said above the rows, with Try Again (LoadState). A file the mods have under other names shows by the game's.
- Files inside archives (#58) are rows as the others: by their path in the archive, or "102 files, inside x.archive"
  where neither the archive nor the game's list of its paths (#62, fetched once) names them. Always Win Over... and Conflict Rules in the menus of the rows and of the mod (#89, the window: components/RuleDialog.svelte; VS Code has nothing like it, so it is its dialog with its select boxes).
  The Conflicts tab (#89, components/ConflictsPage.svelte) is to the Conflicts view what the Search editor is to the Search view (search.action.openInEditor, the same icon in the view's title); a list of pairs in place of a text file, because each row has its own actions.
- The update flag updates the mod on a click ("Update to ..." in its hover, the mod's menu and its window). The Flags
  column never gets narrower than its five icons (110 px), in a narrow list too.
- While mods (or Game Output) are selected, the mods that win over them have the diff editor's inserted line colour over
  the whole row, those that lose to them the removed one, between several selected ones both ways in yellow (#57,
  modcolumns.ts `standings`); High Contrast has the diff editor's dashed outlines instead. The same colours mark the rows
  beside the scrollbar (the overview ruler), a folded separator for its mods, with their counts at its end.
- A game update's note (#11, Stroma's own) is the yellow warning flag, as a missing folder's: its hover has the builds
  and up to 8 files (then "and N more"); not clickable. Dismiss Update Note is in the mod's menu, in the group with
  Show Conflicts.
- Files that don't work with the game's version (Stroma's own, #99: Skyrim's SKSE plugins, `games/fits.rs`) are the same
  flag, a line for each in its hover, with a filter of their own. A launch asks about them in the launch card, as about
  an update: once for each file and version (`Generated\Accepted misfits.toml`), in the update's question when there
  is one. A mod's name there closes the card and shows the mod. There is no button that switches them off: a mod often has
  more than its plugin, and its .esp may be needed by others.
- Requirements (Stroma's own) switched off are the same yellow warning flag: an enabled mod whose Nexus page lists
  one of the game's pages whose installed mods are all switched off in the profile. Pages list alternatives (one of
  several body mods) and related mods as required too, so one that isn't installed only shows on the mod page (with
  Get), never as a warning (0.24.0 warned about those as well: 46 of the user's mods, 43 of them for that). Nor does
  one whose author's note calls it optional ("Optional", "Recommended", "not required", "only if", "if you
  want/install/use", "pick one", "or Nemesis", "for VR": `Requirement::optional`, worded after 900 real notes); the mod
  page says Optional. Nor another mod manager or an ASI loader, whose work Stroma does (`GamePlugin::needs`,
  `Requirement::recognised`, which also finds the page behind an address such as SKSE's site). Nor one the mod ships whole itself: every
  file of the installed one is in the mod at the same place (case ignored, hidden files left out: `mod_includes`; a
  mod built on another one that copies it, like Crowd Scanner Expansion with all 25 scripts of Crowd Scanner); the
  mod page says Included in this mod. Checked only for those switched off, so a list costs no extra reads otherwise.
  That left 1 warning on the user's list, a real one. The hover
  adds a line each ("Needs X, which is turned off in this profile"); every reason the flag stands for is in one
  hover. The mod's menu: Turn On X, and Ignore Requirements (a submenu, ticked: not warned about; `Mod.toml`
  `ignored-requirements`). The filter Requirements Turned Off finds them. The requirements come with the pages Stroma
  reads anyway (`nexus/pages.rs`, `modRequirements`) and are kept in each `Mod.toml` (`[[requirement]]`); DLCs and
  pages elsewhere are listed on the mod page only, never warned about.
- What a mod's own files say about other mods (#111, Stroma's own; `library/relations.rs`) is the same warning flag with a line each in the hover, and the same menu entries: Turn On X (an add-on's
  mod; launches leave the add-on out without it), Move Below X or Move Above X, Turn Off X (they don't work together), and Ignore Requirements. The filter Needs Fixing finds them.
- What a new mod needs (#90, Stroma's own; VS Code installs an extension's dependencies without asking, but those are few
  and exact, and Nexus pages list alternatives and mods for a single option too): `workbench/needed.ts` asks once before
  a mod comes in, wherever it is installed from (not for updates, a collection's own run, or a mod whose page has one in
  the profile), on a card with ticks (Dialogs, "Lists on a card"), which leaves the keyboard where the user types, as a link
  may come from the browser. Escape installs nothing. No question when only optional ones are missing. A page with several main
  files asks which. The core (`commands/requirements.rs`) follows the missing ones' own pages.
- Compare with 'Gamma' on a loose text file (here and in the Explorer view, whose file is compared with those it wins
  over; more than three mods: a submenu): Monaco's diff editor with VS Code's defaults, in an editor tab
  (fileCommands.ts COMPARE_RESOURCE_COMMAND_ID; the file compared with at the left). The right one is the row's mod's
  and can be changed and saved, as in VS Code; Next / Previous Change (Alt+F5, Shift+Alt+F5) are in its menu.

## Comparing two profiles (#166)

Model: the diff editor, measured live 2026-12-31 (two text lists in its sandbox). `comparelines.ts`, `ComparePage.svelte`, `comparetabs.svelte.ts`.

- The same: the tab's name `Left ↔ Right`; two sides that scroll as one, or one list with the left's line above the right's; `diffEditor.removedLineBackground` and
  `insertedLineBackground`, what differs in a line a second time over it; hatching (`diagonalFill`: 8 px, the text's color at a fifth) where a side has nothing; minus and plus signs; High
  Contrast's dashed outlines; a strip at the right edge with the left's changes on its left half and the right's on its right half, a press on it goes there.
- The same buttons beside the tabs, in the same order: Previous Change, Next Change (`Shift+Alt+F5`, `Alt+F5`; lines that stand together are one change; past the last it begins again), Swap Left and
  Right Side, collapse, one list. The last two are kept for all comparisons, as its settings are.
- The same ways in: Compare with Selected above Select for Compare, the first only once another profile of the game is selected. The right side is the one the window shows beside the tab, as the right file is the edited one.
- Folding as `hideUnchangedRegions`: 3 lines stay around a change, fewer than 3 aren't folded. **Differs:** it is on from the start, as only a few of hundreds of mods differ; the separator a change
  stands under stays too; a press opens the whole fold, not 20 lines of it.
- **Differs:** a mod that moved is blue with an arrow and `to 20` / `from 11`, in one list only where it is now. VS Code has it as removed and added, or boxes and lines with its moved code setting. Only the mods that really moved are marked.
- **Differs:** one list by itself under 640 px, not 900: a mod's name and version need less room than code, and Stroma's own window size leaves about 850.
- Stroma's own: the line with how many differences of each kind, the profiles' names over the sides (a press opens the profile), Enter or a double click shows the mod in its list. Lines are selected as in every list.
- The arrow between the sides (`arrow-right`, 20 wide, there once the pointer is at the change) takes the left's over into the right, and `Ctrl+Z` brings it back, as Revert Block. **Differs:** it is for a line, or for all
  selected ones, where VS Code's is for a block of lines: two mods that stand together are two decisions. It says what it does (`Turn On in 'Mine'`), is there on the active line too, and `Space` and the menu do the same.
- Checked in the background (`tools/parity/checks/compare_bg.py`, 2027-01-02): name, buttons and their order, colors, signs, hatching, arrow, next and previous change, undo.

## Find widget

- 419 wide (443 with the funnel), 33 high (findWidget.ts:87, 833 sets it inline over the CSS's 34), `padding 0 4px 0 9px`, radius 8, border `#303031`, background `#252526`, shadow-lg; slides
  200ms linear; find part `margin 3px 25px 0 17px`; input radius 4, placeholder `#A6A6A6`; toggles 20×20 radius 3,
  hover `#5A5D5E80`, keyboard focus dashed ring; count `min-width 69`, "? of N" when none is current, "No results"
  `#F48771`; buttons disabled with colour `#CCCCCC80` when the input is empty or there are no matches; close at
  top 5, right 4; sash 2px `#CCCCCC33`, double-click widens / resets; reduced / narrow / collapsed states
  (`editor/contrib/find/browser/findWidget.css`, `findWidget.ts`).
- Buttons 22×22 (16 + padding 3, no border), 3 apart, `icon.foreground` `#C5C5C5` (`.monaco-workbench .codicon`), close
  the same at top 5, right 4; the filter toggle as VS Code's Find in Selection toggle (22, 1px edge, 2 apart). The
  field's text starts 7px in (1px edge + padding 6).
- Keys: Enter / Shift+Enter, F3 / Shift+F3, Alt+C/W/R, Tab to the toggles, Escape and Shift+Escape. Up/Down walk the
  search history (`HistoryInputBox`, `HistoryNavigator`: 100 distinct values, a search joins 500ms after typing stops,
  findWidget.ts:445-453); the placeholder reads "Find (⇅ for history)" while the field has focus and the history isn't
  empty. Stroma keeps the history for the session (VS Code stores it per workspace: with the UI state, #20).
  Stroma's "show only matches" must not use Alt+L (VS Code's Find in Selection).
- Checked in the background against the editor's find widget (`tools/parity/checks/find_bg.py`, 2026-11-15): place,
  motion, every box, colour, pointer, count, keys, history, text position. Deliberate: no replace (VS Code's chevron on
  the left), and the third button filters the list instead of Find in Selection.
- The funnel after it (#53) is a notebook find box's filter button (`notebookFindReplaceWidget.ts`), lit while a
  filter is on; its menu ticks filters, its hover names them, and with no search typed the count is how many mods pass.
  The list gives the box 41px of room at its top, as the editor's view zone does, without moving the rows in view.
- Ctrl+F is one command (`lib/finds.ts`), which each part answers in its own way, as VS Code's Find does by what has the
  focus: Downloads, Collections, the Nexus Mods tab, Settings, Keyboard Shortcuts and Output go to their search box, a
  file to Monaco's find box, the mod list and the pages (a mod's, a collection's, the release notes: VS Code's
  `extensionEditor.ts` showFind) open this one. The part with the keyboard answers, else the open tab, else a view that
  shows; behind a window nothing does. A page's box has no Show Only Matches and no funnel (nothing there to leave out).

## Status bar

- 28px (22 + 6), padding `2px 12px`, items `margin 0 3px; padding 0 5px` (ends `0 6px`, no margin), radius 4, 12px,
  hover `rgba(255,255,255,.12)`, pressed `.18`, background transition .15s; icon and text joined by a space.
- Colour: no game set up → `#68217A` (VS Code's no-folder colour, same in an inactive window); a game → `#007ACC`,
  inactive window `#1476B8`; a game running → VS Code's debugging colours (`statusBar.debuggingBackground` /
  `Foreground`, `#CC6633` / white in Dark+), in an inactive window too, as VS Code keeps them while debugging. The
  tab strip's ▷ is greyed meanwhile, as Run is while debugging; Launch Profile is Ctrl+F5 (Run Without Debugging).
- **Different on purpose** (#104, the user's wish of 2026-12-27): on a game's tab the bar takes a pastel of the game's artwork
  with dark text (`#1F1F1F`, hover black .1, pressed .16), so one sees at once which game is open. `tint.ts` picks the hue the
  hero picture has most of, at one OKLCH lightness. VS Code's colours stay without a game, without artwork, while a game runs
  and in high contrast; the setting `status-bar-game-color` and the bar's menu turn it off. A color the user picked for the game
  (#131) shows exactly as picked, with the text (`#1F1F1F`, white or black) that has a contrast of 4.5 on it.
- Hovers appear above, with the pointer like every hover (checked live).
- Stroma's own item, as an extension's would be: Nexus Mods API (right, before the bell, while signed in and once an
  answer has told the limits): `dashboard` + "Nexus API <requests left>" (today's; the hour's once the day's are used
  up), its hover three lines (today and this hour, "n of total", when each resets on the user's clock), a click opens
  Account Status. Follows every API answer (`nexus-limits`), no polling.
- Checked in the background (`tools/parity/checks/statusbar_bg.py`, 2026-11-15): bar box, padding, shadow,
  transition, item boxes, spacing, corners, font, icon place, text rows, pointer, hover and pressed fills, the hover's
  delay (0.46 s) and missing pointer. The inactive-window blue is `statusbarPart.ts:732-733` (a window without focus
  and a folder open); the sandbox can't show it, as DevTools reports its page focused.

## Notifications

- Checked on the running VS Code: its notification centre sits 8px from the right and 8px above the status bar.
- Newest on top; container right 4, bottom 32, width the list's 450 (`MAX_WIDTH`) + border + margins = 460; toasts
  `margin 4px 4px 0` (last also bottom 4); radius 8; border `#303031`; shadow-lg (on the list inside the border);
  frosted glass once faded in; slide up and fade in 300ms CSS `ease-out`; item padding `6px 2px`, 22px lines, cursor
  pointer; icon margin `0 8px 0 6px`; info `#59A4F9`, warning `#CCA700`, error `#F14C4C`; at most 3.
- Without buttons a toast is one row (34 + border = 36) and its toolbar shows only while hovered or focused; with
  buttons the message row is 32, then a 24px row with the source (12px, `#CCCCCCB3`) and the buttons (the first
  primary `#0E639C`, hover `#1177BB`, no border, 24 high, 12px), and the toolbar always shows (`notificationsList.css:78-88`).
  VS Code adds no button of its own: Stroma's only one is Don't Show Again on warnings. The close button is "Clear
  Notification (Del)"; Delete clears the focused toast, Escape hides every toast (`HIDE_NOTIFICATION_TOAST`; they
  stay in the centre).
- Timeouts 10 / 12 / 15 s. When one runs out the toast hides, unless hovered or focused right then (its time starts
  over); in a background window it starts over once the window has focus; errors with buttons never hide by
  themselves (`notificationsToasts.ts:372-412`, `notifications.ts:636-651`).
- Checked in the background (`tools/parity/checks/notifications_bg.py`, 2026-11-15) against toasts from the parity
  extension: motion, place, order, every box and colour, rows, buttons, pointers, timeouts. Deliberate: VS Code's
  "More Actions..." toolbar button (it configures an extension's notifications; Stroma's are its own).

- Hover: a toast is a row of the notifications list (`notificationsList.ts`, a WorkbenchList), so it takes
  `list.hoverBackground` `#2A2D2E` at once, over the glass (checked live 2026-11-19: (43,45,46) in both).

### Notifications about mods

- A notification about several mods (`Notice.mods`: Track All Installed Mods) has VS Code's Expand / Collapse
  Notification chevron, always visible here; a click on its message expands it too (VS Code: a double-click). Expanded,
  it lists the mods as links to their rows, ten before they scroll, and doesn't hide by itself.

### Progress notifications

- A task in a notification (VS Code's `withProgress` at `ProgressLocation.Notification`, cancellable), checked live
  2026-12-14 against the sandbox extension's Parity: Show Test Progress: the info icon, "<title>: <message>", Cancel as
  its button, no close button, the toast staying while the task runs, a discrete 2 px `progressBar.background` bar along
  the bottom (its width the fraction done). All of Stroma's longer work is shown this way, from one list
  (`lib/workbench/operations.svelte.ts`): downloads, installs, collections, backups, moves and imports.
  Hidden, it goes on in the status bar; a failure has Retry where the work can be started again; closing Stroma asks
  while something runs (`lib/workbench/leaving.ts`), as VS Code does for running tasks.
- An edit that takes longer than 150 ms (deleting, renaming, copying) shows in the status bar only, as Explorer's file
  operations do in VS Code (`ProgressLocation.Window`).
- What an error is about is in its text, and a failed command has Show Output.
- Menus and the Quick Input close as the focus leaves them (`contextMenuHandler.ts:105`,
  `quickInputController.ts:373-377`); a tab of another game (its Nexus Mods tab, a collection, a file) brings that game
  along, as the active editor's repository does (`scmViewService.ts:311-333`).
- A tab of no game (Home, Release Notes, the guide, Stroma's own files) shows no game's data (#102, as the user asked;
  VS Code's keep the last repository): `here` in Workbench.svelte is null there, and `current` stays the last game for the work that
  runs. The side bars show apart for these tabs (`without-game` in State.toml): hidden at first; opened, a view says so with a
  button to the last game, as VS Code's Explorer does with no folder open. The game's status bar items go, its commands are off, and
  Ctrl+P has the games. The panel is the same on every tab.

### The empty mod list (#125)

- Deliberate: not VS Code's full-width welcome buttons but a block of 560 px in the editor's place (`EmptyList.svelte`, the user's
  choice from a mockup of 2026-12-28): Get Started's steps, a heading, the step's buttons, then as links a collection, the folder and
  **Change...**. The steps go once a game ran with its mods. The side bar's empty views keep VS Code's look.
- **Ready to play** (`ReadyToPlay.svelte`) stands under the rows once mods are on, until a game ran with its mods: the same three steps,
  Play <game> and Get Another Mod. Not while the list is filtered or searched, and not while a game runs. VS Code has no counterpart.

### A line under the mod list, once (#125)

- Deliberate: the first time the list's order decides between two mods, a row under the list says that the lower one wins (`Banner.svelte`
  with `below`: VS Code's banner, whose place is under the title bar). It is about this list and tells something for good, so it isn't a
  notification that goes away. **Got It** closes it, in place of the banner's close button.

### Several downloads and installs in one notification (#143)

- From the source (main, 2026-12-29): VS Code shows three toasts at most, and of those that come within 800 ms only the first
  three pop up, the others being in the centre (`notificationsToasts.ts` SPAM_PROTECTION); Stroma does the same,
  but one that says the same as a toast in sight takes its place there, also as the fourth (several downloads clicked at
  once give the same message; VS Code would show none). It never
  gathers notifications of separate work. For many files it has one progress from the start, "3 of 12 files"
  (`fileImportExport.ts`), and extension installs show in the Extensions view.
- Deliberate, asked for by the user: from the second download or install on, they share one notification
  (`lib/workbench/loads.ts`), as mods come many at once, are large and can be paused, which nothing in VS Code is. Its look is
  a progress notification's with the Expand / Collapse chevron; the rows (name, how far, icon buttons, a 2 px bar in
  `progressBar.background`) are Stroma's own. As in VS Code it has no close button while it runs, Escape hides it, and hidden it
  goes on in the status bar. The next download doesn't bring a hidden one up again.
- One alone is as before, and becomes the shared one in its place. At the end one message; it is expanded from the start only
  when something failed. Files that wait for Install share one in the same way. Questions, single errors and other long
  work aren't gathered.
- **Pause All**, **Cancel All** and **Show Downloads** leave the notification where it is (VS Code closes it on every button).

### Notification centre and bell (#30)

- From the source (1.150: `notificationsCenter.ts`, `notificationsStatus.ts`, `notificationsActions.ts/.css`,
  `notificationsCommands.ts`, Modern UI `notificationsDialogs.css`, `fontRamp.css`, `frostedGlass.css`), measured in
  Stroma through DevTools on a hidden desktop (2026-12-12).
- One model (`lib/notifications.svelte.ts`): a notification stays until cleared; a toast running out only hides the
  toast. The centre lists all of them, newest first.
- The bell: `bell-dot` while there are new ones (+1 per one added while the centre is closed, -1 per one cleared
  then; showing or hiding the centre starts over); Do Not Disturb `bell-slash` / `bell-slash-dot`. Hover: No
  Notifications / No New Notifications / 1 New Notification / {n} New Notifications / Hide Notifications / Do Not
  Disturb Mode is Enabled. Click toggles the centre. Rightmost on the right; leftmost on the left at bottom left; at
  top right it leaves the status bar for the title bar, after the layout controls ("Toggle Notifications", a plain
  `bell`).
- The centre: right 8, bottom 36 (32 without the status bar; top 36 at top right), 452 wide with its border, frosted
  glass, radius 8, border `widget.border`, shadow-lg. Header 35 high, `notificationCenterHeader.background`,
  padding `0 2px 0 8px`, title 12px semibold, "Notifications" or "No new notifications" (37 high in all when empty).
  Actions 22px, 4px apart and 4px after the last: Clear All Notifications (`clear-all`, disabled when empty),
  Configure Do Not Disturb... (`bell-slash`: Enable / Disable Do Not Disturb Mode), Configure Notifications
  Position... (`arrow-swap`: Bottom Right / Bottom Left / Top Right, ticked), Hide Notifications (`chevron-down`,
  `chevron-up` at top right). Their drop-downs hang under the button, above it when there's no room.
- The list: the toasts' rows, `notifications.border` between them, at most 400px (less what the window leaves), then
  it scrolls. Opening (and every Show Notifications) focuses the first row: outline `list.focusOutline`; Up / Down /
  Home / End move (no wrap), Delete clears and keeps the place, Escape closes and hands the focus back. Clearing the
  last one closes it; Clear All closes it first.
- Toasts don't show while it is open, and opening hides them. Do Not Disturb: only errors toast; turning it on hides
  the toasts and the centre. Kept in State.toml (VS Code: its storage, not a setting); the position is the
  `notifications-position` setting (`workbench.notifications.position`).
- Palette: Notifications: Show Notifications (Ctrl+K Ctrl+Shift+N), Hide Notifications, Clear All Notifications,
  Toggle Do Not Disturb Mode.
- Left out: Do Not Disturb by source (Stroma is the only source), `workbench.notifications.showInTitleBar` (no
  setting for its own sake), the status item's beak while the centre shows, progress notifications (Stroma has none
  yet). Escape outside the centre and the toasts only acts when nothing has the focus (Stroma's other Escape
  handlers don't all mark the key as taken).

## Dialogs (#23)

- **Different on purpose since #109** (asked for by the user, 2026-12-27): VS Code's `window.dialogStyle` is "native" by
  default (`desktop.contribution.ts:290`), so its questions are Windows' task dialogs, and Stroma's were too until 0.65.
  They are cards in the style of Stroma's sign-in now, so that all it asks looks like one program. One shell for all of
  them and for the dialogs with content (`Dialog.svelte`: the questions, the install dialog, the installer's steps, Sort
  Files, conflict rules): `editor.background`, 1 px `widget.border`, 12 px corners, the sign-in card's shadow and 300 ms
  fade (none with reduced motion), 28 px margins, icon 32 px, the message 18 px semibold, the detail 13 px in
  `descriptionForeground`; under a line the checkbox left and the buttons right (31 px high, 8 px apart, Cancel last).
  Behind it the window is dimmed by half, not blurred: the list a question is about stays readable.
- What a user of Windows' dialogs knows stays: Enter, Escape, Tab, the arrows, Alt with a button's letter (underlined once Alt
  is pressed), the focus back where it was, the taskbar button lighting up when Stroma is behind another program. The
  question goes at once when it is answered, without fading out: what was asked for follows it.
- The blue button is always the one Enter picks. That is the action (`Move to Recycle Bin`, `Replace`), but Cancel where a
  yes can't be taken back: deleting for good, overwriting a file that changed meanwhile, the risk of a ban.
- One question at a time (`questions.svelte.ts`); the core's come through `question.rs`. If the page doesn't take one within
  5 s, Windows' dialog asks it. Before there is a window (no WebView2, the uninstaller, a start from Steam) it is always
  Windows' dialog. Checked by `tools/live/questions.py`, which measures the cards.
- Used only to confirm what can't simply be undone. Delete Profile asks as VS Code's Profiles editor does
  (`userDataProfilesEditorModel.ts` removeProfile: type info, "Are you sure you want to delete the profile '{0}'?",
  Delete, Cancel); Stroma adds the detail "The mods themselves stay." (a profile there is only a load order). Was a
  quick pick before.
- Lists on a card (#129, `picks.svelte.ts`, `PickCard.svelte`; Stroma's own, in place of VS Code's multi-select quick
  pick): what is done to several mods, or one of a few ways to do it. The list is on the same card under a line and scrolls
  by itself: Select All (mixed while only some are ticked), then a row each with its box, picture or icon, name and what
  matters about it. The button says what it does and to how many ("Delete 3 Mods") and is off with nothing ticked, unless
  none is an answer too. A click beside the card doesn't close it, so ticks aren't lost. Keys: the arrows, Home / End,
  PageUp / PageDown, letters to a name, Space, Ctrl+A, Shift+click for all between, Enter for the button. One of several is
  radio buttons: the arrows choose, a double click is the button too.
- A card that comes unasked (a link from the browser) leaves the keyboard in the field the user types in until they leave it.
  Checked by `tools/live/cards.py`.

## Hovers

- 12px / 19px, padding `2px 8px` (compact and pointer hovers), border `rgba(204,204,204,.2)`, background `#252526`
  as glass, shadow-lg, radius 3; every workbench hover has the pointer, the status bar's too (6×6 rotated, offset 3,
  the box 3px from the element); fade in 100ms unless warm; delay 500; at once while another shows or within 200ms
  of one hiding (`platform/hover/browser/hover.css`, `base/browser/ui/hover/hoverWidget.*`). One line
  (`white-space: pre`), broken only where a tip has a line break (the Nexus Mods API item), as VS Code's markdown
  status bar hovers have lines.
- Hides 200ms after the pointer leaves the element unless it comes back (moving onto the hover doesn't keep it:
  `hoverWidget.ts` CompositeMouseTracker, `hideOnHover`), at once on a press, and on a key except a modifier alone or
  a key a shortcut used (`hoverService.ts:554-572`).
- Checked in the background (`tools/parity/checks/hovers_bg.py`, 2026-11-15) in the activity bar, the title bar, the
  side bar title and the status bar: delay, side, gap, centring, box, glass, pointer, timing and keys.

## Quick input

- The box is for finding something and going there: commands, searches, Go to Page, Open Profile, themes, the log level,
  recent tabs, the guide. What changes the user's mods is asked on a card (Dialogs, "Lists on a card"), so VS Code's
  multi-select pick isn't used (#129). Picks that change something and stay in the box, since typing to find the one is the
  point: Install Another Version..., Choose Its Page..., Move To > Mod or Separator..., Choose Output Mod..., Add Tool...,
  Select and Run..., Add a Game, the profile to import rules from, the library of an import or a move.
- Checked in the background (`tools/parity/checks/palette_bg.py`, 2026-11-15): the width is the content's
  (`min(62%, 600px)` plus the 1px border: 602px in all); a 2px progress strip between the header and the list; the list
  at most `floor(0.4 * window height / 44) * 44 + 6` px tall (quickInputController.ts:1020, quickInputList.ts:1388),
  PageUp / PageDown moving by the rows that show; rows at (7, 40) in the box; match highlight bold `#2AAAFF`;
  pointers grab (header padding), text (field), hand (rows); the text sits on the same rows (line-height 17 vs
  18.2 px makes no difference); no open animation. As in VS Code it is the quick
  open in command mode (`>`): without it the box searches the open profile's mods (VS Code's files), and the title
  bar's box says both on top (`openQuickAccessWithModes`); a game not open leaves only the commands. What is typed also finds the files of the
  game's folder as the game sees it (after the mods, headed "game files"; `anythingQuickAccess.ts` has its symbols and
  history in one list too): every word has to be in the path, 50 at most, each with the mod it comes from. The core looks
  in the Explorer view's compiled index (`find_game_files`), 100 ms after the last key. Enter shows the file in the
  Explorer view; the row's button shows its mod.
- Top 6px, width `min(62vw, 600px)`, radius 8, border `#303031`, shadow-xl, glass `#252526`; title background
  `rgba(255,255,255,.105)`; header padding `6px 6px 4px`; input `padding 4px 6px`, `#3C3C3C`, radius 4, focus outline
  `#007FD4`; message `padding 5px`, border `#BE1100`, background `#5A1D1D`, square; list `padding 0 6px 7px`, max
  20 rows of 22; rows padding `0 4px`, radius 4, label at 16; hover `#2A2D2E` (does not move the active row); active
  `#04395E`, white, no outline; highlights bold `#2AAAFF`; description inline, opacity .7, 0.9em, margin-left .5em. Shortcuts as keycaps at the row's right
  end (`keybindingLabel.css`, `quickInputController.ts:1149-1171`): 11px, `padding 3px 5px`, content-box `min-width 12`,
  radius 3, background `rgba(128,128,128,.17)`, border `rgba(51,51,51,.6)` / bottom `rgba(68,68,68,.6)`, inset bottom
  line `rgba(0,0,0,.36)`; in the focused or hovered row no fill and a `currentColor 30%` border (checked: widths and
  spacing identical to VS Code's).
- Dragging (`quickInputController.ts` QuickInputDragAndDropController, checked live): by the title bar or the header's
  own padding, with `cursor: grab` there (quickInput.css:80-163); clamped to the window; while in the title bar it keeps
  140px clear of the window buttons; snaps within 20px to the top (6px), to 25% of the window's height and to the
  centre; its place is kept as fractions of the window; a double-click on the drag area puts it back. Snapped to the
  top and the centre at once it is docked: the command center is `visibility: hidden` while it is open there
  (`commandCenterControl.ts`, `titlebarpart.css:146`). (VS Code also
  remembers the place across restarts; Stroma keeps it while running.) No open / close animation shows in VS Code.
- Input boxes (`quickInput.ts` InputBox): a line under the field always: the validation message (error colours), else
  "<prompt> (Press 'Enter' to confirm or 'Escape' to cancel)", else "Press 'Enter' to confirm your input or 'Escape'
  to cancel" (`padding 5px`, `margin-top -1px`). `password` shows dots; `ignoreFocusOut` keeps it open on a click
  outside, the workbench under it clickable, and Escape still closes it with the focus elsewhere (`closeQuickOpen`).
  Checked live against the same input box from the sandbox extension (`accounts_bg.py`): text, box and styles equal.
- Matching: `matchesFuzzy` (contiguous with `*` wildcards, else prefix, camel case, contiguous substring), sorted by
  match (`base/common/filters.ts`, `comparers.ts`). Keys: Up/Down wrap, PageUp/PageDown, Ctrl+Home/End, Enter, Escape;
  closes on blur.

## Customize Layout (#32)

- `layoutActions.ts` CustomizeLayoutAction, checked live with `layout_bg.py` (1.146, 2026-12-12): the title bar's first
  layout control ("Customize Layout...", codicon `layout`) and the palette's "Customize Layout..." open (or close) a
  quick pick titled "Customize Layout" with no field: the list takes the focus and the keys, open until Escape, its
  Close button or the command again (`ignoreFocusOut`). Title bar buttons Restore Defaults (`discard`) and Close,
  20x20, 4px apart and from the end. Rows: "Visibility" - Menu Bar, Activity Bar, Primary Side Bar, Secondary Side
  Bar, Panel, Status Bar, each with its icon (`layout-menubar`, `layout-activitybar-left`, ...), keys, and an eye
  (`eye` / `eye-closed`, "<name> (Select to Hide|Show)") on the active or hovered row; "Quick Input Position" - Top /
  Center (`arrow-up` / `circle`), a tick after the one in force (Center: a quarter down the window, the drag's snap
  place). A row or its eye runs the switch; the list follows any layout change, the row last picked staying active.
  Restore Defaults puts back the menu bar, the activity bar, the status bar and the quick input's place (not the parts
  shown) and the side bar to the left. Group lines as VS Code's: none on the first row, none on the active row while
  the list has the focus. "Primary Side Bar Position": Left / Right. "Panel Alignment": Left / Right / Center
  / Justify (`layout-panel-left`, ...). Not yet: Layout Density and Modes.
- Panel Alignment (`workbench.panel.alignment`; checked live with `layout_bg.py`, 2026-12-12): the body is a grid as
  VS Code's (`layout.ts`): the panel runs under the editor (Center), out to the left or right edge (Left / Right) or
  under everything (Justify), never under the activity bar, whose side keeps a 4px gap; the parts it doesn't run
  under go down past it. Every box measured from the window's edges equal to VS Code's for all four. Maximize Panel
  shows only for Center (VS Code's `when`); another alignment restores a maximized panel. Commands "View: Set Panel
  Alignment to Left / Right / Center / Justify"; View > Appearance > Align Panel. Kept in `State.toml`
  (`panel-alignment`).
- Panel Position (`workbench.panel.defaultLocation`'s live state; checked live with `layout_bg.py`, 2026-12-12):
  Bottom, Top, Left or Right of the editor. Left / Right make it a full-height column beside the editor, its card
  the column less the 4px gap (300 default and minimum, one width for both sides); Top / Bottom share one height. Its
  sash grows it away from the editor. Every box measured from the window's edges laid out as VS Code's for all four.
  Maximize Panel shows for every position but Bottom unless the alignment is Center. Commands "View: Move Panel
  Left / Right / To Top / To Bottom"; View > Appearance > Panel Position; the panel title's right-click menu (Panel
  Position, Align Panel, Hide Panel Ctrl+J). Kept in `State.toml` (`panel-position`, `panel-width`).
- Primary Side Bar Position (`workbench.sideBar.location`; checked live with `layout_bg.py`, 2026-12-12): Right mirrors
  the row - the activity bar at the window's right edge (corners and its menus mirrored: they open leftwards), the
  side bar left of it, the secondary side bar at the left edge; every box measured from the window's edges equal to
  VS Code's. Each side bar card takes the 4px gap beside it out of its size (the side bar on the right: 296 of 300).
  The title bar's toggles follow their parts left to right (Secondary, Panel, Primary) with their icons swapped
  (`layout-sidebar-left` / `-right`), as the picker's (`layout-activitybar-right`, ...). The sashes drag the right
  way (left widens the side bar on the right). Commands: "View: Move Primary Side Bar Right / Left" (the one that
  applies), "View: Toggle Primary Side Bar Position"; the side bar title's menu: Activity Bar Position, Move Primary
  Side Bar Left / Right, Hide Primary Side Bar (Ctrl+B). Kept in `State.toml` (`side-bar-position`).
- Hiding the activity bar (Customize Layout, View > Appearance > Activity Bar Position > Hidden) hides Accounts and
  Manage with it, as VS Code does. A card on the window's outer edge takes the 4px gap out of its own size
  (`paneCompositePart.ts` getFloatingInset): the secondary side bar always (296px for the default 300), the side bar
  with the activity bar hidden.
- The title bar's right-click toggles (Menu Bar, Command Center, Navigation Controls, Layout Controls) and the layout
  controls hidden one by one are kept in `State.toml` (`[title-bar]`), as VS Code keeps those settings; the activity
  bar in `[activity-bar]`.

## Home (Stroma's own, #52)

- Stroma's own page where VS Code has its Welcome page and its watermark (both were here until 0.9): the managed games,
  in a tab (New Tab, Ctrl+N, the strip's +, View > Home, at start-up with `startup-editor = "home"`) and in the editor
  area while no tab is open. VS Code has no counterpart; the parts are VS Code's: the type ramp (title 26px / 600), the
  text buttons, the split button (`button.css`: the line 4px short of each edge), menus, the toolbar's hover, the tab
  drag's line (`tab.dragAndDropBorder`), and at the foot the watermark's rows (28px, gap 8, 16px icons, key caps).
- One page in three views, as File Explorer's folder views: banners (the first game large), covers, list; the order is
  recent (Steam's own `LastPlayed`), alphabetical or custom. Both are in the View button, the empty area's context
  menu, the command palette and Settings.toml (`home-view`, `home-order`); Ctrl+wheel steps through the views; dragging
  a game (or Alt+Up / Alt+Down) makes the order custom (State.toml `home-order`).
- Home is a browser's new tab page (2026-12-19, the user's pick of four mockups): New Tab always opens Home in a new tab
  beside the one shown, so several tabs can show it (ids `home`, `home:2`, ...); View > Home goes to one open already.
  A game picked takes the place of the Home tab it was picked on; one that is open already is switched to and that
  Home tab closes.
- The strip's New Tab: an inactive tab in all it shows (icon, label, 31px row, hover fill, divider; label place, size and
  colour equal to one beside it, measured live 2026-12-15); short of room it shrinks to its +. VS Code has none: there
  a double-click on the strip opens a new file.
- A dragged game: a small copy of it at the pointer (12px, 8px from it, as VS Code's drag label), its place faded with a
  dashed outline, the landing line 3px.
- The pictures are Steam's, read from its cache on this PC (`appcache\librarycache`), never shipped or copied.
- Checked live 2026-12-15 in Dark+, Light+ and Dark High Contrast: views, orders, menus, drags, keys, no tabs, no games.

## Nexus Mods tab (Stroma's own, #87)

- VS Code has no counterpart. Its header is Home's (2026-12-23, the user's pick of six mockups, over the Settings
  editor's header and a contents list): the heading is what shows (All Mods, Updates, Tracked, Endorsed, Download
  History), with how many mods after it; then the search, Show, Filter and Sort (Home's
  View button: `monaco-button.tool`, its menu under it, left edges aligned) and Refresh. Filter says how many are on;
  Show Hidden Mods and Clear Filters are in its menu, and Clear Filters after "No mods match." too. In a narrow tab the
  buttons go under the heading.
- In pages (#100, the user's wish: one endless list is hard to find a way through; VS Code's lists have none, Nexus Mods' website does):
  80 mods each, or 20, 40, 160, No Limit. `Pager.svelte` under the cards: which show, Previous, the first, the last and the numbers
  around the open page (always as many, so the buttons stay under the pointer), Next, "..." asks for a number; its right-click menu
  has the same. Each source of each game keeps its page, also after a restart; a search has its own, clearing it leads back; another
  filter or order starts at the first. Another size keeps the first card in view. Page Down on the last card and Page Up on the
  first turn the page. No bar while all fit the smallest page. With No Limit the next 80 come as the end of the list is reached.
- Asked from Nexus Mods a page at a time (#108), what was seen in the last 10 minutes not again. The Download History is Stroma's own:
  a line under the header offers the one look through the game's mods, shows how far it is, and goes when it is done; "..." has it
  after that. Refresh, not Rescan: nothing is scanned.

## Settings editor (#21)

- In VS Code 1.147+'s modal (`modalEditorPart.ts`; Stroma's `Modal.svelte`, checked by `modal_bg.py`).
- Header (`preferences/browser/media/settingsEditor2.css:22-160`): 11px margin, 3px padding, 24px at the sides; the
  search box 26px (a 1px border, `2px 6px`, a 20px line, 4px corners, `input.background`, placeholder "Search
  settings"); 10px below it the tab row. Modern UI (`modernUI/browser/media/tabs.css:1198-1223`) draws the tabs as
  pills: `2px 8px`, 13px semibold, 4px corners, the checked one in `modernTab.activeBackground`, no line under the row.
  VS Code's "User" and "Workspace" are Stroma's "All Games" and the open game's name; Left / Right move between them. With no
  game open "All Games" stands alone, as "User" does without a folder. Its "Backup and Sync Settings" button has
  no counterpart (no settings sync).
- Table of contents (#35; `tocTree.ts`, `settingsEditor2.ts`; measured live 2026-12-26 in the sandbox, in Stroma the same
  to the pixel): 14px under the header, 200px wide with a sash (100px up to what leaves the settings 500; a double-click
  puts it back), gone when the page is narrower than 700px. Rows 22px, 24px in, the text at 54px; hover
  `settings.settingsHeaderHoverForeground` (the headings' colour at 70%), the one in view bold in the headings' colour,
  outlined while the list has the focus. A click or Up / Down brings the category's heading to the top, Enter goes on into its
  settings. Headings: 42px, 26px semibold, `10px 10px 10px 15px` inside the rows' 24px; the current one stays at the top.
  In a search the headings go, the list keeps what has matches with "(6)" behind it, nothing chosen; a click shows only
  that category until the text changes; cleared, all is back at the top.
  Different in Stroma: one level, so no fold marks (their room stays). At the
  very end of the page the last category is marked, and one that was clicked but can't reach the top stays marked until the
  page is scrolled: Stroma's are short, VS Code's last one fills many screens. Enter goes to the first setting, not to
  the heading, which can't be chosen here. Dragging the window narrower doesn't shrink the list with it.
- Rows (`settingsEditor2.css:395-470`, `roundedCorners.css:185`): 24px at the sides; without the table of contents 33px
  left (room for the gear), 24px right; inside `12px 14px 18px`,
  6px corners; "Category: " semibold at 90% and the title semibold in `settings.headerForeground`; the title is
  `inline-block`, so its line box puts the description 4px lower than its own height would; description at 90%, -1px
  margin; the control 9px under it. Hover `settings.rowHoverBackground`, focused `settings.focusedRowBackground` with a
  1px `settings.focusedRowBorder` outline while the list holds the focus (also when the focus is in the row's control).
- Choice rows: the custom-drawn select box (`base/browser/ui/selectBox/selectBoxCustom.ts/.css`; Stroma's
  `Select.svelte`, the one dropdown for every place): 320px, 26px, `2px 6px`, `settings.dropdown*` colours, 4px
  corners, codicon chevron-down 16px 4px from the right edge. Open: right under it, as wide, 1px border, 4px corners,
  `shadow-lg`; rows 22px, label 8px in; focused row `quickInputList.focus*`, hovered `list.hoverBackground`; the
  default value marked "default" right, in `pickerGroup.foreground` (10px from the edge); under the rows a pane with
  the focused value's description (`5px 6px`, 1px line above), none when it has none. Keys: closed, Up/Down/Home/End
  change the value at once (no wrap); Enter/Space/Alt+Up/Down open; open, the arrows move the focus, Enter/Tab/click
  choose, Escape/outside/blur close unchanged, the focus back on the box with its focus ring.
- Modified bar and gear (`settingsEditor2.css:255-285, 415-428`): the bar 2px `settings.modifiedItemIndicator`, 5px
  in, 15px from the top to 18px from the bottom (a 6px content box: 8px wide with the border), for a setting the file
  sets (even to its default, by hand), as VS Code's. Settings.toml holds only what is set, as settings.json: a value
  chosen back to its default resets the setting (`settingsEditor2.ts` updateChangedSetting), and a reset takes its line
  out (with the comment above it).
  The gear (`codicon-gear`, VS Code's `settings-more-action` icon) 22px, 22px left of the row and 8px down, hidden but
  on a hovered or focused row (or with its menu open), fading 0.3s. Its menu opens under it, left edges aligned
  (measured live): Reset Setting (enabled even for a default), separator, Copy Setting ID, Copy Setting as JSON -
  Stroma: as TOML, `key = value` as the file writes it. VS Code's "Copy Setting as URL" and "Apply Setting to all
  Profiles" are left out (no settings URLs; Stroma's profiles are mod lists, not settings profiles). Shift+F9 on the
  focused row and a right-click on a row open it too. Escape on it (or on Filter's) closes the modal as well, as
  VS Code 1.150's (checked live twice: `Menu.svelte`'s `passEscape`).
- Search (`settingsEditor2.ts`, `preferencesSearch.ts`, `settingsEditor2.css:33-70, 162-211`): the box has the focus
  when Settings opens (the modal leaves the focus where its content put it). At its right end the count (VS Code's
  count badge: 10px, `descriptionForeground`, `2px 4px 3px`, normal line height, 3px from Clear; "1 Setting Found",
  "N Settings Found", "No Settings Found", hidden with nothing typed), Clear (codicon clear-all, VS Code's
  `preferences-clear-input`; disabled in `disabledForeground` with nothing typed) and Filter (codicon filter), both
  22px in `icon.foreground`, 1px from the box's edge; the text stops 14px short of the count. Filter's menu opens
  under the search box, right edges aligned (measured live): VS Code has Modified, Extension ID..., Feature...,
  Tag..., Language..., Setting ID..., Online services, Organization policies, Stable / Preview / Experimental,
  Advanced, ExP Assigned; Stroma keeps Modified and Setting ID... (the rest have nothing to filter). Nothing found:
  "No Settings Found" 20px under the header, 24px in, `editor.foreground`, with " - Clear Filters" (a link that drops
  the filters) when filtering. Down from the box focuses the first row, Up from the first row goes back; Ctrl+F
  focuses the box. Matching: VS Code's local search scores words over the key, title and description; Stroma keeps a
  setting when every word is in its id, category, title, description or values (a short list needs no ranking).
  `@modified` (set in the file, see above) and `@id:a,b` work as VS Code's. Escape closes the modal even with text
  typed, as VS Code 1.150's modal does (checked live).
- **Different on purpose** (#131): the settings have plain names in six groups (Look, Mods, Downloads, Playing, Updates,
  Advanced), not VS Code's by component; the ids stay. A search also goes by words that never show (`words`: what a setting is
  called elsewhere), and lists what is set outside Settings as a last group, "Elsewhere", with a button there. A tab with nothing
  found offers the other one. The game's tab has kinds VS Code hasn't: a color, a button with its value, a box that says why
  it is off. Enter and Space tick a focused row's box (VS Code: Enter goes into the row, Space ticks).
- Dismissed Notices (Stroma's own; VS Code's list widget, `settingsWidgets.ts`, `settingsWidgets.css`): a 1px inset,
  rows 24px, the text 2px in with 40px kept clear of the actions; hover `list.hoverBackground`, the selected row
  `list.activeSelection*` with the focus ring while it has the focus, `list.inactiveSelectionBackground` when not; the
  actions (20 x 24, 2px padding, 4px corners, 2px apart) on the hovered or selected row's right end. One action, "Show
  Again", with VS Code's remove icon (`settings-remove` = codicon close): a dismissal is an item of the list, and
  removing it brings the notice back. No Add button (dismissing happens on the notice); an empty list says what comes into it, in `descriptionForeground` where VS Code would show only Add Item. Up / Down move the selection (VS
  Code's selectNextRow / selectPreviousRow). Rows show the notice's title; an id typed into the file that Stroma
  doesn't know shows as it is. Checked live against VS Code's `search.exclude` rows.
- Checked live 2026-12-12 (`tools/parity/checks/settings_bg.py`, VS Code's `workbench.startupEditor` found by search
  against Stroma's `startup-editor`): header places, the tab pill, every row offset and style, the select's size,
  colours and chevron (pixel crop), the open list's place, border, shadow, rows and description pane, and the focus
  after Escape match.

## Storage page (#39)

`StorageEditor.svelte`, from `userDataProfilesEditor.ts` / `.css`; checked live 2026-12-14 against "Profiles: Open
Profiles" in the sandbox (`.profiles-editor`, every box relative to it, equal to the pixel at 958 x 577 in the modal):

- In the modal editor part, as VS Code opens its Profiles editor now; Manage menu entry in Profiles' place.
- Sidebar 300 px (padding-left 20); the split button row 40 high (padding 0 20 0 18): the button 217 x 24 at (38, 8),
  the separator (`button.css` `.monaco-button-dropdown-separator`: 1 px `button.separator` with 4 px above and below
  on the button colour), the arrow 24 x 24. The list 15 px below; rows 22 high, 20 px in, 4 px corners, the 16 px icon,
  5 px gaps, the description at 0.9 em / 0.7. Hover `list.hoverBackground`; selected `list.inactiveSelectionBackground`,
  with focus `list.activeSelectionBackground` and a 1 px `focusBorder` outline at -1.
- The split line `profiles.sashBorder`, from 55 px down. Header 27 px in, 40 high: the title 26 px / 600, the italic
  16 px label 10 px after it (VS Code's "Built-in"; here the drive or "Own folder"). Rows 30 px into the body (15 px
  down), padding 12 0, label 600 with 5 px below, description at 0.9 opacity.
- The games table as the Folders & Workspaces one (`table.css`): header 30 px, bold, `keybindingTable.headerBackground`;
  rows 24 px with 4 px corners; cells padded 0 5. Colours VS Code has for charts (`charts.blue`, `charts.purple`,
  `charts.lines`) draw the drive's usage bar, the one part the Profiles editor has no counterpart for (the approved
  mockup's).
- Buttons under the table in VS Code's `profile-button-container` (10 px above, 10 px apart): Remove from Stroma...
  asks first (see Dialogs; warning icon, the question, the detail, the
  choices and Cancel), checked live on the hidden desktop.
- Back Up... asks what goes in with the mods (on a card: Profiles on, Downloads off; the mods always go in,
  which it says), then Windows' save dialog (`IFileSaveDialog`, as VS Code's Export), then shows
  its progress. Import Backup... (the split button's arrow, a library's menu) opens Windows' file picker, then a
  library pick (the drive's free space), then the progress. Several games picked (or Back Up All Games..., a library's
  menu and the palette) ask the same question once, then Windows' folder picker (`pick_folder`, as VS Code's Open
  Folder), one `<game> <date>.zip` each. A folder of the game's name that holds only the downloads kept when it was removed is
  taken over, as Add a Game does: they stay, the backup's beside them.
- Backups (Stroma's own, the user's request 2026-12-25): under the games, the `.zip` files Back Up... made on this PC, as
  a table like theirs. Import..., Reveal in File Explorer, Copy Path and Remove from List (which leaves the file; VS
  Code's Recently Opened has the same). One moved or deleted since says Not found.
- Make Default for This Drive (a library's menu) is a checked item, as VS Code's toggles in context menus; the drive's
  own StromaLibrary shows it checked and disabled while no other library holds it (nothing to turn off).
- Move to Library... (the mockup's pick): "Move <game> (<size>) to" with the other libraries (free space; disabled
  with "not enough room" on another drive) and Choose a Folder of Your Own...; a copy shows the same progress
  notification, byte by byte (Windows' `CopyFileExW` chunks, so a large file moves the bar too; Cancel stops mid-file).
- Not yet: the 200-350 px sash between the halves (fixed at 300 for now); the rows' inline action toolbar (their
  right-click menus carry the actions).
- Stroma's own: a game dragged onto another library moves there, as Move to Library... does; the label at the pointer says
  when it can't (running, not connected, not enough room).

## Panel and Output view (#24)

- The panel (`workbench/browser/parts/panel/panelPart.ts`, `paneCompositePart.ts`, Modern UI's cards; Stroma's
  `Panel.svelte`, checked by `panel_bg.py`, 1.150, 2026-12-12): a card under the editor, 4px from it (the horizontal
  `Sash`: 4px, ns-resize, n-/s-resize at the limits), 1px `modernPanel.border`, 8px corners, `panel.background`;
  hidden at first, 300px by default, at least 77px. Dragged under half its minimum it closes (as the side bar). Title
  strip 32px: the views as connected pane tabs (`padding: 0 16px`, `panelTitle.inactiveForeground` for inactive ones;
  VS Code's Problems, Debug Console, Terminal and Ports have no counterpart), the view's actions, a separator (1x16,
  the foreground at half strength), Maximize Panel (codicon screen-full, pressed with
  `actionBar.toggledBackground` and "Restore Panel" while maximised; the editor is hidden then) and Hide Panel
  (codicon close, "Hide Panel (Ctrl+J)"). Every action measured against the strip's right end: equal to the pixel.
- Output actions (`contrib/output/browser/output.contribution.ts`, `outputView.ts`, `browser/parts/views/viewFilter.ts`,
  `views.css:298-382`; `OutputActions.svelte`): the filter box 200px (at least 150, 400 while focused), 24px, 12px,
  input `4px 25px 4px 6px`, placeholder "Filter (e.g. text, !excludeText, text1,text2)"; "More Filters..." (codicon
  filter, 20px, flush right, `inputOption.active*` when a level is hidden) opens Trace / Debug / Info / Warning / Error
  from its left edge. The channel select (the `Select` component's `compact` size: 170x23, `2px 23px 2px 8px`,
  13.33px), Clear Output (clear-all), Turn Auto Scrolling Off / On (lock / unlock), "Views and More Actions..." (the
  ellipsis glyph, VS Code's toolbar-more) opening from its right edge. Set Log Level... (codicon gear, between the
  lock and "..."): Trace / Debug / Info / Warning / Error / Off, the current one checked, then Set As Default (disabled
  while the current is the default), opening from its right edge, 194.6px as VS Code's; the level holds until Stroma
  closes, Set As Default writes the `log-level` setting (VS Code keeps its default in argv.json). The channels:
  Stroma's log and each game's (its last run, without times); a game's has no gear, as VS Code shows it only where the
  level can be set (`output.contribution.ts`, `CONTEXT_ACTIVE_OUTPUT_LEVEL_SETTABLE`). Everything in the
  strip centres on its 32px: the tab label 5px down, the filter 5, the select 5.5, the buttons 6, as VS Code's
  (measured live 1.150; each was half a pixel off before 0.1.36). Left out: the filter's categories (one source), Open
  Output in Editor / New Window, Save Output As, Export / Import Logs, Add Compound Log: the "..." menu opens the log
  file and its folder instead.
- Narrow (`FilterViewPane`): under 600 wide and over 100 tall the filter moves into the body (margin 10px 20px, 44px
  high), as in the secondary side bar. The channel select shrinks with the strip down to 31px (VS Code 26, the
  `Select`'s own floor); tabs keep their width and the actions stay flush right.
- The view (`OutputView.svelte`): the output editor's look - Consolas 14/19 (`--font-editor`), wrapped, no line
  numbers, a 20px margin, a 14px scrollbar; lines as VS Code's log channels write them (`YYYY-MM-DD HH:MM:SS.mmm
[level] message`, other crates' lines with their name in brackets); colours from the `log` grammar
  (`extensions/log/syntaxes/log.tmLanguage.json`, ported in `logsyntax.ts`) and Dark+'s token colours (`gen_themes.py`
  SYNTAX resolves the scopes from the theme files). Filter matches in `editor.findMatchHighlightBackground`; the
  filter keeps whole entries. Smart scroll (`output.smartScroll.enabled`): a click on the last line turns auto
  scrolling on, on any other off. Ctrl+F goes to the filter, Escape clears it; Ctrl+A selects the log only. Not
  yet: VS Code underlines
  links in the log.
- Commands: "View: Toggle Panel Visibility" (Ctrl+J; View > Panel) and "View: Toggle Output" (Ctrl+Shift+U; View >
  Output), both putting the focus in the log when they show it.
- Show in Game Log in a mod's menu (the nearest VS Code has is an extension's Runtime Status): the Output on the game's
  channel, the filter the mod's name. Only offered while the game has a log.

## Keyboard Shortcuts (#22)

- The page (`contrib/preferences/browser/keybindingsEditor.ts`, `keybindingsEditor.css`; Stroma's
  `KeyboardShortcutsEditor.svelte`, checked by `keybindings_bg.py`, 1.150, 2026-12-12): in the modal as VS Code
  1.147+ opens it; padding 11px 27px; search 30px, 14px, `4px 90px 4px 10px`, with Record Keys (Alt+K, the
  "Recording Keys" badge in `badge.*`), Sort by Precedence (Alt+P) and Clear 26px apart; header 30px in
  `keybindingTable.headerBackground`, 1px under it; rows 24px, odd rows in `keybindingTable.rowsBackground`; columns
  40px / 30fr / 20fr / 15fr (actions, Command, Keybinding, Source); the pencil on hover and selection. Search, sort
  and the keys (Enter, Delete, Ctrl+C, Shift+F10, arrows, Page Up / Down) as VS Code's. Every position measured equal.
  Left out: the When column and Change When Expression (Stroma has no contexts), Show Conflicts' extension sources,
  the column sashes.
- The key box (`defineKeybindingWidget.ts`; `DefineKeybinding.svelte`): 400 wide, at least 110 high, padding 10,
  `editorWidget.background`, the resize border colour, shadow; "Press desired key combination and then press ENTER.",
  the input showing `ctrl+k ctrl+s`, the keys under it ("chord to"), "N existing commands have this keybinding" (a
  click filters to them). Enter accepts, Escape or a click away cancels, a third key starts again.
- The file: VS Code's keybindings.json rules in TOML (`User\Keybindings.toml`, `[[keybinding]]` with `key` and
  `command`; `-command` removes a default; the last binding wins). Written with the user's comments kept; watched.
- Chords (`keybindingService` / `abstractKeybindingService.ts`): the status bar messages and their timings (the
  waiting one until the next key, the "is not a command" one 10 s), Escape cancelling.
- Manage menu (`activitybarPart.ts` global activity): the gear opens it beside itself, bottom on the gear's bottom
  (measured equal), with Command Palette | Settings, Keyboard Shortcuts, Color Theme, Storage | Guide, Release Notes | Check for
  Updates... (VS Code has Profiles first and its extensions, snippets and tasks here; its help is in the Help menu only.
  Settings is what the gear is opened for most, #131).

## Accessibility (#25)

- Tab order and toolbars (`base/browser/ui/actionbar/actionbar.ts`, `statusbarPart.ts`, `paneview.ts`; Stroma's
  `toolbar` in `keys.ts`; checked live by walking Tab through both windows, 1.150, 2026-12-12): every action bar
  is one Tab stop; Left / Right move through it and wrap, Home / End go to its ends, the button used last keeps the
  stop. Title bar: the navigation buttons, the command centre, the update indicator and "Title actions" each one
  stop; the window's buttons none (VS Code's are Windows' own). Activity bar: the views as a tablist ("Active View
  Switcher", tabs with `aria-selected`) and Manage as its own toolbar, both Tab stops. Side bar: the view's actions
  ("Mods actions") one stop; section headers are stops, their actions are not (VS Code leaves those to the pointer);
  lists are one stop moved with the arrows (Tab goes on into the active row's buttons only; F2 / Delete as
  the explorer's). Editor:
  the tabs, the active tab's close button, "Editor actions" one stop, the breadcrumbs one stop (VS Code's widget is
  one focusable list). Panel: its view tabs one stop; the filter box, More Filters, "Output actions" (channel, Clear,
  auto scroll, more) and the panel's own Maximize / Hide each one stop: equal to VS Code's walk.
- Status bar: one stop (`role=status`, a live region), Left / Right through its items wrapping (from the bar: Right to
  the first, Left to the last), Home / End, Escape back to the bar; focus rings in `statusBar.focusBorder` and
  `statusBarItem.focusBorder` (white in Dark+; Dark HC sets none, so the focus ring's colour).
- Roles: the window `application`, the editor `main`; every control has a name (checked by script over the window,
  Settings, Keyboard Shortcuts and the mod list).
- Already in place: reduced motion (every transition and animation off with `prefers-reduced-motion`, as
  `.monaco-reduce-motion`), reduced transparency (frosted glass solid), the High Contrast themes (#28), VS Code's focus
  ring (`focusBorder`, 1px inside).
- Left as VS Code has it, though automatic checkers name it: the contrast of the search label, breadcrumbs and dimmed
  descriptions (the theme's own colours), a close button inside a tab, and rows spoken with more than they show.
- Not here: VS Code's screen reader optimised mode and accessible views / signals (Stroma has no text editor and no
  sounds), Tab trapping toggled by Ctrl+M (no editor to type Tab into).

## Context menus (#34)

- A side bar view's "..." shows only with something in it: Mods, Downloads, and Saves & Settings where the game has
  saves or settings Stroma knows (the Explorer's was empty, and Conflicts, Tools and Collections had the Mods view's).
- One mechanism (`contextmenu.svelte.ts`, `{@attach contextmenu(...)}`; VS Code's `contextMenuHandler.ts` / `contextview.ts`): a
  right-click opens the part's menu at the pointer, Shift+F10 or the Menu key under the focused element with the first
  item highlighted; one menu at a time, drawn by the page with the shared `Menu`; the focus goes back where it was.
  Checked by `contextmenus_bg.py` (1.150, 2026-12-12) and live by keyboard and pointer.
- Entries, VS Code's that apply: editor tab Close (Ctrl+F4), Close Others, Close to the Right, Close All (Ctrl+K
  Ctrl+W) (Keep Open and the splits: "Groups of tabs"; Reopen Editor With, Pin and the window moves have no counterpart); a
  profile tab adds its game where a file's tab has Copy Path and Reveal in File Explorer (checked live 2026-12-15):
  Launch '<profile>' (Ctrl+F5 on the open game's), Play Without Mods, Check Game Files, Load Mods When Started Outside Stroma | the side
  bar's profile actions on that profile (Set as Main Profile, Duplicate Profile..., Rename Profile..., Delete Profile...; the
  tab is shown first) | Reveal in File Explorer (the game's folder in its library; #42), Open Folder, Open Game Settings
  (TOML). No Remove from Stroma: the tab is a profile, removing the game is Home's and Storage's; status
  bar Hide Status Bar | its items ticked | Hide '<item>'; side bar title the sections ticked | Hide Primary Side Bar;
  section header Hide '<section>' | the sections (the last one shown can't be hidden, as VS Code's); profile row as
  the explorer's row: New Profile... | Rename... F2, Delete. Left out: the activity bar's menus (one view, no position
  or size settings), the empty tab strip's (none of its entries applies), Activity Bar Position and Move Primary Side
  Bar Right.
- **Several rows (#164):** an entry acts on all of them and says so ("Turn Off All", "Copy Names", "Open 3 Pages"); one that can only take one isn't there (Rename, Open, a page of its own to choose). Track,
  Endorse, Auto Update and Ignore Updates act on those that aren't yet, and are ticked or turned round once all are. Reveal in File Explorer shows all of them, as VS Code's does, but in one window for each folder, and
  not for more than ten folders. The keys do the same (Space, Del, Ctrl+C, Shift+Alt+R, Alt+Up and Alt+Down). Left out for several: Reinstall and Choose Where Files Go (each asks its own question), a new separator
  over the selected ones (it would take over the mods below them).
- Hidden sections, status bar items and the status bar itself are kept in State.toml, as VS Code keeps them in its
  storage.
- A view's empty space has a menu too (`blankMenu` in Workbench.svelte; the Explorer's root menu there,
  `explorerView.ts` onContextMenu), and so has every text box (`textInputActions.ts`: Undo, Redo, Cut, Copy, Paste,
  Select All; `textBoxMenus`), a notification (Copy Text, `notificationsList.ts`) and the Output (Copy, Select All,
  Clear Output). Ctrl+C in a list copies the names of its selected rows. Escape on a menu closes an open window with
  it, in all four windows.
- A command is found in the palette, and a page of the guide, by what it was called before too (`Command.also`,
  `guide.ts` `ALSO`), after those whose name fits.
- One definition for each action that several menus offer (`TargetCommand` in `lib/commands.ts`, `workbench/gamecommands.ts`):
  the same words and the same state everywhere, the Command Palette included.
- An empty view offers what can be done as buttons (`Welcome.svelte`; VS Code's view welcome content, `viewPane.ts`).
- Downloads and the mod list have Sort By in their menus; every archive has a menu; the Collections sections fold and
  hide as the side bar's.
- Tooltips show on the keyboard's focus too (`hoverService.ts` onFocus), and names that are cut off have one
  (`whenCut`).
- Stroma's own rows (#42): every action also sits in the right-click menu of what it acts on, in VS Code's groups
  (actions | new | move | reveal | Rename / Delete) and with the keys that work there. Checked live 2026-12-14 against
  the Explorer (1.150):
  - Which rows: a right-click on a row outside the selection makes it the selection (focused and selected); on a
    selected row the selection stays and the row takes the focus; the empty area clears both. Shift+F10 opens the
    menu at the focused row's bottom-left (a list that keeps the focus itself: its `aria-activedescendant` row).
  - Mod row (#129; the user, 2026-12-28, on pictures: 24 entries in one list were too many): Open (Enter), Open Large
    (Ctrl+Enter) | Update to X, Turn On / Turn Off (Space; "Turn Off All" for several), Move To | what it needs now
    (Turn On X, Move Below X, Ignore Requirements, Run X Again, Dismiss ...), never inside a submenu | Show Conflicts, Always
    Win Over..., Show in Game Log, Edit Notes, **Files**, **Nexus Mods** | New Mod Above..., New Separator Above... | Copy
    Name (Ctrl+C), Reveal in File Explorer (Shift+Alt+R), Rename... (F2), Delete (Del). Files: Choose Where Its Files Go...,
    Choose Parts..., Change Options..., Reinstall, Install Another Version..., Use as a Tool. Nexus Mods: Open Its Page, Copy
    Link, Track / Untrack, Endorse / Abstain from Endorsing (signed in) | Auto Update (Premium), Ignore Updates
    (checkboxes, one at a time) | Change Its Page.... The Mod view's, a mod's window's and a download's menus take both
    submenus from the same code (`ModListActions.filesEntry`, `nexusEntry`, `Downloads.nexusMenu`).
    Differs on purpose: VS Code says Enable / Disable and Open to the Side; Stroma turns things on and off
    everywhere, and says what the side is of. Do Not Disturb and the update setting keep VS Code's words.
    A mod row also marks, before its priority number, a page the account tracks (`eye`) and endorsed
    (`thumbsup`), 14 px in `descriptionForeground`, hover text "Tracked on Nexus Mods" / "Endorsed on Nexus Mods"
    (Stroma's own, as the Extensions list's row marks its state at the row end). Separator row: Turn On All / Turn Off
    All (its mods) | New Mod... (first under it), New Separator Above... | Fold All, Unfold All | Rename... (F2), Delete (Del;
    its mods stay). Empty area (also the empty list's text): Install Mod from File..., Clean Up Unused Mods... | New
    Mod..., New Separator... | Filter Mods... | Fold All, Unfold All | Reveal in File Explorer (the Mods folder).
  - Rename in place, the Explorer's (explorerViewer.ts renderInputBox): the box runs from the name to the row's end
    (22 px, input 20 px at +1, input.background, 4 px corners, 1 px focusBorder outline), the whole name selected.
    A problem turns its border inputValidation.errorBorder (no outline) and shows under it, 1 px over its edge: 12 px
    text on 17 px lines, 0.4em padding, the name in bold, VS Code's wording ("A mod **X** already exists. Please
    choose a different name."). Enter or leaving the box keeps a good name, Escape drops it; the row keeps the focus
    and the selection under its new name. The box is `RenameBox.svelte`, the profiles' too.
  - A second click on the name of the only selected mod, the list focused, renames it after Windows' double-click time
    (`lib/slowclick.ts`): File Explorer's, not VS Code's. Not on rows a click acts on (separators and mods with parts
    fold, profiles open).
  - New Separator... as the Explorer's New Folder (explorerView.ts setEditable, checked live 2026-12-15): a row with
    the same box appears where the separator goes (above the row asked on; the end from the empty area, the empty
    list included), the mods below it already shown under it. The box starts empty and quiet ("idle": no message
    until something is typed, then "A separator name must be provided."), its label "Type the separator name. Press
    Enter to confirm or Escape to cancel."; Enter or leaving it with a good name adds the separator, which takes the
    focus and the selection; Escape, or leaving it empty or taken, removes the row. The row asked on stays selected
    meanwhile, as the Explorer's folder does.
  - New Mod... is the same row with a mod's name (#129); the empty box says that the mod will be empty. Under a folded
    separator the group opens first; from the Mods menu or the palette the list is shown first.
  - Delete asks as the Explorer asks on Windows (fileActions.ts): "Are you sure you want to delete 'X'?" / "the
    following N mods?" with the list, "You can restore from the Recycle Bin.", &Move to Recycle Bin. Separators go
    without asking (only a heading).
  - Downloads row (its Manage menu): Install / Reinstall, Choose Where Its Files Go... | Show Mod, Nexus Mods (as a mod's;
    Auto Update and Ignore Updates in it for an installed download whose file is known: VS Code's extension menu,
    `0_update`; it has only Auto Update, Ignore Updates is Stroma's, decided with the user on #46) | Reveal in File
    Explorer, Delete (asked as above; its archives and their `.meta` notes go to the Recycle Bin, installed mods
    stay). Ignored: the row has no Update button but `codicon-sync-ignored` (hover "Updates ignored"). Auto Update
    installs a found update without asking, in place of the mod (Mod.toml `updates`, kept by the update); a game with
    such a mod reads its updates when it shows (Nexus's files: no API requests).
  - Profile row: New Profile..., Duplicate... | Rename... (F2), Delete.
  - Differs: Move To is Stroma's own (the Explorer moves by drag or cut and paste): Top (first in the first
    separator's group), Bottom, or right after a mod or separator picked in a quick pick (first in its group).

## Scrollbars

- Overlay, not native: 8px under Modern UI (`MODERN_UI_SCROLLBAR_SIZE`, modernUI.contribution.ts; 10 without it), slider
  radius 4 (roundedCorners.css), 3px in the tab strip and breadcrumbs; slider `#79797966`, hover `#646464B3`,
  active `#BFBFBF66`; fade in 100ms; the 800ms fade starts the moment the pointer leaves (or a slider drag ends off
  it), and a scroll without the pointer over it shows the bar for 500ms (`scrollableElement.ts` `_hide` /
  `_scheduleHide`; the old note "hide 500ms after the pointer leaves" was wrong) (`base/browser/ui/scrollbar/*`).
- Shadow under the top edge while scrolled (`useShadows`, on by default): 3px tall from 3px in,
  `var(--vscode-scrollbar-shadow) 0 6px 6px -6px inset` (`scrollbars.css`); off in the tab strip
  (`multiEditorTabsControl.ts`) and breadcrumbs (`breadcrumbsWidget.ts`).
- The wheel (`scrollableElement.ts` `_onMouseWheel`, `mouseEvent.ts` StandardWheelEvent): 50px per notch
  (`wheelDelta / 120 * SCROLL_WHEEL_SENSITIVITY`, so Windows' lines-to-scroll setting doesn't apply; the browser's
  native scroll was 100px), the stronger axis only, Shift sideways, Alt ×5 (`fastScrollSensitivity`), rounded away
  from zero; the tab strip turns it sideways (`scrollYToX`). Lists jump (`smoothScrollDuration` 0); the side bar's
  split view glides over 125ms, ease-out cubic from 10ms in (`splitview.ts`, `SmoothScrollingOperation`).
- Checked live 2026-11-19 (`tools/parity/checks/scrollbars_bg.py`, the mod list against the sandbox's Explorer, 120
  rows): bar 8px at the edge, slider radius 4 and fills, arrow pointer, fade 0.05s / gone 0.82s (VS Code 0.05 /
  0.83), one notch 50px (both), the top shadow, a track click centring the slider on it (both).

## Import from Another Mod Manager

- VS Code brings a profile in from File > Preferences > Profiles (Import Profile...: a source picked, then what of it, with
  its parts ticked). Stroma's is in File beside Import Backup..., as a pick of the setups found (Mod Organizer 2, Vortex)
  and Choose Folder..., then a card with the profiles, all ticked; the copy is a progress notification.
- Differs: it copies files, so the card says how many mods and how much, and the end names what needs
  fixing or couldn't be copied. A game just added is asked about when one of them has mods for it.
- Left out, as Stroma has nothing they could go into: Vortex's single files that another mod should win, and
  Mod Organizer 2's saves per profile.

## A game whose files were changed

- VS Code checks its own files at start and, when they were changed, says so and goes on ("Your Code installation
  appears to be corrupt", with Don't Show Again: `integrityService`). Stroma does the same with a game's folder: a launch
  goes on, and only what is new there is told, with Check Game Files.
- Differs: the first launch of such a game asks (Play Anyway, Clean Up...), as the files belong to a game, not to
  Stroma, and one of them may have to move for Stroma's own.

## Behaviour audit (#17)

- Every part's pointers, hovers, clicks, keys, drags and focus are checked live by the checks in `tools/parity/checks/`
  (each part's section says which). Right-clicks everywhere: `contextmenus_bg.py` (2026-11-19). VS Code opens a
  context menu on tabs, the tab strip, list rows, the activity bar, the side bar title, section headers and the
  status bar; Stroma only on the title bar: #34 (with VS Code's entries per part).

## Updates and first run (#27)

- One app per PC, as VS Code's User Setup (#36): this PC's data in `%APPDATA%\Stroma` as VS Code's in
  `%APPDATA%\Code` (`User\` for the settings, keybindings, state and records; `Logs\` beside it); development builds
  in `Stroma Dev` (VS Code's builds from source: `Code - OSS Dev`). The games' setups live in libraries
  (`libraries.rs`), Steam's model, which VS Code has no counterpart for. The setup page of 0.1.0-0.1.41 and its
  install index are gone: installing becomes `StromaSetup.exe`, VS Code's Inno Setup wizard (step 3 of #36). The first
  window opens at VS Code's empty-window size (`DEFAULT_EMPTY_WINDOW_SIZE` 1200 x 800, window.ts) until a library is
  known, then at `DEFAULT_WORKSPACE_WINDOW_SIZE` (1440 x 900). Every hand-over to the next Stroma (Restart to Update)
  is Stroma's own (`handoff.rs`): VS Code's restart closes first and reopens, Stroma keeps the old window until the
  new one has drawn, centred on it. WebView2 missing: a warning with its download, before any window.
- Installing: `StromaSetup.exe` (`tools/release/StromaSetup.iss`) is VS Code's User Setup script (`build/win32/code.iss`
  with `InstallTarget` user) cut to what Stroma has: Inno Setup's modern wizard, `{userpf}\Stroma`
  (`%LOCALAPPDATA%\Programs\Stroma`) with `PrivilegesRequired=lowest`, the Start Menu folder, the tasks "Create a
  desktop icon" (unticked) and, for VS Code's "Register Code as an editor for supported file types", Stroma's one file
  type (`.stromalibrary`, ticked), "Run Stroma after installation" for silent runs, the Launch checkbox at the end; the
  app mutex (`StromaUser`, held by release builds as VS Code holds `vscodeuser`) with `CloseApplications=force`, the
  setup mutex, and VS Code's warning when the user installer runs as an administrator. Messages beyond Inno's are VS
  Code's (`messages.en.isl`: "Create a &desktop icon", "Additional icons:", "Other:", the finished label and the
  uninstall question). Wizard images at VS Code's seven scales and sizes, Stroma's icon fitted in the box VS Code's logo
  takes (white, as Code - OSS's). Left out: languages (English only), the licence page (no licence until #13), PATH and
  the Explorer "Open with" entries (Stroma has no command line), the Copilot pages, Quick Launch. Stroma's own,
  beyond VS Code's, first install only (afterwards Settings has them, so an update never undoes a choice made there):
  "Open Nexus Mods download links with Stroma" (unticked, naming the program, when another has them) and "Install
  with Stroma" on archives' right-click menu; `Stroma.exe --shell` writes both, the uninstaller's `--shell off` takes
  them back (the links to the program that had them). Updates stay Stroma's own exe swap (see Updates).
- About is a card (see Dialogs) with the versions and Copy, the parts of VS Code's (`nativeDialogHandler.ts` about).
- Uninstalling: Inno's uninstaller as VS Code's (its question "Are you sure you want to completely remove Stroma and
  all of its components?", the program, the shortcuts, the file type and the Apps list entry removed). VS Code keeps
  its user data and asks nothing more; Stroma keeps everything by default too and then asks once (`Stroma.exe
--uninstall`, Windows' task dialogs, Keep Them as the default): remove the settings and the Nexus Mods sign-in, or
  those and libraries, each library asked for on its own with its downloads deleted or kept: its games' folders go to
  the Recycle Bin (for good only after VS Code's "Failed to delete using the Recycle Bin" question), any other file in
  it stays. The games are never touched. Silent uninstalls ask nothing.
- A second start (`launchMainService.ts`: the running main process takes the new start's arguments): VS Code's
  `window.openWithoutArgumentsInNewWindow` decides, `on` by default on Windows (a new empty window), `off` focusing
  the last active window (`windowsMainService.openExistingWindow`). Stroma has one window, so it does what `off` does
  (decided in #36): the running Stroma comes to the front, restored if minimized, and the new start quits. One per
  user data folder, as VS Code's IPC handle is (development builds and tests stay apart): a named mutex marks a
  running Stroma, a message-only window takes the arguments (`WM_COPYDATA`), the sender lets it take the foreground
  (`AllowSetForegroundWindow`). A Stroma taking over in Restart to Update claims the mark without handing over.
  Tested 2026-12-13 on a hidden desktop: the second start quit in 0.1 s and the first logged it.
- First start until 0.65.0 (#36; the card now: the entry after the next): VS Code's "Welcome Onboarding 2026" (`contrib/welcomeOnboarding`), what a new VS Code install
  shows (`workbench.welcomePage.experimentalOnboarding`, on by default, replaced opening the Get Started walkthrough:
  `gettingStarted.ts` skips the walkthrough while it is on), over Home. Shown when no version ran before
  with this user data (VS Code: its storage `isNew`), once: ending it any way counts. A card over the blurred window
  (960 x 570 at most), two steps with progress dots: sign in (the logo, "Welcome to Stroma", Continue with Nexus Mods;
  signed in: the check and "You're signed in."; footer "Continue without Signing In" or "Continue") and Make It Yours
  (the Ctrl+Shift+P tip, the colour themes as preview cards picked at once, Back and Get Started, "Sign in with Nexus
  Mods" in the footer while signed out). VS Code's CSS and strings (1.147), its keys (Escape, the close button and
  the backdrop end it; Tab stays inside; arrows, Home and End move between the theme cards and pick them; the
  window's shortcuts wait). Stroma's differences: one sign-in button (one provider), no terms notice (VS Code's is
  GitHub's), four themes in one row (VS Code's four when it leaves out Solarized), cards previewing a mod list (VS
  Code's show code), the window's buttons above it (VS Code's are Windows' own). Measured with
  `tools/parity/checks/onboarding_bg.py` 2026-12-13: every shared part matches (boxes, type, colours). The first
  start also adds libraries found where Stroma makes them (`X:\Stroma`, `X:\<folder>\Stroma`) on the PC's drives:
  a reinstall, or libraries brought from another PC.
- Sign-in at the first download (#125; `SignInFirst.svelte`, `NexusAccount.signInFor`): VS Code asks for an account when a feature needs
  one ("The extension 'X' wants to sign in using GitHub.", a modal). Here the first start's card in a small form (520 px, as tall as its
  text), as the user approved it: it names the mod, says what a free account and Premium do next, and has Create an Account, Not Now and
  Continue with Nexus Mods. Every download from Nexus goes through it: a mod's page, a dragged download, a collection (asked once), a
  link from the site, a file for the game's version. Signed in, the download goes on and the account dialog stays away.
- Mod lists as documents (the user's wish, 2026-12-25; `library/saved_order.rs`, `workbench/modlists.ts`): VS Code's text files. What
  Undo covers is a change (order, on and off, separators, parts, winners, ignored conflicts): the tab's dot, Save (Ctrl+S), Save All
  (Ctrl+K S), Revert File, the question before the tab closes; undone back to the saved list it is clean again. Launching saves first
  (`debug.saveBeforeStart`). Stroma's differences:
  - Closing Stroma asks too, where VS Code's hot exit brings the changes back without a word (`files.hotExit`): a game started from Steam
    meanwhile would play another list than the one last seen. After a crash they do come back, with the dot.
  - What does something to the disk is done at once and is in the saved list too, as VS Code's Explorer: installing (a collection's order
    included), renaming, deleting.
  - A list changed from another view while no tab has it open is saved at once: there is no tab for a dot.
  - Auto Save is for mod lists alone (`auto-save-mod-lists`), off as `files.autoSave` is.
- First start (#125; `FirstStart.svelte`, `workbench/welcome.svelte.ts`; the user's choice from a clickable preview, 2026-12-28): VS Code's
  onboarding card (`OnboardingCard.svelte`: the same box, corners, blur, fade and footer), with something of the user's own in it: the setups
  other mod managers have on this PC, then the games found, as covers. A setup leads on to what comes along and to the copy (three steps
  with VS Code's dots); a cover adds its game. Differences on purpose: no sign-in (it comes at the first download, when it is needed),
  no theme (Settings has it), and no page of its own for Get Started (its three steps stand where they happen, over the empty mod list
  and under the first mods). Closed with a copy under way, that goes on in its notification. Help > Get Started opens it again.
- How script mods work together (#169; `ScriptsTogether.svelte`, `workbench/scriptstogether.ts`): what VS Code would tell in a walkthrough's
  page, in the same card with its dots, in three steps, as it is read once and then done with. A notification leads to it the first time
  two mods of a game change one script, once per game (`explained`); Help > How Script Mods Work Together opens it again, and is there only
  when a game in the library merges scripts. **Show Conflicts** is among the notification's buttons only when one of the two loses something.
- Adding a game asks nothing (#125): its mods go to the library on the game's drive, which the empty list shows with **Change...**; its
  folder is looked at by itself, and only what Steam didn't put there is told, in a notification with **Clean Up...**.
- Help > Report a Problem... (#69, `ProblemReport.svelte`) is VS Code's Report Issue: what goes along, each part with a box and its text to
  read, and GitHub's form with what is known filled in. Its own: a tab instead of a window, no fields for a title and a description (they are
  written in the form, where the answers come too), and a file to drag in, as the log and a mod list are too long for an address.
- The guide (`src/lib/guide.ts`, `GuidePage.svelte`): Help > Guide is VS Code's Help > Documentation, in a tab instead of the browser (the
  user's wish: nobody is sent away, it needs no network, and it is this version's). The tab is VS Code's Markdown preview: its styles
  (`Markdown.svelte`, shared with the release notes), links to pages turn the same tab, Ctrl+F. Stroma's own: breadcrumbs to the
  chapter, and Go Back / Go Forward through the pages read.
- Stroma's own too: Search Guide..., and guide rows in the Command Palette, in a group under the matching commands as VS Code's "similar
  commands" are. VS Code's palette doesn't search its documentation; a mod manager's user doesn't know the words yet. At most three
  rows, from three letters on, never above a command, and only pages called so (else the one that says most of it), so that the palette
  stays a list of commands.
- The game-file check's card (`GameCheck.svelte`, the user's request 2026-12-15; Stroma's own, VS Code has no such
  check): the onboarding's card (`OnboardingCard.svelte`, shared with the onboarding) and its sign-in step's layout,
  a large codicon where the logo is. It locks the window while a check or a clean-up runs (no close button, Escape
  and the backdrop do nothing; Cancel stops the check), shows the bytes read on VS Code's 2 px progress bar (the
  status bar shows the check too), then the result in place: a clean folder (Continue; Read Every File after a quick
  check) or the files found with Clean Up and Not Now, where the sign-in step turns into the account. The files have
  ticks by folder with one for all on top (as the cards' lists have it), and under them a choice of three: move
  to Found Files, to Game Output (a copy stays in Found Files), or delete. Clean Up takes two
  presses (`SureButton.svelte`, the user's request 2026-12-31, #161; VS Code asks in a dialog): the first turns its label into the
  question, Escape, leaving it or other ticks turn it back. A game Stroma doesn't support yet only gets the list.
- The running game's card (`GameRunning.svelte`, the user's request 2026-12-15, after MO2's lock; VS Code has no such
  thing): the same card, over the window while a game starts or runs.
- Libraries in the File menu, where VS Code has Add Folder to Workspace...: Add Library... (Windows' folder picker:
  the library picked, or the `Stroma` folder in it, or, asked first, a new library there) and Find Libraries (the
  first start's search on demand), then Storage, Back Up All Games... and Import Backup..., and VS Code's Preferences
  submenu with what Stroma has of it (Settings, Keyboard Shortcuts, Color Theme). Opening a `Library.stromalibrary` in Explorer adds its library too.
- Updates from `abstractUpdateService.ts` / `updateService.win32.ts`: `update.mode` none / manual / start / default,
  first check 30 s after start (Stroma: 3 s, the check takes under a second), then hourly (default); Windows
  downloads at once in the background. States Idle,
  CheckingForUpdates, AvailableForDownload, Downloading, Ready, Updating map to `update.rs` `UpdateState`. A manual
  check with nothing found: "There are currently no updates available." The update is a signed Stroma.exe
  (`latest.json` + minisign signature, Tauri's signer key), written in full beside the running one (`Stroma.new.exe`); then the
  running exe is renamed to `Stroma.old.exe` and the new one to `Stroma.exe`, and the next start removes what is left. A check or download that fails (a signature that doesn't
  match included) goes back to Idle, as VS Code's (`updateService.win32.ts`: `State.Idle(type, message)`), so the next
  check tries again; the message shows only for Check for Updates... (VS Code's `explicit`). Tested 2026-12-12 on a
  hidden desktop: a tampered exe from a local `STROMA_UPDATE_URL`, and WebView2 missing
  (`WEBVIEW2_BROWSER_EXECUTABLE_FOLDER` pointed at an empty folder: the warning, Cancel quits).
- Quitting with an update Ready installs it (Windows background updates apply on quit: `inno_updater` on shutdown);
  Stroma swaps the exe in on `RunEvent::Exit`, unless the exe was replaced while it ran (`desktop::file_id` differs
  from the one at start). While Ready the checks go on (`readyStateCheck`): a newer
  version downloads in its place (VS Code's `Overwriting`, then Downloading, Ready), failing it is Ready again.
  Tested 2026-12-13 with a local `STROMA_UPDATE_URL`: 0.1.41 ready, 0.1.42 took its place, closing swapped it in; a
  replaced exe was left alone.
- Not taken: `update.restartWhenIdle` (VS Code: "Only supported on macOS"), `update.enableWindowsBackgroundUpdates`
  (Stroma's downloads are always in the background), `update.showReleaseHighlightsVideo` and
  `update.showPostInstallInfo` (experiments, off by default).
- The gear's badge (`updateTitleBarEntry.ts`, `activitybarPart.css`, `progressService.css`): NumberBadge "1" "New
  Stroma update available." when available or ready; ProgressBadge for checking / downloading / updating; the hover
  "Manage - <description>". Menu entries Check for Updates... / Checking for Updates... / Download Update (1) /
  Downloading Update... / Restart to Update (1) / Installing Update...; the title bar entry only for available, ready,
  a download the user asked for, and restarting.
- Release notes (`releaseNotesEditor.ts`, `update.contribution.ts`): the tab "Release Notes: <version>" with the
  product icon, opened as an editor tab (`ACTIVE_GROUP`, not a window) after a major or minor update (`last-version`
  in State.toml, VS Code's `lastKnownVersion`), unless `update-show-release-notes` is off (`update.showReleaseNotes`);
  Help > Show Release Notes. `update-title-bar` (`update.titleBar`) hides the title bar's update button.
- Outdated build reminder (`outdatedBuildReminder.ts`, `update.showOutdatedBuildReminder`): 60 days after the
  version's release date (its CHANGELOG heading: VS Code's `product.date`; none in development builds), on window
  focus, at most once in 30 days (`outdated-build-reminder-shown` in State.toml; a time in the future doesn't count),
  the neutral banner (`bannerPart.ts`, `bannerpart.css`: 26 px under the title bar, side bar background, info icon,
  underlined action links 12 px apart, "Close Banner"): "This version of Stroma is {age} old. Update to get the
  latest features and fixes." (`fromNow(date, false, true)`), actions by state: Check for Updates / Download Update /
  Restart to Update (passing states keep theirs); no Open Download Page (no `downloadUrl`: Stroma updates itself).
- Boolean settings (`settingsTree.ts` SettingBoolRenderer, `settingsEditor2.css:648-674`): the 18 px checkbox 9 px
  before the description, which toggles it too; 26 px below; the modified bar 23 px from the bottom. Checked live
  against `editor.formatOnSave`: title 12 px down, the row 35.4 px, the description 41 px in. The text is CHANGELOG.md's section, built in; styles from the markdown webview's defaults.

## Installing mods (#5)

- From VS Code's Install from VSIX... (`extensions.contribution.ts`): a palette command and an entry in the view's
  "..." menu (Views and More Actions..., group `3_install`), Windows' file picker titled "Install Mod from File",
  several files, a filter "Mod Archives (\*.zip;\*.7z;\*.rar)", the button "&Install"; afterwards the info notification
  "Completed installing mod." / "Completed installing mods.".
- Files dragged over the window shade the editor area as VS Code's editor drop overlay (`editorDropTarget.ts`,
  `editordroptarget.css`: `editorGroup.dropBackground`, opacity over 150 ms ease-out; High Contrast a 2px dashed
  `activeContrastBorder` outline), with "Install into Cyberpunk 2077 · Default" on it (`.drop-into-prompt`). Over the mod
  list there is its line instead. For files that aren't archives, and with no game open, the label at the pointer says
  why nothing would happen. Tauri tells of the drag as it comes, moves, drops and leaves; `drag.enter` takes it to the
  same targets as a drag inside the window.
- A name already installed asks (see Dialogs), as VS Code's explorer before replacing a file (warning type,
  "... already ... Do you want to replace it?"): Replace / Keep Both / Cancel.
- Tested 2026-12-12 on a hidden desktop: drops (Tauri's drag events), the picker, Replace (kept on and in place),
  Keep Both ("Cool Mod (2)"), a non-archive refused. 7z: the 14 7z mods in the user's downloads (LZMA2, BCJ, BCJ2)
  unpack byte for byte as 7-Zip unpacks them.
- rar archives go through 7-Zip (as MO2, which ships the same `7z.dll`), fetched into `Tools\7-Zip\` at the
  first start or on demand. While it downloads the status bar shows VS Code's window progress
  (`progressService.ts` `withWindowProgress`): one item, last on the left before the status message, `$(loading~spin)`
  and "<title>: <message>" ("Setting up 7-Zip: Downloading (45%)", then "Installing"), shown 150 ms after the work
  starts and for at least 150 ms; its context-menu name "Progress Message". Tested 2026-12-12 on a hidden desktop:
  the start-up fetch, a real rar mod (identical to 7-Zip's own unpack, plus Mod.toml), and the fetch on demand with
  its progress (4% ... 100%, Installing).
- DMM layouts (Crimson Desert, no VS Code counterpart): `library/dmm.rs` joins `files\`, `raw\` and 4-digit group
  folders into game paths (folders holding .pamt/.paz stay), reads manifest.json / mod.json / modinfo.json into
  Mod.toml (title, version, author, description) and drops it; a path two groups both hold is refused. Installing is
  two steps (`install.rs`): stage (unpack into `Mods\.installing\<n>`, find the root, prepare) and finish (Mod.toml,
  move in). Tested 2026-12-12 on a hidden desktop with the 137 archives in the user's downloads: none left a wrapper
  folder or manifest.
- Mods with parts (`dmm_pack.json` modules; variants: top folders holding the same game paths) wait for the install
  dialog (`InstallDialog.svelte`), on the shell of all dialogs (see Dialogs), the icon's place holding the mod's picture
  (128 x 72). Its content is Stroma's own (the approved preview): parts as rows,
  checkboxes or radios (VS Code's checkbox, round), a count line. Several archives: plain ones install at once, the
  rest ask one after another. In the mod list a mod with parts is a collapsible tree item (closed at first, a single
  click folds, Left / Right as for folders) with its parts as rows under it; its ⚙ is a tree item action, shown on
  hover, selection or focus. The choice is the profile's (`Load order.toml`: `modules = [...]` / `variant = "..."`).
  Tested 2026-12-12 on a hidden desktop with True Double-Jump 1.0.9c, DamiElf Body 2.5.1 and Smaller Crosshair.
- The dialog asks Nexus Mods as it opens (`nexus/lookup.rs`, no counterpart in VS Code; MO2 finds a download's page
  by its MD5 too): `fileHash(md5)` on the v2 GraphQL API, no sign-in; else MO2's `.meta` keys (`modID`, `fileID`,
  `version`, `name` only), else Nexus's file name. Meanwhile the line spins ("Looking up on Nexus Mods..."); the
  picture (the page's thumbnail) fades in over 0.3 s. The page link opens in the browser (`open_link`, Nexus pages
  only). Mod.toml gets `nexus-id`, `nexus-file-id` and `picture` (`Mod picture.<ext>`, the page's full picture).
- Native files (`dmm.rs`, no VS Code counterpart): an `.asi` / `.addon64` / `.addon` / `.dll` at a mod's (or part's)
  top moves into its `bin64\` with the top `.ini` files, same-named files and the top folders that aren't the game's
  pack roots (the list from game 1.0.0.3576's indexes). Tested 2026-12-12 with the 137 archives: 112 mods got a
  `bin64\`, none kept a native file at its top; Outfit Manager, SmartLoad, DesertLink, CDAL and mixed mods (Heroine of
  Pywel, Camp Happens) checked by hand.
- Installing is window progress too (`withWindowProgress`, as the 7-Zip set-up): "Installing Mods: <archive> (2 of
  5)", one item for the whole run (ended once, so the 150 ms delay doesn't restart per archive). Tested 2026-12-12
  with 10 archives: every step seen, the item gone afterwards.

## Downloads view (#10)

- VS Code's Extensions view (`contrib/extensions/browser/*`, Modern UI's padding.css; measured live with the
  sandbox's Extensions view, 2026-12-12), in the side bar card: the title "Downloads" with Refresh, Open Downloads
  Folder and "..." (Change Downloads Folder..., Reset Downloads Folder, Install Mod from File...); a 41 px header with the search box (26 px,
  4 px 8 px in, "Search Downloads": name, author and file names, every word); sections Not Installed and Installed
  with VS Code's count badge (a 19 px pill, 10 px text, `badge.background`, 6 px in from the header's end), hideable
  as any side bar section. Each section's list is virtual, as VS Code's listView: only the rows in view (and
  tree.ts's overscan) are in the page. Tracked (#47) is the last, while a Nexus account is signed in: the account's tracked mods
  of the game, as VS Code's Extensions view lists one extension in several sections (Installed and Recommended); the
  same rows, page and menu as a download's (one that is downloaded is that download). One not downloaded has Install
  (Premium: its main file downloaded and installed, a quick pick when the page has several) or Download (a free account:
  its files page, where Mod Manager Download brings it back), and its page lists the files on Nexus Mods in the
  downloaded files' place, each with that button. A download's menu has Track / Untrack. Its header's Refresh (Refresh Tracked Mods) is the only thing that asks Nexus for the tracked and
  endorsed lists again: they are read once a run (each costs a request of the account's allowance), the view's
  Refresh leaves them, and Track / Untrack / Endorse change the copy kept. Track All Installed Mods (the view's "...",
  the Mods menu, the palette's "Nexus Mods: Track All Installed Mods") tracks every installed mod's page not tracked
  yet, asked first (see Dialogs: "Track N installed mods on Nexus Mods?", the cost
  in requests, Track / Cancel); none left says so in a notification.
- Rows as the Extensions list's, every box equal to VS Code's: 72 px, 4 px in, 16 px before the 36 px picture (the
  Nexus page's thumbnail; a package icon without one), the name semi-bold in a 20 px header 4.5 px down with the
  version (11 px) where VS Code puts the install count, the summary dimmed (`descriptionForeground`, normal line
  height), a 26 px footer with the author (11 px semi-bold, dimmed; "· n files" for a page with several) and the
  action: Install (the prominent 11 px button, 18 px, 2 px down) or, once installed, the Manage gear (22 px). The
  gear's menu is also the row's right-click menu: Install / Reinstall, Nexus Mods. Up / Down / Home / End
  move, one Tab stop per list. Sorted by name.
- A download is the archives of one Nexus page (an archive Nexus doesn't name is one of its own; `library/
downloads.rs`), from the notes and file names (`nexus/lookup.rs`: the notes win but for the file's own name and
  version, as Nexus wrote them). It is installed when a mod's `Mod.toml` names one of its archives (`source`) or its
  page (`nexus-id`). The pages' names, summaries, authors and pictures come from Nexus's GraphQL
  `legacyModsByDomain` (no sign-in, 50 a request with `count`: the answer is paged by 20), kept for the run;
  Refresh asks again. Nexus out of reach: the notes' names stay.
- The folder: the game's `Downloads\` in the library, or one chosen with Change Downloads Folder... (Windows' folder
  picker), kept for this PC in `User\Games.toml` (`downloads`, ROADMAP); Reset Downloads Folder (only while one is
  chosen) goes back to `Downloads\`. The open view is remembered
  (`side-bar-view` in State.toml), as VS Code remembers the open viewlet.
- Tested 2026-12-12 on a hidden desktop: five of the user's archives copied in, one installed from its row, the
  menus, search, then the user's CDDownloads (189 archives, read only) as the chosen folder: 55 rows, every page's
  picture and name, Refresh 0.6 s; the view back after a restart.
- Its page is in the Mod view ("The Mod view"). It is VS Code's extension
  page in a narrow editor (`extensionEditor.css`, measured live at 400 px): a header 20 px in, the name 20 px
  semi-bold and wrapping (VS Code: 26 px on one line; mods' names are long), a 14 px subtitle (author, endorsements, the Nexus page link, the version) whose entries a 1 px rule separates 14 px
  either side, then the 11 px label buttons (22 px; Install prominent)
  and the Manage gear; the tabs on a 36 px bar (11 px capitals,
  `panelTitle.*Foreground`, the open one underlined in `panelTitle.activeBorder`, `panelSection.border` under the
  bar). Nexus's pictures are banners, so the picture runs across the top (the approved design) where VS Code puts a
  128 px icon beside the name. **One page for a mod, installed or not (#144):** as
  an extension's page is the same before and after its Install. Not installed, it has the one tab Nexus Mods (Description,
  Changelog, Downloads); installed while it shows, Files, Conflicts and Notes join and what was read stays where it was.
- Downloads there is one list of the mod's files (`lib/pagefiles.ts`), each once with where it stands (installed, downloaded, on
  Nexus Mods) and the button for the next step; versions something newer took the place of are folded at the end. The row in the
  view says "3 files" or "1 of 3 installed". **Install** takes the one file that waits; of several, **Install...** asks with a
  pick, the main file ticked. Above the files, Requirements: each
  with where it stands in the open profile (the warning colour for those not installed or switched off), the
  author's note, and Switch On / Get / Ignore / Warn Again / Open. Tested 2026-12-12 on a hidden
  desktop.
- Reinstall and Install Another Version... in a mod's Files menu (`extensionsActions.ts:1462`, `:1665-1700`, Install Specific
  Version...): a pick of the mod's archives, then its page's files, those of the same file first, the installed one
  ticked. As in VS Code, a version that was picked isn't updated by itself: Auto Update goes off. A free account gets
  the page's files on the page.
- Choose Its Page... (Change Its Page... once it has one) in a mod's Nexus Mods menu (Stroma's own; two picks one after the other as VS Code's multi-step input): the
  page, by a search on Nexus Mods or a pasted link, then the file of it that is in, which updates go by. A mod folder
  that came from Mod Organizer 2 brings its page along (`meta.ini`, `library/meta_ini.rs`).
- Update All Mods... and Check for Mod Updates (`extensions.contribution.ts:716`, `:777-799`): Mods menu and Command
  Palette, Update All... also above Show > Updates in the Nexus Mods tab. Stroma never updates by itself (#46): a list
  with every waiting mod ticked comes first, which also names those the user changed. One notification for all of them,
  one that says what came of it; one that fails leaves the others. Premium only: a free account gets each file on its
  page. The number that waits is on Downloads' icon (`extensionsViewlet.ts:1013-1056` StatusUpdater).
- Looked for by themselves (`workbench/modupdates.svelte.ts`, #81), VS Code's `extensions.autoCheckUpdates` (on by default there; off here until Nexus Mods agrees to it, asked 2026-12-27):
  every game once a day (VS Code: every 12 hours), not while a game runs. Differs: one notification says what is new since the last time,
  as the mods of a game that isn't open show nowhere else but on Home; VS Code only counts on the icon.
- The Downloads view lists those with an update first, as VS Code's installed extensions (`extensionsViews.ts`), but in every order: VS Code
  leaves them where they are once an order is chosen.
- Updates (`nexus/files.rs`): each page's files from Nexus's GraphQL `modFiles` (no sign-in, 20 pages a request),
  kept for the run. The installed file's update is a newer current file in its file group; else the page's only
  current main file, if newer; else a newer current file of the same name without its version words. Newer means a
  later upload: version strings are never compared, as authors write them any way. An installed file no longer
  current with nothing after it is retired. An Updates section (only when it has rows) lists them first, each with
  "Update to <version>" where VS Code puts Update; the page shows it beside Reinstall and a status line ("Update
  available: What's new", or the file retired) as VS Code's extension status. Update installs the new archive when
  it was downloaded, else opens its file on Nexus.
- The Changelog tab: the page's file changelogs newest first, one entry a version, as VS Code's changelog tab shows
  the CHANGELOG; with an update, "New since <installed>" (open) and "Earlier Versions" (folded), the installed one
  marked. Tested 2026-12-12 on a hidden desktop against Nexus with a test mod one version behind.
- Its rows are `ExtensionList.svelte`, the Extensions list shared with the Collections view (one implementation: rows,
  virtual scrolling, keys, skeletons); a row's look and its footer buttons come from the view. The search box and
  the message are app.css `.view-search` and `.view-message`.

## Collections view (#64)

- VS Code's Extensions view listing the Marketplace (`extensionsViewlet.ts`; Ctrl+Shift+X, its activity bar item
  the `extensions` codicon): the search box ("Search Collections", read again 300 ms after typing stops, as VS Code
  waits), then the game's Nexus Mods collections, most endorsed first, as ExtensionList rows (the tile picture, the
  name, the mod count where VS Code puts the install count, the summary, the curator and the size). Skeleton rows
  while the first page is read; the next page is read when the list's end comes into view, as the Marketplace's.
  Right-click: Open, Open on Nexus Mods, Copy Link.
- A collection opens in a tab, on a double click or Enter (#130: one click only selects, where VS Code opens a preview), as the extension
  page (the mod page's header and tabs, app.css `.mod-page`): the picture, the name, curator, endorsements,
  downloads and the revision (its page on Nexus); the summary; "N mods (n optional) · size"; then Mods (a table:
  mod, author, version, size, Optional marked) and Description (its Markdown written as BBCode, drawn by the mod
  description's renderer). The mods are a list as an extension pack's (openExtensionPack): a click or Enter opens the
  mod's page in the Secondary Side Bar, as a Nexus Mods tab's card does (on Nexus Mods while another game is open). Tested 2026-12-19 on the real setup.
- Install (the header's prominent label button, as the extension page's) asks on a card: "New Profile:
  <name>" (Recommended) or "Current Profile: <profile>". Each row's State: Installed (dimmed), or the Downloads list's
  prominent Install / Download button (its file by id among the downloads' archives and installed mods).
- After the place: each optional mod in turn, as a FOMOD installer's steps ("<collection>: Optional Mod 1 of 12":
  Install <mod> (author, size) / Skip It; Escape stops before anything changes). The revision's `collection.json`
  (signed in) gives each installer's choices (as earlier answers: the dialog only when they no longer fit) and the
  load order (`put_mods_before`).
- A revision being installed is kept in `Collections.toml` with the files still to come (`installing`). Each one that
  arrives, whichever way, is turned on and put in order, the file it replaces turned off; a link's download that a
  collection waits for installs at once. The page has Continue (prominent) and Finish Without the Rest, and "Revision N:
  12 of 100 mods in this profile"; the Installed row says "12 of 100 mods in". With the last one the revision counts as
  installed, as VS Code keeps an extension's old version until the new one is in place.
- While nothing is searched and a profile has a collection (`Collections.toml`), the view is two sections as the
  Extensions view's Installed and Popular (SideSection, the Installed count as its badge): Installed (the
  collection, "Revision N", "Profile: <name>", "Revision M is out" or "Up to date", and the Downloads list's prominent
  Update button) above "Nexus Mods". Update opens its profile and the latest revision's page, where the open profile's
  revision makes Update to Revision M the prominent button (Install beside it, secondary), the status line says
  "Revision N in this profile: a added, c changed, r removed", and the Mods rows carry New / Changed (its old version
  on hover) badges, the removed ones struck through after them (lib/collections.ts `collectionChanges`, by mod page).
- Clean Up Unused Mods is a card with ticks: it says how many mods no profile
  has on and that the ticked ones go to the Recycle Bin, and its button how many; mods a collection's update left behind come first,
  ticked, with the `history` codicon and "Outdated: <collection> revision N no longer uses it". No second
  question after it, but for unsaved files. Names in a
  question are ten, then "...70 additional mods not shown" (dialogs.ts getFileNamesMessage: `nameLines`).
- What replaces something asks only when something is there, by name (fileImportExport.ts getFileOverwriteConfirm):
  copied saves, Game Output's files moved into a mod. What was there goes to the Recycle Bin, once the new is in place
  (`files.rs` `replace_dir`, `copy_in_place_of`), and what the bin refuses is asked about as VS Code asks ("Failed to
  delete using the Recycle Bin. Do you want to permanently delete instead?", fileActions.ts), in one place, `call`
  in Workbench.svelte. That question has the checkbox VS Code's other questions have ("Do not ask me again", kept only with
  a yes: fileActions.ts `confirmDelete`); VS Code has none here. Asked for by the user on 2026-12-26, whose Recycle Bin is off: it
  came with every deletion. The setting `confirm-permanent-delete` brings it back; saves and whole games are asked about
  each time, without the box, and the first question then says that what the bin doesn't take goes for good. (VS Code renames an unpacked extension into place the same way, trying
  again while something holds it: extensionManagementService.ts).
- The row actions' 11 px prominent button is one class (`app.css .extension-action`), used by Downloads and
  Collections alike.

## Progress

- [x] Shared tokens and cards
- [x] Title bar
- [x] Menus
- [x] Activity bar
- [x] Side bar and sections
- [x] Sash
- [x] Editor tabs
- [x] Breadcrumbs
- [x] Lists
- [x] Find widget
- [x] Status bar
- [x] Notifications
- [x] Hovers
- [x] Quick input
- [x] Home (the parts it is made of)
- [x] Scrollbars
- [x] Panel and Output view
- [x] Keyboard Shortcuts
- [x] Accessibility
- [x] Context menus
- [x] Updates and first run
