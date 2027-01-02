//! What Stroma remembers of how it was left, as VS Code restores it:
//!
//! - `User\State.toml` ([`UiState`]): what happens inside the app (side bar, sections, tabs, the command palette's
//!   place, find history). It is this PC's own. The interface owns its meaning; the core keeps it.
//! - `User\Window.toml` ([`WindowState`]): the window's size, place and maximised state. They depend on this
//!   PC's screens, so they stay with the PC; [`fit_window`] checks them against the screens as VS Code does
//!   (platform/windows/electron-main/windows.ts validateWindowState).
//!
//! Both are read with [`Document::read_or_default`]: a missing or broken file means the defaults.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::files::Document;

/// How many searches the find history keeps (VS Code's `HistoryInputBox`: 100).
pub const FIND_HISTORY_LIMIT: usize = 100;

/// The farthest the window zooms in or out (VS Code's `MAX_ZOOM_LEVEL`).
const MAX_ZOOM_LEVEL: i32 = 8;

/// How many commands the palette remembers as used last (VS Code's 50).
pub const RECENT_COMMANDS_LIMIT: usize = 50;

/// How many profiles Recent remembers.
pub const RECENT_LIMIT: usize = 20;

/// `User\State.toml`. Every field has a default, so a missing key means the app's default.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct UiState {
    /// The side bar's width in pixels (VS Code's default 300).
    pub side_bar_width: u32,
    /// Whether the side bar shows.
    pub side_bar_visible: bool,
    /// Whether the side bars show on a tab without a game (Home, Release Notes).
    pub without_game: WithoutGame,
    /// Which side of the editor the side bar (and the activity bar with it) is on; the secondary side bar takes the
    /// other (VS Code's `workbench.sideBar.location`).
    pub side_bar_position: SideBarPosition,
    /// The view the side bar shows (the activity bar's open item: one of its own, or a container moved there by id).
    pub side_bar_view: String,
    /// Whether the panel (Output) shows under the editor (VS Code's starts hidden).
    pub panel_visible: bool,
    /// The panel's height in pixels (VS Code's default 300).
    pub panel_height: u32,
    /// The panel fills the editor area (Maximize Panel).
    pub panel_maximized: bool,
    /// Which columns the panel runs under (VS Code's `workbench.panel.alignment`).
    pub panel_alignment: PanelAlignment,
    /// Where the panel is (VS Code's `workbench.panel.defaultLocation`, kept as it was left).
    pub panel_position: PanelPosition,
    /// The panel's width in pixels while it is left or right of the editor (VS Code's default and minimum 300).
    pub panel_width: u32,
    /// The secondary side bar (VS Code's auxiliary bar, right of the editor).
    pub secondary_side_bar: SecondarySideBarState,
    /// Which views the panel and the secondary side bar hold, in their tabs' order (dragged there, as VS Code keeps
    /// its views' locations).
    pub views: ViewsState,
    /// What the title bar shows.
    pub title_bar: TitleBarState,
    /// The activity bar.
    pub activity_bar: ActivityBarState,
    /// The mod list's columns and folded separators.
    pub mod_list: ModListState,
    /// How two profiles are compared (#166).
    pub compare: CompareState,
    /// The Nexus Mods tab's choices (#87), by game id: what it shows, its filters and sort, the mods hidden from it.
    pub nexus_browse: BTreeMap<String, NexusBrowseState>,
    /// How many mods a page of it has, in every game's; 0: no limit.
    pub nexus_per_page: u32,
    /// The games whose mods named after their files were offered their Nexus pages' names once, by game id.
    pub page_names_offered: Vec<String>,
    /// When each game's mods were last looked up for updates by themselves, and what was told, by game id.
    pub mod_updates: BTreeMap<String, ModUpdatesState>,
    /// Side bar sections by title: open (true) or folded (false). A section not listed has its own default.
    pub sections: BTreeMap<String, bool>,
    /// Side bar sections hidden by title (their context menu's Hide), as VS Code keeps hidden views.
    pub hidden_sections: Vec<String>,
    /// What the Downloads view is sorted by (the interface owns the names).
    pub downloads_sort: String,
    /// What was explained once, by name (`nexus-page`: how a free account's download comes back to Stroma;
    /// `launch`: a game ran with its mods, Get Started's last step; the others are the interface's).
    pub explained: Vec<String>,
    /// The status bar: shown, and its items hidden.
    pub status_bar: StatusBarState,
    /// The open editor tabs, by id, and the active one. None: the app's default tabs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tabs: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_tab: Option<String>,
    /// The groups they are in (#165), while there are several or the one is locked. None: one group with all `tabs`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tab_groups: Option<TabGroupsState>,
    /// The names of the open tabs whose id doesn't say it (a collection's), by tab id: shown until they are read again.
    pub tab_names: BTreeMap<String, String>,
    /// Where the command palette was dragged; None when it is in its default (docked) place.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub palette: Option<PalettePlace>,
    /// Where the modal (Settings) was dragged and the size it was given; None when centred at the default size.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub modal: Option<ModalPlace>,
    /// What was searched in the find box, oldest first.
    pub find_history: Vec<String>,
    /// How far the window is zoomed (VS Code's `window.zoomLevel`): each level a fifth larger, 0 as it is.
    pub zoom_level: i32,
    /// The commands run from the palette, by id, most recent first.
    pub recent_commands: Vec<String>,
    /// The profiles opened, by tab id, most recent first: a game opened from Home opens the one shown last.
    pub recent: Vec<String>,
    /// The Home page's games in the order they were dragged into, by id (Settings.toml `home-order` = custom).
    pub home_order: Vec<String>,
    /// The version that ran last: a major or minor change opens its release notes (VS Code's lastKnownVersion).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_version: Option<String>,
    /// The `ReShade` version the user was told of last (#80).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reshade_told: Option<String>,
    /// When the reminder to update an outdated version last showed, in milliseconds since 1970 (VS Code's
    /// `update/outdatedBuildReminderLastShown`): it shows at most once in 30 days.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outdated_build_reminder_shown: Option<i64>,
    /// The colours the user's own theme gives the notice beside a game (`notice.rs`), by their names there: `#rrggbb`.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub notice_colors: BTreeMap<String, String>,
    /// The notifications: Do Not Disturb.
    pub notifications: NotificationsState,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            side_bar_width: 300,
            side_bar_visible: true,
            without_game: WithoutGame::default(),
            side_bar_position: SideBarPosition::Left,
            side_bar_view: "mods".into(),
            panel_visible: false,
            panel_height: 300,
            panel_maximized: false,
            panel_alignment: PanelAlignment::Center,
            panel_position: PanelPosition::Bottom,
            panel_width: 300,
            secondary_side_bar: SecondarySideBarState::default(),
            views: ViewsState::default(),
            title_bar: TitleBarState::default(),
            activity_bar: ActivityBarState::default(),
            mod_list: ModListState::default(),
            compare: CompareState::default(),
            nexus_browse: BTreeMap::new(),
            nexus_per_page: 80,
            page_names_offered: Vec::new(),
            mod_updates: BTreeMap::new(),
            sections: BTreeMap::new(),
            hidden_sections: Vec::new(),
            downloads_sort: String::new(),
            explained: Vec::new(),
            status_bar: StatusBarState::default(),
            tabs: None,
            active_tab: None,
            tab_groups: None,
            tab_names: BTreeMap::new(),
            palette: None,
            modal: None,
            find_history: Vec::new(),
            zoom_level: 0,
            recent_commands: Vec::new(),
            recent: Vec::new(),
            home_order: Vec::new(),
            last_version: None,
            reshade_told: None,
            outdated_build_reminder_shown: None,
            notice_colors: BTreeMap::new(),
            notifications: NotificationsState::default(),
        }
    }
}

/// A game's Nexus Mods tab as the user left it (#87). The interface owns the names: a name it doesn't know is its
/// default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct NexusBrowseState {
    /// The source shown (All Mods, Updates, Tracked, Endorsed, Download History).
    pub show: String,
    /// The filters on it.
    pub only: Vec<String>,
    /// The order.
    pub sort: String,
    /// The mods hidden from the tab (page ids).
    pub hidden: Vec<u64>,
    /// The place each source was left at: its page's first mod, counted from 0; missing: the start.
    pub places: BTreeMap<String, u32>,
}

/// The mod list as the user set it up: its columns once for every game, its folded separators per profile.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct ModListState {
    /// The columns after On and Name, in order.
    pub columns: Vec<String>,
    /// The widths the user gave columns, as shares of the list's.
    pub widths: BTreeMap<String, f64>,
    /// The folded separators, by the profile's tab id.
    pub folded: BTreeMap<String, Vec<String>>,
    /// Whether ignored conflicts show too, in the Conflicts view and the flags (#84).
    pub show_ignored_conflicts: bool,
    /// How its mods show (#157): `list`, `icons`, with their pictures, or `grid`. Anything else is taken as `list`.
    pub view: String,
    /// Each separator with its mods on a card.
    pub groups_on_cards: bool,
    /// The titles over the columns.
    pub column_headers: bool,
    /// The profiles that hide the mods that are off (#167), by tab id.
    pub hide_off: Vec<String>,
}

/// How the groups of tabs lie, and what is in each.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct TabGroupsState {
    /// The groups' ids beside and below each other, with their shares of the room, as JSON (src/lib/grouplayout.ts).
    pub layout: String,
    /// One fills the whole room.
    pub maximized: bool,
    /// The groups, the one active last first.
    pub open: Vec<TabGroupState>,
}

/// One group of tabs.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct TabGroupState {
    pub id: u32,
    pub tabs: Vec<String>,
    /// The tab it shows; empty: none.
    pub shown: String,
    /// What is opened goes to another group.
    pub locked: bool,
}

/// The tab that compares two profiles, every one of them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct CompareState {
    /// Both in one list, not side by side.
    pub one_list: bool,
    /// The mods that are the same show too.
    pub unchanged: bool,
}

impl Default for ModListState {
    fn default() -> Self {
        Self {
            columns: ["flags", "notes", "version", "priority"].map(String::from).to_vec(),
            widths: BTreeMap::new(),
            folded: BTreeMap::new(),
            show_ignored_conflicts: false,
            view: "list".into(),
            groups_on_cards: true,
            column_headers: true,
            hide_off: Vec::new(),
        }
    }
}

/// A game's last look for its mods' updates.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct ModUpdatesState {
    /// When, in milliseconds since 1970.
    pub checked: i64,
    /// The update files the user knows of.
    pub told: Vec<u64>,
}

/// The side bar's side of the editor.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SideBarPosition {
    /// Left of the editor (the activity bar at the window's left edge).
    #[default]
    Left,
    /// Right of the editor (the activity bar at the window's right edge).
    Right,
}

/// Where the panel is: under or above the editor, or a column beside it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PanelPosition {
    /// Under the editor.
    #[default]
    Bottom,
    /// Above the editor.
    Top,
    /// Left of the editor.
    Left,
    /// Right of the editor.
    Right,
}

/// The columns the panel runs under; the parts it doesn't run under go down past it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PanelAlignment {
    /// The editor's and everything left of it (the activity bar aside).
    Left,
    /// The editor's only.
    #[default]
    Center,
    /// The editor's and everything right of it (the activity bar aside).
    Right,
    /// All of them (the activity bar aside).
    Justify,
}

/// The side bars on a tab without a game: hidden until the user opens them there.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct WithoutGame {
    pub side_bar_open: bool,
    pub secondary_side_bar_open: bool,
}

/// The secondary side bar as it was left: VS Code's starts hidden; 300 px wide by default, as the side bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct SecondarySideBarState {
    /// Whether it shows.
    pub visible: bool,
    /// Its width in pixels.
    pub width: u32,
    /// While it fills the editor's place (VS Code's `auxiliaryBar.wasLastMaximized`): what showed before, given back
    /// on Restore (`auxiliaryBar.lastNonMaximizedVisibility`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maximized: Option<BeforeMaximized>,
}

impl Default for SecondarySideBarState {
    fn default() -> Self {
        Self { visible: false, width: 300, maximized: None }
    }
}

/// What showed before the secondary side bar was maximized.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct BeforeMaximized {
    /// Whether the side bar showed.
    pub side_bar: bool,
    /// Whether the panel showed.
    pub panel: bool,
}

/// Where the views are (VS Code's `views.customizations`, src/lib/views.ts): the containers each part holds by id, in
/// order (the activity bar's items, the panel's and the secondary side bar's tabs), and the panes of each container
/// that holds something other than where it started. Output starts in the panel, a download's page in the secondary
/// side bar, each in a container of its own name; dragging moves them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct ViewsState {
    pub side_bar: Vec<String>,
    pub panel: Vec<String>,
    pub secondary_side_bar: Vec<String>,
    pub containers: BTreeMap<String, Vec<String>>,
}

impl Default for ViewsState {
    fn default() -> Self {
        Self {
            side_bar: ["mods", "downloads", "conflicts", "saves"].map(String::from).to_vec(),
            panel: vec!["output".into()],
            secondary_side_bar: vec!["download".into()],
            containers: BTreeMap::new(),
        }
    }
}

/// What the title bar shows (its right-click menu; Customize Layout's Menu Bar), as VS Code keeps it in its settings
/// (`window.menuBarVisibility`, `window.commandCenter`, `workbench.navigationControl.enabled`,
/// `workbench.layoutControl.enabled`) and its hidden title bar actions in its storage.
#[allow(clippy::struct_excessive_bools)] // (four separate switches, as VS Code's four settings)
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct TitleBarState {
    /// The menu bar (hidden: Alt shows it).
    pub menu_bar: bool,
    /// The command center (the search box with the game's name).
    pub command_center: bool,
    /// The back and forward arrows.
    pub navigation: bool,
    /// The layout controls (Customize Layout and the toggles).
    pub layout_controls: bool,
    /// Layout controls hidden one by one (their own menu's Hide), by label.
    pub hidden_layout_controls: Vec<String>,
}

impl Default for TitleBarState {
    fn default() -> Self {
        Self {
            menu_bar: true,
            command_center: true,
            navigation: true,
            layout_controls: true,
            hidden_layout_controls: Vec::new(),
        }
    }
}

/// The activity bar as it was left (VS Code's `workbench.activityBar.location`: shown or hidden).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct ActivityBarState {
    /// Whether it shows.
    pub visible: bool,
}

impl Default for ActivityBarState {
    fn default() -> Self {
        Self { visible: true }
    }
}

/// The status bar as it was left (View > Status Bar, its context menu), as VS Code keeps it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct StatusBarState {
    /// Whether it shows.
    pub visible: bool,
    /// Its items hidden, by id.
    pub hidden_items: Vec<String>,
}

impl Default for StatusBarState {
    fn default() -> Self {
        Self { visible: true, hidden_items: Vec::new() }
    }
}

/// The notifications as they were left. VS Code keeps Do Not Disturb in its storage, not its settings
/// (notificationService.ts).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct NotificationsState {
    /// Do Not Disturb: only errors show as toasts, everything still goes to the notification centre.
    pub do_not_disturb: bool,
}

/// The command palette's place as fractions of the window (so it means the same in a resized window), as VS Code
/// keeps it (quickInputController.ts viewState).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PalettePlace {
    /// Its top edge, from the window's top (0 to 1).
    pub top: f64,
    /// Its centre, from the window's left edge (0 to 1).
    pub centre: f64,
}

/// The modal's place and size in pixels, as VS Code keeps its modal editor's (editorParts.ts modalEditorState): each
/// pair is missing while it is at its default (centred; 80% of the window). The interface keeps it inside the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ModalPlace {
    /// Its left and top edges in the window.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top: Option<u32>,
    /// Its size (VS Code's smallest: 400 x 300).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    /// Maximised (the place and size above are what it goes back to).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub maximized: bool,
}

impl UiState {
    /// Keeps what the interface sent within sensible bounds (a hand edit or a bug can't make the app unusable).
    #[must_use]
    pub fn tidied(mut self) -> Self {
        self.side_bar_width = self.side_bar_width.clamp(170, 2000);
        self.panel_height = self.panel_height.clamp(77, 2000);
        self.panel_width = self.panel_width.clamp(300, 2000);
        self.secondary_side_bar.width = self.secondary_side_bar.width.clamp(170, 2000);
        let excess = self.find_history.len().saturating_sub(FIND_HISTORY_LIMIT);
        self.find_history.drain(..excess);
        self.recent.truncate(RECENT_LIMIT);
        self.zoom_level = self.zoom_level.clamp(-MAX_ZOOM_LEVEL, MAX_ZOOM_LEVEL);
        self.recent_commands.truncate(RECENT_COMMANDS_LIMIT);
        // (4 decimals: under a tenth of a pixel on any screen, and readable in the file)
        let fraction = |v: f64| (v.clamp(0.0, 1.0) * 10_000.0).round() / 10_000.0;
        if let Some(p) = &mut self.palette {
            p.top = fraction(p.top);
            p.centre = fraction(p.centre);
        }
        if let Some(m) = &mut self.modal {
            // (a place needs both edges and a size both sides; the smallest size is VS Code's)
            if m.left.is_none() || m.top.is_none() {
                (m.left, m.top) = (None, None);
            }
            if m.width.is_none() || m.height.is_none() {
                (m.width, m.height) = (None, None);
            }
            m.width = m.width.map(|w| w.max(400));
            m.height = m.height.map(|h| h.max(300));
        }
        if self.modal == Some(ModalPlace::default()) {
            self.modal = None;
        }
        self
    }
}

impl Document for UiState {
    const HEADER: &'static str =
        "How Stroma was left, so it opens the same way: written by Stroma whenever it changes. You can
edit it while Stroma is closed, or delete it to start from the defaults. The window's size and
place are in Window.toml beside it.";
    const NOTES: &'static [(&'static str, &'static str)] = &[
        ("side-bar-width", "The side bar's width in pixels (170 or more; 300 is the default)."),
        ("side-bar-visible", "Whether the side bar shows (Ctrl+B toggles it)."),
        (
            "without-game",
            "Whether the side bar and the secondary side bar show on a tab that is of no game (Home, Release
Notes). Both start hidden there: they have nothing to show until a game is open.",
        ),
        (
            "side-bar-position",
            "Which side of the editor the side bar and the activity bar are on: left (the default) or
right; the secondary side bar takes the other side.",
        ),
        (
            "side-bar-view",
            "The view the side bar shows: mods (the default), explorer, downloads, conflicts, saves, tools,
collections, or a view moved to the activity bar (by its id: output, download).",
        ),
        ("panel-visible", "Whether the panel (Output) shows under the editor (Ctrl+J toggles it)."),
        ("panel-height", "The panel's height in pixels (77 or more; 300 is the default)."),
        ("panel-maximized", "Whether the panel fills the editor area (Maximize Panel)."),
        (
            "panel-alignment",
            "Which columns the panel runs under: center (the editor's, the default), left or right (out to
that side), justify (all); the activity bar always goes down past it.",
        ),
        ("panel-position", "Where the panel is: bottom (the default), top, left or right of the editor."),
        ("panel-width", "The panel's width in pixels while it is left or right (300 or more; 300 is the default)."),
        (
            "secondary-side-bar",
            "The secondary side bar, right of the editor: whether it shows (visible; Ctrl+Alt+B toggles it)
and its width in pixels (width: 170 or more; 300 is the default). While it is maximized
(Maximize Secondary Side Bar), [secondary-side-bar.maximized] says whether the side bar and the
panel showed before, to show them again on Restore.",
        ),
        (
            "views",
            "Where the views are (drag a view's tab, activity bar item or section header to move it; View:
Reset View Locations puts them all back). side-bar, panel and secondary-side-bar list the
containers each holds, in order (the activity bar's items, the tabs): explorer, mods, downloads,
conflicts, saves, tools and collections are the side bar's own; output and download (a download's page) start in
the panel and the secondary side bar. [views.containers] lists the sections of a container
that holds more than its own view (views dropped onto it), or a side bar view's sections in
another order.",
        ),
        (
            "title-bar",
            "What the title bar shows (its right-click menu): the menu bar (hidden, Alt shows it), the
command center, the back / forward arrows and the layout controls; and the layout controls
hidden one by one (hidden-layout-controls), by label.",
        ),
        ("activity-bar", "Whether the activity bar shows (Customize Layout, View > Appearance)."),
        ("find-history", "What was searched in the find box (Up / Down walk it there), oldest first."),
        ("tabs", "The open editor tabs (profile:<game>|<profile>, home) and the active one."),
        (
            "tab-groups",
            "The groups the tabs are in, when there are several: how they lie (layout: their ids, side by side or
below each other, with their shares of the room), each one's tabs, the one it shows (shown) and whether
it is locked; the one used last comes first, and fills the whole room when maximized.",
        ),
        ("tab-names", "The names of the open tabs whose id doesn't say it (collections), by tab id."),
        (
            "recent",
            "The profiles opened, most recent first, as tab ids: a game opened from Home shows the one opened last.",
        ),
        ("home-order", "The games of the Home page in the order they were dragged into (home-order = custom)."),
        (
            "mod-list",
            "The mod list: the columns after On and Name, in order (flags, notes, version, priority, nexus-id,
author, installed, size); the widths they were given, as shares of the list's; each profile's
folded separators; whether conflicts the user ignores show too (show-ignored-conflicts); and how it
looks: rows, rows with the mods' pictures or tiles (view: list, icons, grid), each separator with its
mods on a card (groups-on-cards), titles over the columns (column-headers).",
        ),
        (
            "compare",
            "The tab that compares two profiles: both in one list instead of side by side (one-list), and whether
the mods that are the same show too (unchanged).",
        ),
        (
            "nexus-browse",
            "Each game's Nexus Mods tab, by game: the source it shows (show: all, updates, tracked, endorsed,
history), its filters (only: notInstalled, installed, hasUpdate, required), its order (sort:
endorsements, downloads, updated, created, downloaded, name), the mods hidden from it (hidden:
their Nexus Mods page ids) and the place each source was left at (places: its page's first mod,
counted from 0).",
        ),
        (
            "nexus-per-page",
            "How many mods a page of the Nexus Mods tab has: 20, 40, 80 (the default), 160, or 0 for no limit.",
        ),
        (
            "page-names-offered",
            "The games whose mods, named after their files, were offered their Nexus Mods pages' names
(Mods > Rename Mods to Their Nexus Pages offers them again).",
        ),
        (
            "mod-updates",
            "By game: when its mods were last looked up for updates by themselves (checked: milliseconds since
1970; once a day), and the Nexus Mods file ids of the updates you were told of (told).",
        ),
        ("sections", "Side bar sections by title: true when open, false when folded."),
        ("hidden-sections", "Side bar sections hidden from their right-click menu, by title."),
        (
            "status-bar",
            "Whether the status bar shows (View > Status Bar), and the items hidden from its right-click
menu (game, outside, profile, updates, enabled, version, nexus-api, notifications).",
        ),
        (
            "notifications",
            "Do Not Disturb (do-not-disturb): only errors show as toasts; every notification still goes
to the notification centre (the bell).",
        ),
        ("last-version", "The Stroma version that ran last (a newer one opens its release notes once)."),
        ("reshade-told", "The newest ReShade version you were told of: each is told once."),
        (
            "outdated-build-reminder-shown",
            "When the reminder to update an outdated Stroma last showed (milliseconds since 1970): once a month at most.",
        ),
        (
            "notice-colors",
            "The colors your own theme gives the notice that shows beside a game (Stroma works them out of the theme).",
        ),
        ("zoom-level", "How far the window is zoomed: each level a fifth larger, 0 as it is (-8 to 8)."),
        ("recent-commands", "The commands run from the command palette, the last one first: they show on top there."),
        ("palette", "Where the command palette was dragged, as fractions of the window (top, centre)."),
        (
            "modal",
            "Where Settings was dragged (left, top) and the size it was given (width, height), in pixels,
and whether it is maximised (then those are what it goes back to); missing: centred, at 80%
of the window.",
        ),
    ];
}

/// `User\Window.toml`: the window as it was left, in physical pixels (this PC's screens).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub struct WindowState {
    /// The window's left and top edges, and its size, when it isn't maximised (a maximised window keeps the size it
    /// goes back to).
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    /// Whether it was maximised.
    pub maximized: bool,
}

impl Document for WindowState {
    const HEADER: &'static str =
        "The window's size and place on this PC's screens, written by Stroma when the window loses
focus or closes. Delete it to open at the default size; a place that no screen shows any
more is ignored.";
    const NOTES: &'static [(&'static str, &'static str)] = &[
        ("x", "Left and top edges, width and height, in physical pixels (not maximised)."),
        ("maximized", "Whether the window was maximised (it keeps the size above to go back to)."),
    ];
}

/// A screen's work area (without the taskbar), in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkArea {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

/// How much of a window stays on a single screen when its saved place would push it off (windows.ts: 128 px).
const KEEP_VISIBLE: i64 = 128;

/// The saved window checked against the screens, as VS Code's validateWindowState: on one screen it is pulled into the
/// work area (shrunk to fit, at least 128 px left on it); with several, it must overlap the work area of the screen it
/// is on, or it is dropped (None: open at the default size and place).
#[must_use]
pub fn fit_window(saved: WindowState, screens: &[WorkArea]) -> Option<WindowState> {
    if saved.width == 0 || saved.height == 0 || screens.is_empty() {
        return None;
    }
    let (x, y, w, h) = (i64::from(saved.x), i64::from(saved.y), i64::from(saved.width), i64::from(saved.height));
    if let [area] = screens {
        let (ax, ay, aw, ah) = (i64::from(area.x), i64::from(area.y), i64::from(area.width), i64::from(area.height));
        let w = w.min(aw);
        let h = h.min(ah);
        let mut x = x.max(ax);
        let mut y = y.max(ay);
        if x > ax + aw - KEEP_VISIBLE {
            x = ax + aw - w;
        }
        if y > ay + ah - KEEP_VISIBLE {
            y = ay + ah - h;
        }
        let x = x.max(ax);
        let y = y.max(ay);
        return Some(WindowState {
            x: i32::try_from(x).ok()?,
            y: i32::try_from(y).ok()?,
            width: u32::try_from(w).ok()?,
            height: u32::try_from(h).ok()?,
            maximized: saved.maximized,
        });
    }
    let overlaps = |a: &WorkArea| {
        let (ax, ay, aw, ah) = (i64::from(a.x), i64::from(a.y), i64::from(a.width), i64::from(a.height));
        x + w > ax && y + h > ay && x < ax + aw && y < ay + ah
    };
    screens.iter().any(overlaps).then_some(saved)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: WorkArea = WorkArea { x: 0, y: 0, width: 2560, height: 1392 };
    const RIGHT: WorkArea = WorkArea { x: 2560, y: 0, width: 1920, height: 1040 };
    const fn window(x: i32, y: i32, width: u32, height: u32) -> WindowState {
        WindowState { x, y, width, height, maximized: false }
    }

    #[test]
    fn one_screen_keeps_a_window_that_fits() {
        assert_eq!(fit_window(window(100, 80, 1440, 900), &[SCREEN]), Some(window(100, 80, 1440, 900)));
    }

    #[test]
    fn one_screen_pulls_a_window_back() {
        // off the left and top: to the edges
        assert_eq!(fit_window(window(-300, -50, 1440, 900), &[SCREEN]), Some(window(0, 0, 1440, 900)));
        // too big: shrunk to the work area
        assert_eq!(fit_window(window(0, 0, 4000, 3000), &[SCREEN]), Some(window(0, 0, 2560, 1392)));
        // less than 128 px left on the screen: moved so its far edge meets the screen's
        assert_eq!(fit_window(window(2500, 1300, 1440, 900), &[SCREEN]), Some(window(1120, 492, 1440, 900)));
    }

    #[test]
    fn several_screens_keep_a_window_on_one_and_drop_one_on_none() {
        assert_eq!(fit_window(window(2700, 100, 1200, 800), &[SCREEN, RIGHT]), Some(window(2700, 100, 1200, 800)));
        assert_eq!(fit_window(window(5000, 100, 1200, 800), &[SCREEN, RIGHT]), None);
    }

    #[test]
    fn nonsense_is_dropped() {
        assert_eq!(fit_window(window(0, 0, 0, 900), &[SCREEN]), None);
        assert_eq!(fit_window(window(0, 0, 1440, 900), &[]), None);
    }

    #[test]
    fn state_files_round_trip_with_their_comments() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("State.toml");
        assert_eq!(UiState::read_or_default(&path), UiState::default());
        let state = UiState {
            side_bar_width: 380,
            side_bar_visible: false,
            without_game: WithoutGame { side_bar_open: true, secondary_side_bar_open: false },
            side_bar_position: SideBarPosition::Right,
            side_bar_view: "downloads".into(),
            panel_visible: true,
            panel_height: 240,
            panel_maximized: true,
            panel_alignment: PanelAlignment::Justify,
            panel_position: PanelPosition::Left,
            panel_width: 420,
            secondary_side_bar: SecondarySideBarState {
                visible: true,
                width: 420,
                maximized: Some(BeforeMaximized { side_bar: true, panel: false }),
            },
            views: ViewsState {
                side_bar: vec!["downloads".into(), "output".into(), "mods".into()],
                panel: vec![],
                secondary_side_bar: vec!["download".into()],
                containers: BTreeMap::from([("mods".to_owned(), vec!["Profiles".to_owned(), "download".to_owned()])]),
            },
            title_bar: TitleBarState {
                menu_bar: false,
                hidden_layout_controls: vec!["Toggle Panel".into()],
                ..TitleBarState::default()
            },
            activity_bar: ActivityBarState { visible: false },
            mod_list: ModListState {
                columns: vec!["size".into(), "flags".into()],
                widths: BTreeMap::from([("name".to_owned(), 410.5)]),
                folded: BTreeMap::from([("profile:dev/Game|Default".to_owned(), vec!["Armor".to_owned()])]),
                show_ignored_conflicts: true,
                view: "icons".into(),
                groups_on_cards: false,
                column_headers: false,
                hide_off: vec!["profile:a".into()],
            },
            compare: CompareState { one_list: true, unchanged: true },
            nexus_browse: BTreeMap::from([(
                "dev/Game".to_owned(),
                NexusBrowseState {
                    show: "history".into(),
                    only: vec!["notInstalled".into()],
                    sort: "name".into(),
                    hidden: vec![42],
                    places: BTreeMap::from([("history".to_owned(), 240)]),
                },
            )]),
            nexus_per_page: 0,
            page_names_offered: vec!["dev/Game".into()],
            mod_updates: [("dev/Game".into(), ModUpdatesState { checked: 1_765_000_000_000, told: vec![7, 9] })].into(),
            sections: BTreeMap::from([("Output".to_owned(), true)]),
            hidden_sections: vec!["Saves".into()],
            downloads_sort: "newest".into(),
            explained: vec!["nexus-page".into()],
            status_bar: StatusBarState { visible: false, hidden_items: vec!["updates".into()] },
            tabs: Some(vec!["modlist".into()]),
            active_tab: Some("modlist".into()),
            tab_groups: Some(TabGroupsState {
                layout: r#"{"across":true,"parts":[1,2],"shares":[0.4,0.6]}"#.into(),
                maximized: true,
                open: vec![
                    TabGroupState { id: 2, tabs: vec!["modlist".into()], shown: "modlist".into(), locked: true },
                    TabGroupState { id: 1, ..TabGroupState::default() },
                ],
            }),
            tab_names: BTreeMap::from([("collection:dev/Game|abc".to_owned(), "A Collection".to_owned())]),
            palette: Some(PalettePlace { top: 0.3, centre: 0.25 }),
            modal: Some(ModalPlace {
                left: Some(40),
                top: Some(60),
                width: Some(900),
                height: Some(600),
                maximized: true,
            }),
            find_history: vec!["walk".into()],
            zoom_level: -1,
            recent_commands: vec!["refresh".into()],
            recent: vec!["profile:dev/Game|Default".into()],
            home_order: vec!["dev/Game".into()],
            last_version: Some("0.1.0".into()),
            reshade_told: Some("6.9.1".into()),
            outdated_build_reminder_shown: Some(1_765_000_000_000),
            notice_colors: BTreeMap::from([("text".to_owned(), "#ffffff".to_owned())]),
            notifications: NotificationsState { do_not_disturb: true },
        };
        state.write(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("# How Stroma was left"));
        assert!(text.contains("# The side bar's width"));
        assert_eq!(UiState::read_or_default(&path), state);

        let path = dir.path().join("Window.toml");
        let saved = WindowState { x: 10, y: 20, width: 1440, height: 900, maximized: true };
        saved.write(&path).unwrap();
        assert_eq!(WindowState::read(&path).unwrap(), Some(saved));
    }

    #[test]
    fn tidied_keeps_values_usable() {
        let state = UiState {
            side_bar_width: 5,
            find_history: (0..150).map(|i| i.to_string()).collect(),
            recent: (0..30).map(|i| i.to_string()).collect(),
            palette: Some(PalettePlace { top: 3.0, centre: -1.0 }),
            ..UiState::default()
        }
        .tidied();
        let rounded =
            UiState { palette: Some(PalettePlace { top: 0.305_555_555, centre: 0.1 }), ..UiState::default() }.tidied();
        assert_eq!(rounded.palette, Some(PalettePlace { top: 0.3056, centre: 0.1 }));
        assert_eq!(state.side_bar_width, 170);
        assert_eq!(state.find_history.len(), FIND_HISTORY_LIMIT);
        assert_eq!(state.find_history[0], "50");
        assert_eq!(state.recent.len(), RECENT_LIMIT);
        assert_eq!(state.recent[0], "0");
        assert_eq!(state.palette, Some(PalettePlace { top: 1.0, centre: 0.0 }));
        // a modal place needs both halves of each pair, and VS Code's smallest size
        let modal = |m: ModalPlace| UiState { modal: Some(m), ..UiState::default() }.tidied().modal;
        assert_eq!(modal(ModalPlace { left: Some(5), ..ModalPlace::default() }), None);
        assert_eq!(
            modal(ModalPlace { left: Some(5), top: Some(40), width: Some(100), height: Some(1000), maximized: false }),
            Some(ModalPlace { left: Some(5), top: Some(40), width: Some(400), height: Some(1000), maximized: false })
        );
    }
}
