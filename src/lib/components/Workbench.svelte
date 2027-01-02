<script lang="ts">
  /*
   * The workbench: puts the window's parts together and holds the app's state. The game's data comes from the core (commands/);
   * every change goes to the core, which saves it and answers with the new view, so what shows is what is saved.
   * Every action is a command (lib/commands.ts), defined once below: the menus, the command palette and the keyboard
   * all take it from there.
   */
  import { adultPictures } from '#lib/adult.ts';
  import type { ModPictureOf } from '#lib/modpictures.ts';
  import { crashText } from '#lib/crash.ts';
  import { invoke } from '@tauri-apps/api/core';
  import { getVersion } from '@tauri-apps/api/app';
  import { listen } from '@tauri-apps/api/event';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import { flushSync, onMount, tick, untrack } from 'svelte';
  import { viewDrag, type PanePart, type ViewDragged, type ViewDrop } from '#lib/viewdrag.svelte.ts';
  import {
    containerOf,
    defaultLayout,
    isBuiltIn,
    isMovable,
    locationOf,
    moveContainer,
    movableViews,
    moveViews,
    newContainer,
    restoreLayout,
    savedLayout,
    type Layout,
    type Location,
  } from '#lib/views.ts';
  import Guard, { giveOutputOpener } from '#lib/components/Guard.svelte';
  import ViewPanes from '#lib/components/ViewPanes.svelte';
  import ActivityBar from '#lib/components/ActivityBar.svelte';
  import { menuButton } from '#lib/menubutton.ts';
  import Breadcrumbs from '#lib/components/Breadcrumbs.svelte';
  import DragLabel from './DragLabel.svelte';
  import ComparePage from '#lib/components/ComparePage.svelte';
  import EditorTabs from '#lib/components/EditorTabs.svelte';
  import KeyboardShortcutsEditor from '#lib/components/KeyboardShortcutsEditor.svelte';
  import Modal from '#lib/components/Modal.svelte';
  import StorageEditor from '#lib/components/StorageEditor.svelte';
  import { oneButton } from '#lib/doubleclick.ts';
  import { copyText, selectAllHere } from '#lib/dom.ts';
  import InstallDialog from '#lib/components/InstallDialog.svelte';
  import FomodDialog from '#lib/components/FomodDialog.svelte';
  import { aboutMod, rivalsOf, ruleInWords, rulePicks, ruleWhere } from '#lib/rules.ts';
  import ReadyToPlay from './ReadyToPlay.svelte';
  import ScriptsTogether from './ScriptsTogether.svelte';
  import SignInFirst from './SignInFirst.svelte';
  import RuleDialog from '#lib/components/RuleDialog.svelte';
  import SortFiles from '#lib/components/SortFiles.svelte';
  import ModList from '#lib/components/ModList.svelte';
  import ConflictsPage from '#lib/components/ConflictsPage.svelte';
  import ConflictsTree from '#lib/components/ConflictsTree.svelte';
  import ToolStart from '#lib/components/ToolStart.svelte';
  import PluginsView from '#lib/components/PluginsView.svelte';
  import ToolsView from '#lib/components/ToolsView.svelte';
  import CollectionsView from '#lib/components/CollectionsView.svelte';
  import CollectionPage from '#lib/components/CollectionPage.svelte';
  import LocationTree from '#lib/components/LocationTree.svelte';
  import {
    baseName,
    byOrder,
    entryRef,
    folderOf,
    IN_GAME,
    pathIn,
    shownPath,
    losesByOrder,
    OUTPUT,
    type ConflictRow,
    type FileRow,
  } from '#lib/tree.ts';
  import Notifications from '#lib/components/Notifications.svelte';
  import { NotificationsModel } from '#lib/notifications.svelte.ts';
  import { drag, takesDrops, type DropPlace } from '#lib/drag.svelte.ts';
  import { isArchive, plural } from '#lib/format.ts';
  import { collectionChanges, newerRevision } from '#lib/collections.ts';
  import { Plugins } from '#lib/workbench/plugins.svelte.ts';
  import { Tools } from '#lib/workbench/tools.svelte.ts';
  import { FileClip, movesOf } from '#lib/workbench/modwindow.svelte.ts';
  import { Downloads } from '#lib/workbench/downloads.svelte.ts';
  import { isPossible, isWaiting, newVersion, POSSIBLE, updateLabel } from '#lib/updates.ts';
  import PossibleUpdate from '#lib/components/PossibleUpdate.svelte';
  import { ModUpdateCheck } from '#lib/workbench/modupdates.svelte.ts';
  import { ReShade } from '#lib/workbench/reshade.svelte.ts';
  import { Collections, tabId as collectionTabId } from '#lib/workbench/collections.svelte.ts';
  import { bestFirst } from '#lib/filters.ts';
  import { findInGuide, GUIDE_HOME, GUIDE_ROW, guidePage, placeParts } from '#lib/guide.ts';
  import { isTextFile } from '#lib/textfiles.ts';
  import { choosePage, type NexusPageHost } from '#lib/workbench/nexuspage.ts';
  import {
    CompareTabs,
    pairOf,
    renamed as comparedAs,
    tabId as compareTabId,
    type ComparedPair,
  } from '#lib/workbench/comparetabs.svelte.ts';
  import { differences, type Line } from '#lib/comparelines.ts';
  import { needsMod, takeOver, takingSays } from '#lib/takeover.ts';
  import { EditorGroups, type EditorGroup } from '#lib/workbench/editorgroups.svelte.ts';
  import { groupCommands, groupMenu, LAYOUT_MENU, splitEntries, type GroupHost } from '#lib/workbench/groupcommands.ts';
  import { draggedTo, laidOut, resized, type GroupLine, type Rect } from '#lib/grouplayout.ts';
  import GroupActions from './GroupActions.svelte';
  import GroupDrop from './GroupDrop.svelte';
  import {
    NOT_FOUND_YET,
    ShownList,
    type FoundConflicts,
    type ShownListHost,
  } from '#lib/workbench/shownlist.svelte.ts';
  import { ConflictTabs, tabId as conflictTabId } from '#lib/workbench/conflicttabs.svelte.ts';
  import {
    againstInWords,
    lostInWords,
    ruleKey,
    rulesAgainst,
    rulesLost,
    ruleStates,
    type ConflictPageRow,
    type ConflictShow,
    type RuleState,
    matchNow,
    matchOf,
    pairsOf,
    type Match,
    type Pair,
  } from '#lib/conflicttab.ts';
  import { say } from '#lib/aria.ts';
  import { NexusBrowse, tabId as browseTabId, type BrowseCard } from '#lib/workbench/browse.svelte.ts';
  import { findHere, findNextHere } from '#lib/finds.ts';
  import { focusPart } from '#lib/parts.ts';
  import { versionTold } from '#lib/pagefiles.ts';
  import { targetOf, type Target } from '#lib/workbench/context.ts';
  import { Installing } from '#lib/workbench/installing.svelte.ts';
  import { ListLock } from '#lib/workbench/listlock.ts';
  import { FaultSearch } from '#lib/workbench/faultsearch.svelte.ts';
  import { isPutRight, putMisfitRight, type MisfitsHost } from '#lib/workbench/misfits.ts';
  import { makerOf, outdatedText } from '#lib/workbench/outdated.ts';
  import { NeededMods } from '#lib/workbench/needed.ts';
  import { ACCOUNT_PAGE, API_ACCESS_PAGE, NexusAccount } from '#lib/workbench/nexusaccount.svelte.ts';
  import { inGroup, renamePlaces } from '#lib/place.ts';
  import { ModListActions } from '#lib/workbench/modlist.svelte.ts';
  import { Links } from '#lib/workbench/links.svelte.ts';
  import { AppUpdate } from '#lib/workbench/appupdate.svelte.ts';
  import { NexusTabArea } from '#lib/workbench/nexustab.svelte.ts';
  import { contradicted, scriptsOnce, togetherActions, togetherInWords } from '#lib/workbench/scriptstogether.ts';
  import { Storage } from '#lib/workbench/storage.svelte.ts';
  import { profilesOf, type Imported, type ReportLink } from '#lib/importreport.ts';
  import { LootMessages as LootArea, tabId as lootTabId } from '#lib/workbench/lootmessages.svelte.ts';
  import type { LootLink } from '#lib/loot.ts';
  import LootMessages from '#lib/components/LootMessages.svelte';
  import { ArchiveChecks } from '#lib/workbench/archivechecks.svelte.ts';
  import { ImportReports, tabId as importReportTabId } from '#lib/workbench/importreports.svelte.ts';
  import { Restores, tabId as restoreTabId } from '#lib/workbench/restores.svelte.ts';
  import type { RestoreCheck, RestoreLink } from '#lib/restore.ts';
  import { importTask, OtherManagers, type OtherSetup } from '#lib/workbench/othermanagers.ts';
  import { noticeColors } from '#lib/themes.ts';
  import { ThemeDesigner } from '#lib/workbench/designer.svelte.ts';
  import { OwnThemes, showTheme, valuesOfBuiltIn, type ThemeFile } from '#lib/workbench/ownthemes.svelte.ts';
  import { Places } from '#lib/workbench/places.svelte.ts';
  import { Found } from '#lib/workbench/found.svelte.ts';
  import { GameMods } from '#lib/workbench/gamemods.ts';
  import { GameFolder } from '#lib/workbench/gamefolder.svelte.ts';
  import { FileTabs } from '#lib/workbench/filetabs.svelte.ts';
  import FoundTree from '#lib/components/FoundTree.svelte';
  import GameFolderTree from '#lib/components/GameFolderTree.svelte';
  import { sash } from '#lib/sash.ts';
  import SideSection from '#lib/components/SideSection.svelte';
  import OutputActions from '#lib/components/OutputActions.svelte';
  import ProblemReportPage from '#lib/components/ProblemReport.svelte';
  import { bugForm, ProblemReport, REPORT_TAB } from '#lib/workbench/problemreport.svelte.ts';
  import OutputView from '#lib/components/OutputView.svelte';
  import { load, READING, valueOf, type Loaded, notInstalled } from '#lib/loaded.ts';
  import LoadState from './LoadState.svelte';
  import { ModLists } from '#lib/workbench/modlists.ts';
  import { PutRight } from '#lib/workbench/putright.ts';
  import { askForGood, joined, leaveTexts } from '#lib/workbench/texts.ts';
  import { atWork } from '#lib/workbench/atwork.ts';
  import { leaveRunning, stillRunning } from '#lib/workbench/leaving.ts';
  import ModPage from '#lib/components/ModPage.svelte';
  import NexusBrowser from '#lib/components/NexusBrowser.svelte';
  import CardConflicts from '#lib/components/CardConflicts.svelte';
  import ModPlace from '#lib/components/ModPlace.svelte';
  import ModWindow from '#lib/components/ModWindow.svelte';
  import ReShadeTab from '#lib/components/ReShadeTab.svelte';
  import { ModCard } from '#lib/workbench/modcard.svelte.ts';
  import NexusTab from '#lib/components/NexusTab.svelte';
  import Panel from '#lib/components/Panel.svelte';
  import QuickInput from '#lib/components/QuickInput.svelte';
  import Sash from '#lib/components/Sash.svelte';
  import SettingsEditor from '#lib/components/SettingsEditor.svelte';
  import Dialog from '#lib/components/Dialog.svelte';
  import ApiKeyForm from '#lib/components/ApiKeyForm.svelte';
  import AccountTiers from '#lib/components/AccountTiers.svelte';
  import Banner from '#lib/components/Banner.svelte';
  import SideBar from '#lib/components/SideBar.svelte';
  import Steps from '#lib/components/Steps.svelte';
  import StatusBar from '#lib/components/StatusBar.svelte';
  import { gameTint, ownTint, type Tint } from '#lib/tint.ts';
  import { elsewhere, gameSettings } from '#lib/workbench/gamesettings.ts';
  import TitleBar from '#lib/components/TitleBar.svelte';
  import EmptyList from '#lib/components/EmptyList.svelte';
  import GuidePage from '#lib/components/GuidePage.svelte';
  import ThemeDesignerPage from '#lib/components/ThemeDesigner.svelte';
  import ImportReport from '#lib/components/ImportReport.svelte';
  import RestoreCard from '#lib/components/RestoreCard.svelte';
  import RestorePage from '#lib/components/RestorePage.svelte';
  import ReleaseNotes from '#lib/components/ReleaseNotes.svelte';
  import { GetStarted } from '#lib/workbench/getstarted.svelte.ts';
  import { focusContent, nothingFocused, OTHER_GROUP, takesFocus } from '#lib/focus.ts';
  import FileEditor from '#lib/components/FileEditor.svelte';
  import FoldButton from '#lib/components/FoldButton.svelte';
  import { changelogSection, isMajorMinorUpdate, releaseDate } from '#lib/markdown.ts';
  import CHANGELOG from '../../../CHANGELOG.md?raw';
  import Menu from '#lib/components/Menu.svelte';
  import { contextMenu, textBoxMenus } from '#lib/contextmenu.svelte.ts';
  import Home from '#lib/components/Home.svelte';
  import { HOME_ORDERS, HOME_VIEWS, launchProblem, libraryIfTwo, ordered, outsideTip } from '#lib/home.ts';
  import {
    BY_PRIORITY,
    inLoadOrder,
    COLUMN_IDS,
    COLUMNS,
    DEFAULT_COLUMNS,
    DEFAULT_LOOK,
    LIST_VIEWS,
    TILE_COLUMNS,
    shownColumns,
    toggleColumn,
    type Sort,
    type Standing,
    standings,
  } from '#lib/modcolumns.ts';
  import FaultSearchCard from '#lib/components/FaultSearch.svelte';
  import GameCheck from '#lib/components/GameCheck.svelte';
  import GameRunning from '#lib/components/GameRunning.svelte';
  import FirstStart from '#lib/components/FirstStart.svelte';
  import { Welcome } from '#lib/workbench/welcome.svelte.ts';
  import {
    entryOf,
    grouped,
    menuEntry,
    onTarget,
    paletteItems,
    ShortcutDispatcher,
    shownKey,
    type Command,
  } from '#lib/commands.ts';
  import {
    gameCommands,
    playEntries,
    compareProfileEntries,
    lockEntry,
    profileCommands,
    vanillaEntries,
    type ProfileTarget,
  } from '#lib/workbench/gamecommands.ts';
  import { findHistory, TabHistory, type Place } from '#lib/history.svelte.ts';
  import { hover } from '#lib/hover.ts';
  import { pressOf, resolve, type KeybindingEdit, type UserKeybinding } from '#lib/keybindings.ts';
  import { log } from '#lib/log.ts';
  import { LEVELS, OutputState, type Level, STROMA } from '#lib/output.svelte.ts';
  import { filesTold, Operations } from '#lib/workbench/operations.svelte.ts';
  import { PROGRESS_DELAY, WindowProgress, type ProgressTask } from '#lib/progress.svelte.ts';
  import { picks } from '#lib/picks.svelte.ts';
  import { questions } from '#lib/questions.svelte.ts';
  import { comeForward, confirm, unlisten, windowReady } from '#lib/tauri.ts';
  import { orderQuestion, type ToolOrder } from '#lib/toolorder.ts';
  import { listChanged } from '#lib/plugins.ts';
  import {
    copySaves,
    ownForCopy,
    deleteSaves,
    openSave,
    ownEntries,
    ownText,
    revealSaves,
    saveMenu,
    type OwnHost,
    type SaveRow,
  } from '#lib/workbench/own.ts';
  import SavesTree from '#lib/components/SavesTree.svelte';
  import type {
    CompareState,
    PluginsList,
    CutMove,
    LaunchOptions,
    CleanedUp,
    CleanUpKind,
    ActivityBadge,
    ListPlace,
    MadeThen,
    NeededPlugin,
    SavesView,
    Tool,
    ToolsList,
    NexusLimits,
    ModListState,
    Candidate,
    CollectionsFound,
    LaunchSaid,
    Misfit,
    Misfits,
    Outdated,
    ModConflicts,
    Rule,
    RuleFile,
    ScriptOfSeveral,
    ColorTheme,
    Download,
    DownloadsSort,
    DownloadUpdate,
    Entry,
    FileView,
    ModWindowTab,
    Game,
    GameUpdate,
    GameView,
    HomeGame,
    MenuBarMenu,
    MenuEntry,
    ModalPlace,
    Notice,
    NoticeAction,
    Profile,
    FomodState,
    PanelAlignment,
    PickItem,
    QuickRequest,
    HistoryStep,
    Severity,
    SettingInfo,
    SettingsView,
    SettingValues,
    Tab,
    TitleBarShown,
    TabGroupsState,
    UiState,
    UpdateState,
    VanillaReport,
    GameCheckState,
    VersionUpdate,
    VortexOut,
    RunningGame,
    RunPlugins,
    LocatedFolder,
    GameEnded,
  } from '#lib/types.ts';
  import { movedTabId } from '#lib/workbench/movedgame.ts';
  import {} from '#lib/types.ts';

  // --- Notifications (the toasts, the centre and the bell share one model)
  const notifications = new NotificationsModel();
  /** The bell's place by the notifications' position (notificationsStatus.ts: the title bar's at the top right). */
  const BELL_SIDE = { 'bottom-right': 'right', 'bottom-left': 'left', 'top-right': null } as const;
  let noticeCount = 0;

  /** Shows a notification of the interface's own. The core's errors are phrases in lower case (they also go into
   *  log lines): shown, they start with a capital, as every notification does. */
  function notify(
    severity: Severity,
    message: string,
    suggestion = '',
    action?: NoticeAction | NoticeAction[],
    mods?: string[],
  ) {
    message = message.charAt(0).toUpperCase() + message.slice(1);
    notifications.add({
      id: `ui-${++noticeCount}`,
      message,
      suggestion,
      severity,
      actions: action && [action].flat(),
      mods,
    });
  }

  // --- Stroma's own updates and the outdated-version reminder: lib/workbench/appupdate.svelte.ts; its listeners
  // and effects stay here.
  const appUpdate: AppUpdate = new AppUpdate({
    call,
    notify,
    get current() {
      return current;
    },
    ask: (request) => (quick = request),
    get remind() {
      return settings['update-show-outdated-build-reminder'];
    },
    get builtOn() {
      return builtOn;
    },
  });
  $effect(() => {
    void appUpdate.load();
    return unlisten(listen<UpdateState>('update-state', (e) => appUpdate.take(e.payload)));
  });

  // --- The work running now (downloads, installs, backups, ...): lib/workbench/operations.svelte.ts
  const operations = new Operations({
    notifications,
    notify,
    showOutput: () => void openView('output'),
    showDownloads: () => void showGameSide('downloads'),
  });

  // --- Work in the background (the core's progress.rs: 7-Zip being set up): the status bar's progress item.
  const progress = new WindowProgress();
  $effect(() => {
    invoke<ProgressTask[]>('progress_tasks').then(
      (tasks) => progress.set(tasks),
      () => {},
    );
    return unlisten(listen<ProgressTask[]>('progress', (e) => progress.set(e.payload)));
  });

  // --- The core's data
  let games = $state<Game[]>([]);
  // A profile's tab (#29): an editor tab is one game's profile, as a file's tab in VS Code; each keeps its view.
  const PROFILE_TAB = 'profile:';
  /** A profile tab's id: its game and its profile (`|` can't be in a folder's name). */
  const profileTabId = (game: string, profile: string) => `${PROFILE_TAB}${game}|${profile}`;
  /** The game and profile of a profile tab's id; null for the other tabs. */
  function profileOf(id: string): { game: string; profile: string } | null {
    if (!id.startsWith(PROFILE_TAB)) return null;
    const bar = id.lastIndexOf('|');
    return { game: id.slice(PROFILE_TAB.length, bar), profile: id.slice(bar + 1) };
  }
  /** The views of the open profiles (and the one shown without a tab), by tab id. */
  let views = $state<Record<string, GameView>>({});
  /** The profile shown: the active tab's, or the last one shown while another kind of tab is in front (the side bar
   *  and the status bar keep showing its game). */
  let profileTab = $state('');
  /** What the lists take from the window: lib/workbench/shownlist.svelte.ts */
  const listHost: ShownListHost = {
    get views() {
      return views;
    },
    get found() {
      return foundConflicts;
    },
    get state() {
      return listState;
    },
    get sorts() {
      return sorts;
    },
    get downloads() {
      return downloads;
    },
    newerReShade: (mod) => reshade.newerFor(mod),
  };
  /** The groups of editor tabs (#165): lib/workbench/editorgroups.svelte.ts */
  const groups: EditorGroups = new EditorGroups((group) => new ShownList(listHost, () => listIdOf(group.shown, group)));
  /** The active group's open tab ('': none, Home shows). */
  const activeTab = $derived(groups.active.shown);
  /** The shown profile's mod list, or null while no game is set up. */
  const current = $derived<GameView | null>(views[profileTab] ?? null);
  /** The tab whose game the window shows: the open one, else one of a game that shows in a group beside it, the one active
   *  last. Going over to the guide or Home there doesn't clear the side bar, nor move what was pressed. */
  const gameTab = $derived(
    [activeTab, ...(groups.maximized ? [] : groups.others.map((g) => g.shown))].find(
      (tab) => gameOfTab(tab) !== undefined,
    ),
  );
  /** The game the window shows: `current`, while a tab of a game is open to see (#102). On Home, Release Notes and the like it
   *  is null, and `current` stays the last game for the work that runs and the way back to it. What is shown, and what a
   *  command acts on, goes by this one. */
  const here = $derived(gameTab === undefined ? null : current);
  /** Whether a game is set up (not with every edit or tab, as `current` changes). */
  const hasGame = $derived(games.length > 0);
  let loading = $state(true);

  /** How many calls failed so far (closing stays for a failure's message: {@link editsEnded}). */
  let callsFailed = 0;
  /** The user said no to deleting for good what the Recycle Bin refused: nothing is left to tell (fileActions.ts). */
  class Declined {
    #why: string;
    constructor(why: string) {
      this.#why = why;
    }
    toString = () => this.#why;
  }
  /** Calls a core command; a failure becomes an error notification (and is logged by the core). */
  async function call<T>(command: string, args?: Record<string, unknown>): Promise<T | null> {
    if (AFTER_EDITS.has(command)) await edits();
    try {
      return await core<T>(command, args);
    } catch (e) {
      if (e instanceof Declined) return null;
      callsFailed++;
      // (the core logs what fails, with more of why)
      notify('error', String(e), '', { label: 'Show Output', run: () => void openView('output') });
      return null;
    }
  }
  /** Calls a core command as {@link call} does, but a failure is the caller's to tell. */
  async function core<T>(command: string, args?: Record<string, unknown>): Promise<T> {
    try {
      const answer = await invoke<T>(command, args);
      // (an old version that stays is told, but the work is done all the same)
      if (REPLACING.has(command))
        await invoke('settle_replaced', { saves: SAVES.has(command) }).catch((e) => notify('error', String(e)));
      return answer;
    } catch (e) {
      // (what the Recycle Bin refuses is deleted for good if the user says so: the same call then does it)
      const sure = await invoke<boolean | null>('delete_for_good', {
        message: String(e),
        saves: SAVES.has(command),
      }).catch(() => null);
      if (sure) return core<T>(command, args);
      throw sure === false ? new Declined(String(e)) : e;
    }
  }
  /** The commands that use what the edits leave: they wait for those at work ({@link edits}). */
  const AFTER_EDITS = new Set(['launch_game', 'play_vanilla', 'run_tool', 'run_program', 'restart_to_update']);
  /** The commands that put something new in an old one's place: the old one may be too large for the Recycle Bin. */
  const REPLACING = new Set([
    'install_mods',
    'take_tool_mod',
    'put_back_found',
    'finish_install',
    'copy_saves',
    'save_action',
    'set_own_folders',
    'reshade_preset',
  ]);

  /** The commands that may delete or replace saves: those are asked about before they go for good, each time. */
  const SAVES = new Set(['copy_saves', 'save_action', 'set_own_folders', 'delete_profile']);

  /** How many views have been asked for: an answer shows only if it is the latest (answers may arrive out of order). */
  let viewsAsked = 0;

  // --- Settings (Settings.toml): the values the interface follows, the defaults and the list the Settings page shows
  /** Until the core answers: the defaults (as the core's own). */
  const SETTINGS_BEFORE_READ: SettingValues = {
    'color-theme': 'dark-plus',
    'own-theme': '',
    'startup-editor': 'home',
    'home-view': 'banners',
    'home-order': 'recent',
    'update-mode': 'default',
    'update-show-release-notes': true,
    'update-show-outdated-build-reminder': true,
    'update-title-bar': true,
    'dismissed-notices': [],
    'notifications-position': 'bottom-right',
    'auto-save-mod-lists': false,
    'enable-new-mods': true,
    'check-mod-updates': false,
    'confirm-permanent-delete': true,
    'lock-while-running': true,
    'game-notice': true,
    'status-bar-game-color': true,
    'log-level': 'info',
    'windows-nexus-links': false,
    'windows-archive-menu': false,
  };
  let settings = $state<SettingValues>({ ...SETTINGS_BEFORE_READ });
  /** The settings Settings.toml sets (the Settings page's modified ones). */
  let settingsSet = $state.raw<(keyof SettingValues)[]>([]);
  let settingDefaults = $state<SettingValues>({ ...SETTINGS_BEFORE_READ });
  let settingList = $state.raw<SettingInfo[]>([]);

  /** Reads the settings from the core (at start-up). */
  async function loadSettings() {
    const view = await call<SettingsView>('settings');
    if (!view) return;
    takeSettings(view);
    settingDefaults = view.defaults;
    settingList = view.list;
  }

  /** The settings as the core has them now. */
  function takeSettings(view: SettingsView) {
    settings = view.values;
    askForGood(settings['confirm-permanent-delete']);
    settingsSet = view.set;
  }

  /** Something in Settings.toml that doesn't fit, with the button that opens the file to fix it. */
  function showSettingsProblem(problem: string) {
    notify('warning', problem, '', { label: 'Open Settings (TOML)', run: () => fileTabs.settings() });
  }

  // Settings.toml edited outside Stroma: the core reads it again and sends the settings when they changed, and what
  // doesn't fit (once each).
  $effect(() => unlisten(listen<SettingsView>('settings-changed', (e) => takeSettings(e.payload))));
  $effect(() => unlisten(listen<string[]>('settings-problems', (e) => e.payload.forEach(showSettingsProblem))));

  /** Changes a setting: it shows at once and is remembered in Settings.toml (only its line). If the file can't take
   *  it (a mistake in it), the setting shows as it was again, as VS Code shows what the file has. */
  async function changeSetting<K extends keyof SettingValues>(key: K, value: SettingValues[K], asked = false) {
    if (key === 'windows-nexus-links' && value && !asked && !(await links.mayTake())) return;
    const was = settings[key];
    settings[key] = value;
    try {
      takeSettings(await invoke<SettingsView>('set_setting', { key, value }));
    } catch (e) {
      settings[key] = was;
      notify('error', String(e));
    }
  }

  /** Shows the core's answer with a game's view in profile tab `tab` (the shown one; its id follows the answer's
   *  profile, as after a rename); a failure (already notified) keeps what shows. `changed`: the game's other lists that
   *  show follow, as profiles share their mods. */
  async function showView(answer: Promise<GameView | null>, tab = profileTab, changed = true) {
    const asked = ++viewsAsked;
    const view = await answer;
    if (!view) return;
    const id = keepView(tab, view);
    checkUpdate(view.game);
    if (asked !== viewsAsked) return;
    profileTab = id;
    void loadConflicts(view.game.id, view.game.profile);
    if (changed) void readBeside((of) => of !== id && profileOf(of)?.game === view.game.id);
    void tools.load(view.game.id, () => asked === viewsAsked);
    void plugins.load({ game: view.game.id, profile: view.game.profile }, () => asked === viewsAsked);
  }

  /** Keeps a view under its profile's tab, which was `tab` until now. */
  function keepView(tab: string, view: GameView): string {
    const id = profileTabId(view.game.id, view.game.profile);
    const { [tab]: _old, ...others } = views;
    views = { ...(id === tab ? views : others), [id]: view };
    // (a profile is open in one tab of a group at most: with one already, this tab goes)
    if (id !== tab) groups.becomes(tab, id);
    return id;
  }

  /** The lists the groups beside the active one show, and how often each was asked for. */
  const besideLists = $derived([
    ...new Set(groups.others.map((g) => g.list.id).filter((id) => id && id !== profileTab && profileOf(id))),
  ]);
  const besideAsked: Record<string, number> = {};
  /** Reads those of them again that `which` says. */
  async function readBeside(which: (id: string) => boolean) {
    for (const id of besideLists.filter(which)) {
      const asked = (besideAsked[id] = (besideAsked[id] ?? 0) + 1);
      const view = await viewOf(id);
      if (!view || asked !== besideAsked[id]) continue;
      keepView(id, view);
      void loadConflicts(view.game.id, view.game.profile);
    }
  }
  // (those not read yet: a group that came back with the start, a tab gone to while its game is another)
  const besideUnread = $derived(JSON.stringify(besideLists.filter((id) => !views[id])));
  $effect(() => {
    const ids: string[] = loading ? [] : JSON.parse(besideUnread);
    if (ids.length) untrack(() => void readBeside((id) => ids.includes(id)));
  });
  // (one read before whose conflicts went while it didn't show: its tab was behind the one dragged out beside it, #178)
  const besideUnfound = $derived(JSON.stringify(besideLists.filter((id) => views[id] && !foundConflicts[id])));
  $effect(() => {
    const ids: string[] = JSON.parse(besideUnfound);
    untrack(() => {
      for (const { game, profile } of ids.map(profileOf).filter((p) => !!p)) void loadConflicts(game, profile);
    });
  });

  /** Takes a profile's view the core gave for work that may have been started a while ago: shown when that profile is
   *  the one shown, else kept for its tab. */
  async function takeView(view: GameView) {
    const id = profileTabId(view.game.id, view.game.profile);
    if (id === profileTab) await showView(Promise.resolve(view), id);
    else if (views[id]) {
      views = { ...views, [id]: view };
      if (besideLists.includes(id)) void loadConflicts(view.game.id, view.game.profile);
    }
  }

  /** The games whose update check ran this session (Refresh runs it again: Steam may have updated one meanwhile). */
  let updateChecked = new Set<string>();
  /** After Steam updated a game (#11, core: games/update.rs): the mods that replace files the update changed, said
   *  once per update; the files are in Output. Nothing to say when no mod touches them (logged). */
  function checkUpdate(game: Game) {
    if (!game.install || updateChecked.has(game.id)) return;
    updateChecked.add(game.id);
    invoke<GameUpdate | null>('game_update', { game: game.id })
      .then((update) => {
        if (!update?.mods.length) return;
        // (the notes the core left on those mods show in the list)
        if (current?.game.id === game.id)
          void showView(call<GameView>('game_view', { game: game.id, profile: current.game.profile }));
        const names = update.mods.map((m) => m.name);
        const mods = names.length === 1 ? '1 mod replaces' : `${names.length} mods replace`;
        notify(
          'warning',
          `${game.name} was updated. ${mods} files the update changed or removed: ${names.join(', ')}.`,
          'Look for updates of these mods, or check that they still work. The mod list marks them until their files change.',
          { label: 'Show Output', run: () => void openView('output') },
        );
      })
      .catch((e) => log.warn(`update check, ${game.name}: ${e}`));
  }

  /** A profile tab's view from the core; its profile gone (deleted outside Stroma), the game's profile in use. */
  async function viewOf(id: string): Promise<GameView | null> {
    const p = profileOf(id);
    if (!p) return null;
    try {
      return await invoke<GameView>('game_view', p);
    } catch (e) {
      log.warn(`profile tab ${id}: ${e}`);
    }
    if (views[id]) return call<GameView>('game_view', { game: p.game });
    // (nothing to show in the tab meanwhile: the tab says why itself)
    const read = await load(`game ${p.game}`, () => invoke<GameView>('game_view', { game: p.game }), retry);
    listReads = { ...listReads, [id]: read };
    return valueOf(read);
    function retry() {
      listReads = { ...listReads, [id]: READING };
      if (besideLists.includes(id)) void readBeside((of) => of === id);
      else void showView(viewOf(id), id);
    }
  }
  /** How reading a profile tab's list stands, by its id, while it has none to show. */
  let listReads = $state.raw<Record<string, Loaded<GameView>>>({});

  /** Opens a game's profile in its tab (switching to it when it is open, as VS Code does with a file); a `preview`
   *  takes the preview tab's place. */
  function openProfile(game: string, profile: string, preview = false) {
    const id = profileTabId(game, profile);
    openTab({ id, label: views[id]?.game.name ?? '', icon: 'layers' }, preview);
  }

  /** The game a tab is of (a profile's, its conflicts, its Nexus Mods tab, a collection, a file of it or of its mods);
   *  undefined: of none (Home, Release Notes, the guide, Stroma's own files). */
  function gameOfTab(tab: string): string | undefined {
    const file = fileTabs.tabs[tab]?.file;
    const of =
      profileOf(tab)?.game ??
      pairOf(tab)?.game ??
      collections.tabs[tab]?.game ??
      (file && 'game' in file ? file.game : undefined);
    return (
      of ??
      games.find((g) =>
        [browseTabId, conflictTabId, importReportTabId, lootTabId, restoreTabId].some((idOf) => tab === idOf(g.id)),
      )?.id
    );
  }
  /** The profile that comes along with a tab of another game than the shown one, as the active editor's repository does in
   *  VS Code (scmViewService.ts): the game's last one shown. */
  function profileFor(tab: string): string | null {
    // (a comparison's right side, as the file a diff editor edits is its right one)
    const pair = pairOf(tab);
    if (pair) {
      const right = profileTabId(pair.game, pair.right);
      return right === profileTab ? null : right;
    }
    const of = gameOfTab(tab);
    const game = games.find((g) => g.id === of);
    if (!game || profileOf(profileTab)?.game === game.id) return null;
    return recentProfiles.find((id) => profileOf(id)?.game === game.id) ?? profileTabId(game.id, game.profile);
  }

  // The active tab a profile's, or another of a game's: that game is the one shown. As it was last until it is read
  // again: what changed meanwhile in another of the game's tabs (a new profile, an installed mod) is in it too.
  $effect(() => {
    const tab = gameTab ?? activeTab;
    untrack(() => {
      const id = profileOf(tab) ? tab : profileFor(tab);
      if (!id || id === profileTab) return;
      if (views[id]) profileTab = id;
      void showView(viewOf(id), id, false);
    });
  });

  // The tabs' titles: the game's name, and the profile after it (dimmed) when the game has another tab open (as VS
  // Code tells files of the same name apart), in whichever group.
  $effect(() => {
    const open = groups.tabs;
    const titled = (tabs: Tab[]) => {
      const now = tabs.map((t) => {
        const p = profileOf(t.id);
        if (!p) return t;
        const label = views[t.id]?.game.name ?? games.find((g) => g.id === p.game)?.name ?? t.label;
        const twin = open.some((o) => o.id !== t.id && profileOf(o.id)?.game === p.game);
        const locked = views[t.id]?.profiles.some((of) => of.name === p.profile && of.locked)
          ? 'Locked mod list'
          : undefined;
        const title = `${label} · ${p.profile}${locked ? ` · ${locked}` : ''}`;
        return { ...t, label, locked, description: twin ? p.profile : undefined, title };
      });
      const isSame = (t: Tab, i: number) =>
        t.label === tabs[i].label && t.title === tabs[i].title && t.description === tabs[i].description;
      return now.every(isSame) ? tabs : now;
    };
    const now = groups.all.map((group) => titled(group.tabs));
    untrack(() => groups.all.forEach((group, i) => now[i] !== group.tabs && (group.tabs = now[i])));
  });

  /** The mod list's columns (once for every game), each profile's folded separators by tab id, and whether ignored
   *  conflicts show (State.toml's mod-list). */
  let listState = $state<ModListState>({
    ...DEFAULT_COLUMNS,
    ...DEFAULT_LOOK,
    folded: {},
    'show-ignored-conflicts': false,
    'hide-off': [],
  });
  /** What the core found out about the mods of the profiles that show, by tab id: read again with every view. */
  let foundConflicts = $state.raw<Record<string, FoundConflicts>>({});
  let conflictsTree = $state<ConflictsTree>();

  // --- The mod list's table (#53, lib/modcolumns.ts)
  const listColumns = $derived(shownColumns(listState.columns));
  /** Each tab's sorting, until it closes. */
  let sorts = $state<Record<string, Sort>>({});
  /** What a page on Nexus Mods is called, once it was read. */
  const pageNames = (id: number) => downloads.pages[id]?.name;
  /** The profile a group's tab shows, or the one that comes along with it (the last one shown, for a tab of no game); the
   *  active group's stays the window's until the new one is read. */
  function listIdOf(tab: string, group: EditorGroup): string {
    const id = profileOf(tab) ? tab : (profileFor(tab) ?? profileTab);
    return views[id] || group !== groups.active ? id : profileTab;
  }
  /** The active group's list: what the side bar, the menus and the keys go by. */
  const list = $derived(groups.active.list);
  const conflictsRead = $derived(list.conflictsRead);
  const allConflicts = $derived(list.allConflicts);
  const conflicts = $derived(list.conflicts);
  const conflictCounts = $derived(list.conflictCounts);
  const someIgnored = $derived(list.someIgnored);
  /** Collapse All / Expand All fold or open all of a list: the tab's title actions, the menus. */
  const foldEntries = (): MenuEntry[] => [
    { label: 'Collapse All', keybinding: 'Ctrl+LeftArrow', disabled: list.allFolded, run: () => list.foldAll(true) },
    { label: 'Expand All', disabled: list.noneFolded, run: () => list.foldAll(false) },
  ];
  /** The columns to tick: the header's right-click menu and View > Mod List Columns. */
  const columnsMenu = (): MenuEntry[] => [
    ...(listView === 'grid' ? TILE_COLUMNS : COLUMN_IDS).map((id) => ({
      label: COLUMNS[id].label,
      checked: listColumns.includes(id),
      run: () => (listState.columns = toggleColumn(listColumns, id)),
    })),
    'separator',
    { label: 'Reset Columns', run: () => (listState = { ...listState, ...DEFAULT_COLUMNS }) },
  ];
  const listView = $derived(LIST_VIEWS.some(([id]) => id === listState.view) ? listState.view : 'list');
  /** An installed mod's picture, its own or its Nexus Mods page's; an adult page's only as the account shows them. */
  function pictureOf(game: string, { name, picture, nexusId, installed = null }: Entry): ModPictureOf | null {
    const adult = adultPictures(nexus.adult);
    if (nexusId && downloads.pages[nexusId]?.adult && !adult) return null;
    if (picture) return { game, mod: name, file: picture, installed };
    return nexusId ? { game, page: nexusId, adult } : null;
  }
  const toggleLook = (what: 'groups-on-cards' | 'column-headers') => (listState[what] = !listState[what]);
  function resetListView() {
    listState = { ...listState, ...DEFAULT_COLUMNS, ...DEFAULT_LOOK };
    list.hideOff(false);
    delete sorts[profileTab];
  }
  /** How the mod list looks (#157): the headings' right-click menu, View > Mod List View and, with the columns and the
   *  sorting, the View button beside its path. */
  const lookEntries = (): MenuEntry[] => [
    ...LIST_VIEWS.map(([id, label]) => ({
      label: `View as ${label}`,
      checked: listView === id,
      run: () => void (listState.view = id),
    })),
    'separator',
    {
      label: 'Groups on Cards',
      checked: listState['groups-on-cards'],
      run: () => toggleLook('groups-on-cards'),
    },
    {
      label: 'Column Headers',
      checked: listState['column-headers'] && listView !== 'grid',
      disabled: listView === 'grid', // (tiles have no columns to be over)
      run: () => toggleLook('column-headers'),
    },
    'separator',
    {
      label: 'Hide Mods That Are Off',
      checked: list.hidesOff,
      disabled: !current,
      run: () => list.hideOff(!list.hidesOff),
    },
  ];
  const listViewMenu = (): MenuEntry[] => [
    ...lookEntries(),
    'separator',
    { label: 'Columns', run: () => {}, submenu: columnsMenu() },
    { label: 'Sort By', run: () => {}, submenu: sortEntries() },
    'separator',
    { label: 'Reset View', run: resetListView },
  ];
  /** Sort By: the headings' right-click menu and View > Sort Mod List By (Priority ascending: the load order). */
  const sortEntries = (): MenuEntry[] => {
    const set = (sort: Sort) => list.sortBy(sort);
    const { by, descending } = list.sort;
    return [
      { label: 'On', checked: by === 'on', run: () => set({ by: 'on', descending }) },
      { label: 'Name', checked: by === 'name', run: () => set({ by: 'name', descending }) },
      ...listColumns.map((id) => ({
        label: COLUMNS[id].label,
        checked: by === id,
        run: () => set({ by: id, descending }),
      })),
      'separator',
      { label: 'Ascending', checked: !descending, run: () => set({ by, descending: false }) },
      { label: 'Descending', checked: descending, run: () => set({ by, descending: true }) },
      'separator',
      { label: 'Load Order', disabled: inLoadOrder(list.sort), run: () => set(BY_PRIORITY) },
    ];
  };
  /** The mods' sizes (walked while the Size column shows, again when the installed mods change). */
  let modSizes = $state<Record<string, number>>({});
  $effect(() => {
    const mods = installedMods;
    if (!mods || !listColumns.includes('size')) return;
    const game: string = JSON.parse(mods)[0];
    modSizes = {};
    invoke<Record<string, number>>('mod_sizes', { game })
      .then((sizes) => installedMods === mods && (modSizes = sizes))
      .catch((e) => log.warn(`mod sizes of ${game}: ${e}`));
  });
  /** The mod list's "Show Conflicts" (its flag, its menu): the Conflicts view, at the mod. */
  async function showConflicts(name: string) {
    await showGameSide('conflicts');
    conflictsTree?.reveal(name);
  }

  // --- The modal (VS Code 1.147's): the Settings editor (#21) or the Keyboard Shortcuts page (#22)
  let modal = $state<'settings' | 'keybindings' | 'storage' | null>(null);
  const unsavedTab = (mod: string | null, paths: string[]) => {
    const target = targetOf(current);
    if (!target) return false;
    const { game } = target;
    const open =
      mod === null
        ? fileTabs.outputAt(game, paths, ownOutput(target))
        : paths.flatMap((path) => fileTabs.at(game, mod, path));
    return open.some((id) => fileTabs.dirty[id]);
  };
  const fileClip = new FileClip();
  // --- The lock on a profile's mod list (#147): lib/workbench/listlock.ts
  /** Takes what the game's profiles are now into every tab of the game: a lock is asked of whichever is open. */
  function takeProfiles(view: GameView) {
    const taken = ([id, v]: [string, GameView]) =>
      [id, v.game.id === view.game.id ? { ...v, profiles: view.profiles } : v] as const;
    views = Object.fromEntries(Object.entries(views).map(taken));
    return takeView(view);
  }
  const listLock: ListLock = new ListLock({
    call,
    profiles: (game) => Object.values(views).find((v) => v.game.id === game)?.profiles ?? [],
    get notifications() {
      return notifications;
    },
    takeView: takeProfiles,
    duplicate: duplicateProfile,
  });
  function duplicateProfile({ game, profile }: Target) {
    const view = Object.values(views).find((v) => v.game.id === game);
    if (view) ofProfile.duplicate.run(profileTarget(view, profile));
  }
  const listLocked = $derived(list.locked);
  // --- The Mod view (#101): a mod beside the open tab (lib/workbench/modcard.svelte.ts; ModWindow.svelte draws it too)
  const modCard: ModCard = new ModCard(
    {
      call,
      notify,
      get current() {
        return current;
      },
      ask: (request) => (quick = request),
      get visible() {
        return viewShowing('mod');
      },
      async open() {
        modCard.opened = true;
        await openView('mod');
      },
      get running() {
        return isRunning;
      },
      edit,
      lock: listLock,
      unsavedTab,
      get tools(): Tools {
        return tools;
      },
      opened: (mod) => {
        if (mod?.nexusId != null) downloads.readPage(mod.nexusId);
      },
      openText: (mod, path) => void openText(mod, path),
      hasPage: (key) => !!downloads.row(key),
      went: (mod) => void modList?.activate(mod.name),
    },
    fileClip,
  );
  $effect(() => {
    void [current?.game.id, modCard.name, modCard.mod === undefined];
    untrack(() => modCard.turn());
  });
  $effect(() => modCard.area.read());
  // --- The page's Nexus Mods tab (NexusTab.svelte): lib/workbench/nexustab.svelte.ts
  const cardNexus: NexusTabArea = new NexusTabArea({
    call,
    notify,
    get current() {
      return current;
    },
    ask: (request) => (quick = request),
    get downloads(): Downloads {
      return downloads;
    },
    get own() {
      const modId = modCard.mod?.nexusId ?? openDownload?.modId;
      return modId == null ? null : { modId, download: openDownload ?? undefined };
    },
    get shown() {
      return viewShowing('mod') && (openDownload ? true : !!modCard.mod && modCard.area.open.tab === 'nexus');
    },
    get nexusDomain() {
      return nexusDomain;
    },
    openMod: (mod, tab) => openMod(mod, tab),
  });
  $effect(() => {
    const mod = `${current?.game.id}|${cardNexus.ownId}`;
    untrack(() => cardNexus.opened(mod));
  });
  $effect(() => cardNexus.read());

  // (closing Stroma asks too while there are texts to lose, and writes the layout a change hasn't written yet)
  $effect(() =>
    unlisten(
      getCurrentWindow().onCloseRequested(async (e) => {
        // (a question is open: it stays, and is what there is to answer first)
        if (questions.now) {
          e.preventDefault();
          return comeForward();
        }
        // (one question for all of them: a Cancel leaves everything as it is)
        const unsaved = joined([
          await modCard.area.unsavedTexts(),
          fileTabs.unsavedTexts(),
          modLists.unsavedTexts(Object.keys(views)),
        ]);
        if (unsaved.names.length || stillRunning(operations.all).length) await comeForward();
        if (!(await leaveTexts(unsaved))) return e.preventDefault();
        if (!(await leaveRunning(operations.all))) return e.preventDefault();
        if (!(await editsEnded())) return e.preventDefault();
        await saveUi();
      }),
    ),
  );

  /** Keeps a mod's notes; whether they are. The answer shows without the rest of the view being read again: nothing else changed. */
  async function saveNotes(name: string, notes: string, target = targetOf(current)): Promise<boolean> {
    if (!target) return false;
    const tab = profileTabId(target.game, target.profile);
    const args = { ...target, name, notes };
    const view = await call<GameView>('set_mod_notes', args);
    if (view && views[tab]) views[tab] = view;
    return !!view;
  }

  const outputMenu = (): MenuEntry[] => [
    { label: 'Open', keybinding: 'Enter', run: () => void openOutput() },
    ...(conflictCounts[OUTPUT] ? [{ label: 'Show Conflicts', run: () => void showConflicts(OUTPUT) }] : []),
    {
      label: 'Reveal in File Explorer',
      run: () => void call('reveal_mod_files', { ...targetOf(current), name: null, paths: [] }),
    },
    'separator',
    ...modCard.area.outputEntries([]),
  ];

  /** "Update to ..." of a mod with an update (its window, its menu, its flag in the list); empty without one. */
  function modUpdate(name: string) {
    const held = modOf(name);
    const reshadeVersion = held && reshade.newerFor(held);
    if (reshadeVersion) return [{ label: updateLabel(reshadeVersion), run: () => void reshade.update() }];
    const newer = downloads.updateOf(name);
    if (newer && isPossible(newer)) return [{ label: POSSIBLE, run: () => void downloads.askAbout([newer]) }];
    if (!newer || !isWaiting(newer)) return [];
    return [{ label: updateLabel(newVersion(newer)), run: () => void downloads.update(newer) }];
  }

  const outputActions = () =>
    modCard.area
      .outputEntries([])
      .flatMap((e) => (typeof e === 'object' && e.run ? [{ label: e.label, disabled: e.disabled, run: e.run }] : []));
  /** The buttons of a mod's window and of the Mod view: what VS Code's extension page has for an installed extension. */
  function modButtons(mod: Entry) {
    const runs = isRunning ? `${current?.game.name} is running` : undefined;
    const download = downloads.holding(mod.name);
    const waiting = download ? downloads.waiting(download).length : 0;
    return [
      ...modUpdate(mod.name).map((update) => ({ ...update, prominent: update.label !== POSSIBLE })),
      { label: mod.enabled ? 'Turn Off' : 'Turn On', run: () => modActions.setEnabled([mod], !mod.enabled) },
      // (Reinstall is in the Manage gear's Files too)
      ...(download && waiting
        ? [
            {
              label: waiting > 1 ? 'Install Others...' : 'Install Other File',
              disabled: isRunning,
              why: runs,
              run: () => void downloads.installWaiting(download),
            },
          ]
        : modActions.reinstallEntry(mod).map((again) => ({ ...again, why: runs }))),
      { ...entryOf(modActions.commands.delete, [mod]), why: runs },
    ];
  }
  /** The Mod view's Manage menu, while open. */
  let cardGear = $state<{ x: number; y: number; keyboard: boolean } | null>(null);
  /** The Mod view's Manage menu: the mod list's for this mod, but what is in the view itself or is about the list. */
  function manageMenu(mod: Entry): MenuEntry[] {
    return grouped(
      [{ label: listShown ? 'Show in Mod List' : 'Go to Mod List', run: () => void showInModList(mod.name) }],
      [
        ...(conflictCounts[mod.name] ? [{ label: 'Show Conflicts', run: () => void showConflicts(mod.name) }] : []),
        ...modActions.filesEntry(mod),
        ...modActions.nexusEntry(mod),
        ...gameMods.pageEntries(mod),
      ],
      [
        entryOf(modActions.commands.reveal, [mod]),
        {
          ...entryOf(modActions.commands.rename, mod, 'F2'),
          run: () => renameBeside(mod),
        },
        ...gameMods.backEntries([mod]),
      ],
    );
  }
  /** Rename... in the Mod view: in the mod's row, or in the view's title while the list doesn't show. */
  function renameBeside(mod: Entry) {
    if (listShown && !sideParts.maximized) void showInModList(mod.name).then(() => modList?.rename(mod));
    else modCard.area.view?.renameTitle();
  }
  /** The names the other mods have. */
  const modNames = (but: Entry) =>
    current?.entries.flatMap((e) => (e.isSeparator || e.name === but.name ? [] : [e.name])) ?? [];

  // --- Showing a mod (#101): the open tab stays, as VS Code opens to the side what is asked for from a view. "Go to Mod
  // List" is the one that leaves; in the mod list itself the mod is selected there.
  /** Brings the open profile's mod list to the front. */
  async function showModList() {
    if (!current) return;
    // (a group beside that shows it does; else it opens in the active one)
    const id = profileTabId(current.game.id, current.game.profile);
    const beside = activeTab !== id && groups.others.find((g) => g.shown === id);
    if (beside) groups.activate(beside);
    else openProfile(current.game.id, current.game.profile);
    await tick();
  }
  /** "Show in Mod List", "Go to Mod List": the mod selected in the mod list. */
  async function showInModList(name: string) {
    await showModList();
    await modList?.reveal(name);
    void modCard.follow(modOf(name));
  }
  const modOf = (name: string) =>
    current?.entries.find((e) => !e.isSeparator && e.name.toLowerCase() === name.toLowerCase());
  /** Opens a mod's page in the Mod view (#130): beside the open tab, which stays as it is and keeps the keyboard, so that the
   *  arrows go on through the list. Its notes are asked for to type in them. Whether it shows. */
  async function openMod(mod: Entry, tab?: ModWindowTab): Promise<boolean> {
    if (!(await modCard.show(mod, tab))) return false;
    fitPage();
    if (tab === 'notes') {
      await tick();
      modCard.area.view?.focusNotes();
    }
    say(`${mod.name} shown in the Mod view`);
    return true;
  }
  /** Opens Game Output's page. */
  async function openOutput(tab?: ModWindowTab) {
    if (!(await modCard.showOutput(false, tab))) return;
    fitPage();
    say(`${OUTPUT} shown in the Mod view`);
  }
  /** Opens a text file of a mod (null: Game Output's) in an editor tab. */
  const openText = (mod: string | null, path: string, preview = false) =>
    current &&
    (mod === null
      ? fileTabs.output(current.game.id, path, preview)
      : fileTabs.inMod(current.game.id, mod, path, baseName(shownPath(path)), preview));
  /** A page just opened is large where there is no room beside the list. */
  const fitPage = () => void (partOf('mod') === 'secondary' && !roomBeside && modLarge());
  /** Opens a download's page (#130): its mod's, at Nexus Mods, where it is installed. `passing`: the selection went to it, and
   *  only an open Mod view follows. */
  async function showDownload(d: Download, passing = false) {
    const mod = modActions.profileModOf(d);
    const tab = mod?.nexusId == null ? undefined : 'nexus';
    if (!mod) {
      if ((await modCard.showPage(d.key, passing)) && !passing) fitPage();
    } else if (!passing) await openMod(mod, tab);
    else {
      await modCard.follow(mod);
      if (tab && modCard.name === mod.name && viewShowing('mod')) modCard.area.open.tab = tab;
    }
  }
  /** Ctrl+Enter: its page in place of the list. */
  async function openLarge(mod: Entry) {
    if ((await openMod(mod)) && partOf('mod') === 'secondary') modLarge();
  }
  /** The page fills the editor's place as it was opened: Escape closes it, and doesn't only make it small. */
  let openedLarge = false;
  function modLarge() {
    if (sideParts.maximized) return;
    maximizeSecondary(true);
    openedLarge = true;
  }
  /** Escape in a large page: back to the list, at the mod shown. */
  async function leaveLarge() {
    if (openedLarge && !(await modCard.area.canLeave())) return;
    if (openedLarge) hideMod();
    maximizeSecondary(false);
    await tick();
    focusContent();
  }
  /** "Show Mod" (Enter, a double click): its page beside the open tab, and the mod in sight where that is the mod list; from a
   *  tab of no game, in the mod list. */
  async function showMod(name: string) {
    const mod = modOf(name);
    if (!mod || !here) return showInModList(name);
    if (await openMod(mod)) modList?.bring([mod.name]);
  }
  /** The menu entries that show mod `name`; `named`: they say which, `key`: the first's shortcut. */
  function showEntries(name: string, { named = false, key }: { named?: boolean; key?: string } = {}): MenuEntry[] {
    if (!here || !modOf(name))
      return [
        {
          label: named ? `Show '${name}' in Mod List` : 'Show in Mod List',
          keybinding: key,
          run: () => void showInModList(name),
        },
      ];
    return [
      { label: named ? `Show '${name}'` : 'Show Mod', keybinding: key, run: () => void showMod(name) },
      {
        label: named
          ? `${listShown ? 'Show' : 'Go to'} '${name}' in Mod List`
          : listShown
            ? 'Show in Mod List'
            : 'Go to Mod List',
        run: () => void showInModList(name),
      },
    ];
  }
  /** The button that shows mods just installed: several, or those of another profile, in their mod list. */
  function showInstalled(target: Target, names: string[]) {
    const open = () => here?.game.id === target.game && here.game.profile === target.profile;
    return names.length === 1 && open() && !listShown
      ? { label: 'Show Mod', run: () => void (open() ? showMod(names[0]) : showMods(target, names)) }
      : { label: 'Show in Mod List', run: () => void showMods(target, names) };
  }
  /** The active row of a list is about mod `name` now: an open Mod view follows. */
  const followMod = (name: string | undefined) => void (name && modCard.follow(modOf(name)));

  /** Opens the target's profile with these mods selected, the first active, and the keyboard in the list. */
  async function showMods({ game, profile }: Target, names: string[]) {
    await openProfile(game, profile);
    await tick();
    await modList?.reveal(names[0]);
    await modList?.showNew(names);
  }

  /** VS Code's Go to File (Ctrl+P; quickaccess's file picker): the open profile's mods, each with its separator, the
   *  pick shown in the mod list; then the files of the game's folder as the game sees it, each with the mod it comes
   *  from, the pick shown in the Explorer (`gameFolder.search` finds them). */
  function modPicks(modes: boolean): QuickRequest {
    let group = '';
    const first: PickItem[] = modes
      ? (['go-to-mod', 'command-palette'] as const).map((id) => ({
          id: `mode:${id}`,
          label: id === 'go-to-mod' ? (here ? 'Go to Mod or File' : 'Go to Game') : 'Show and Run Commands >',
          keybinding: keyOf(id),
        }))
      : [];
    if (!here) return gamePicks(first);
    const mods: PickItem[] = (here.there ?? []).map(({ name }) => ({
      ...{ id: name, label: name, description: IN_GAME.name, icon: 'layers' },
    }));
    for (const e of here.entries) {
      if (e.isSeparator) group = e.name;
      else mods.push({ id: e.name, label: e.name, description: group || undefined, icon: 'layers' });
    }
    const headed = (items: PickItem[], separator: string) =>
      items.map((item, i) => (i ? item : { ...item, separator }));
    return {
      placeholder: `Search ${here.game.name}'s mods and files by name (type > for commands)`,
      noMatches: 'No matching mods or files',
      find: (typed) => {
        if (!typed) return [...first, ...(modes ? headed(mods, 'mods') : mods)];
        const found = bestFirst(typed, mods);
        const files = gameFolder.found(typed).map(({ path, mod }): PickItem => ({
          id: `file:${path}`,
          label: baseName(path),
          description: [mod ?? "the game's own", folderOf(path)].filter(Boolean).join(', '),
          icon: 'file',
          button: mod && mod !== OUTPUT ? { icon: 'layers', tooltip: `Show '${mod}' in Mod List` } : undefined,
        }));
        return [...headed(found, 'mods'), ...headed(files, 'game files')];
      },
      onpick: ({ id }) => {
        if (id === 'mode:go-to-mod') quickAccess('');
        else if (id === 'mode:command-palette') openPalette();
        else if (id.startsWith('file:')) void revealInExplorer(id.slice(5));
        else void showInModList(id);
      },
      onbutton: ({ id }) => {
        const mod = gameFolder.modOf(id.slice(5));
        quick = null;
        if (mod) void showInModList(mod);
      },
    };
  }

  // --- The Conflicts view's rows (M4, core: conflicts.rs)
  /** A Conflicts row's right-click menu, as the Explorer's for a file (#42): its mod in the mod list; the file (or the
   *  mod's folder) in Explorer, and a file in the Explorer view; a file's path in the game's folder to copy (VS Code's
   *  Copy Relative Path). */
  function conflictMenu(row: ConflictRow, picked: ConflictRow[] = [row]): MenuEntry[] | null {
    if (picked.length > 1) return conflictsMenu(picked);
    const output = row.mod === OUTPUT;
    const path = row.path;
    const places = [
      ...(output ? [] : showEntries(row.mod)),
      ...otherEntries(row),
      ...(path && row.onePath ? compareEntries(path, row.mod, row.others ?? []) : []),
    ];
    const entries: MenuEntry[] = [
      ...(places.length ? [...places, 'separator' as const] : []),
      // (in a merged file a rule changes nothing)
      ...(row.merged
        ? []
        : ruleEntries(
            row.mod,
            path ? (row.others ?? []) : rivalsOf(row.mod, allConflicts, OUTPUT),
            row.onePath ? { file: path } : {},
          )),
      ...ignoreEntries(row),
      ...(path || !output
        ? [{ label: 'Reveal in File Explorer', keybinding: 'Shift+Alt+R', run: () => revealConflicts([row]) }]
        : []),
      ...(path ? [{ label: 'Reveal in Explorer View', run: () => void revealInExplorer(row.shownAt ?? path) }] : []),
      ...(path ? ['separator' as const, { label: 'Copy Relative Path', run: () => void copyText(path) }] : []),
    ];
    return entries.length ? entries : null;
  }

  /** "Compare with 'Gamma'" for a text file of `mod` that others have too, in the diff editor. */
  function compareEntries(path: string, mod: string, others: string[]): MenuEntry[] {
    const target = targetOf(current);
    if (!target || mod === OUTPUT || !isTextFile(path)) return [];
    const names = others.filter((name) => name !== OUTPUT);
    const run = (name: string) => () => void fileTabs.compare(target, path, mod, name);
    if (names.length <= 3) return names.map((name) => ({ label: `Compare with '${name}'`, run: run(name) }));
    return [{ label: 'Compare with', run: () => {}, submenu: names.map((name) => ({ label: name, run: run(name) })) }];
  }

  /** The way from a shared file to the mods it is shared with, and out of losing it: "Move Below 'Gamma'". */
  function otherEntries({ mod, others = [], losesTo, loadAfter }: ConflictRow): MenuEntry[] {
    const goTo = others
      .filter((name) => name !== OUTPUT)
      .map((name) => ({ label: `Show '${name}'`, run: () => void showMod(name) }));
    const below = mod !== OUTPUT && losesTo !== undefined && losesTo !== OUTPUT && ![mod, losesTo].some(gameMods.has);
    return [
      ...(goTo.length > 3 ? [{ label: 'Show Other Mod', run: () => {}, submenu: goTo }] : goTo),
      ...(below
        ? [
            {
              label: `Move Below '${losesTo}'`,
              disabled: isRunning,
              run: () => void modActions.moveBelow(mod, losesTo),
            },
          ]
        : []),
      ...gameMods.moveEntries([mod, ...others]),
      ...(loadAfter
        ? [
            {
              label: `Load ${loadAfter.own} After ${loadAfter.winner}${loadAfter.cannot ? ` (${loadAfter.cannot})` : ''}`,
              disabled: isRunning || !!loadAfter.cannot,
              run: () => void edit('move_plugin_below', { name: loadAfter.own, below: loadAfter.winner }),
            },
            { label: `Show ${loadAfter.own} in Plugins`, run: () => void showPlugin(loadAfter.own) },
          ]
        : []),
    ];
  }

  /** The menu of several rows: what can be done to all of them. */
  function conflictsMenu(picked: ConflictRow[]): MenuEntry[] | null {
    const paths = picked.flatMap((r) => r.path ?? []);
    const entries: MenuEntry[] = [
      ...ignoreEntries(...picked),
      ...(picked.some(hasPlace)
        ? [{ label: 'Reveal in File Explorer', keybinding: 'Shift+Alt+R', run: () => revealConflicts(picked) }]
        : []),
      ...(paths.length
        ? ['separator' as const, { label: 'Copy Relative Paths', run: () => void copyText(paths.join('\r\n')) }]
        : []),
    ];
    return entries.length ? entries : null;
  }

  /** Every two mods that share files, and how the others stand to the mod in the Mod view. */
  const conflictPairs = $derived(pairsOf(conflicts));
  const cardStanding = $derived(standings(conflicts, new Set(modCard.name === undefined ? [] : [modCard.name])));
  /** The conflict the user looks at (#130), and in which of the views: its mods are marked in the mod list, in place of those
   *  the selected mod has conflicts with, until the user goes on in the list or that view is gone. */
  let looked = $state.raw<{ match: Match | null; mod: string; from: 'view' | 'tab' | 'page' } | null>(null);
  const lookedAt = $derived.by(() => {
    if (!looked) return null;
    const { match, mod, from } = looked;
    const inPage = () => !!modCard.mod && viewShowing('mod') && modCard.tab === 'conflicts';
    const shows = { view: () => !!conflictsTree, tab: () => !!conflictTabs.tabs[activeTab], page: inPage };
    if (!shows[from]()) return null;
    if (!match) return mod ? { names: [mod], match, marks: standings(conflicts, new Set([mod])) } : null;
    const now = matchNow(match, conflictPairs);
    if (!now) return null;
    const marks = Object.fromEntries([...now.losers.map((name) => [name, 'loses']), [now.winner, 'wins']]);
    return { names: [now.winner, ...now.losers], match: now, marks: marks as Record<string, Standing> };
  });
  let looks = 0;
  /** The user went to a conflict's row: an open Mod view shows its mod there, and the list keeps its place unless none of
   *  the mods is in sight. */
  async function look(row: ConflictPageRow, from: 'view' | 'tab' | 'page') {
    const at = ++looks;
    const mod = (from === 'tab' && winnerOf(row)) || row.mod;
    // (one after the other: Svelte breaks a list that two updates change at once)
    if (from !== 'page') await modCard.follow(modOf(mod));
    if (at !== looks) return;
    looked = { match: matchOf(row), mod: row.mod, from };
    await tick();
    if (!lookedAt) return;
    if (from !== 'page' && lookedAt.match && modCard.name === mod) modCard.area.open.tab = 'conflicts';
    modList?.bring(lookedAt.names);
  }
  const stopLooking = () => void (looks++, (looked = null));

  /** What can be done about two mods' conflict, in the page of mod `name`. */
  function pairButtons({ winner, loser, contests }: Pair, name: string) {
    // (the mod list and rules decide nothing about these)
    if ([winner, loser].some((n) => n === OUTPUT || gameMods.has(n))) return [];
    const [rule] = contests.flatMap((c) => (c.decided?.by === 'rule' ? [c.decided.rule] : []));
    const again = turned && conflictsReading ? 'Reading the conflicts again' : undefined;
    const locked = isRunning && current ? `${current.game.name} is running` : again;
    return [
      ...(contests.some(byOrder)
        ? [
            {
              label: 'Let the Other Win',
              title: locked ?? `Move '${loser}' below '${winner}' in the mod list`,
              disabled: !!locked,
              run: () => {
                turned = true;
                void modActions.moveBelow(loser, winner).then(() => sayPlace(loser));
              },
            },
          ]
        : []),
      ...(rule
        ? [{ label: 'Change Rule...', title: ruleInWords(rule), disabled: false, run: () => askRule(rule, rule) }]
        : []),
      ...(contests.some((c) => !c.merged && c.decided?.by !== 'rule')
        ? [
            {
              label: 'Always Win Over...',
              title: `Let '${name}' win wherever the two are in the list`,
              disabled: false,
              run: () => askRule({ winner: name, loser: winner === name ? loser : winner }),
            },
          ]
        : []),
    ];
  }
  /** A move is told to a screen reader where the mod list, which tells it, isn't the open tab. */
  function sayPlace(name: string) {
    const at = current?.entries.filter((e) => !e.isSeparator).findIndex((e) => e.name === name) ?? -1;
    if (!listShown && at >= 0) say(`${name} moved to ${at + 1}`);
  }
  /** Undo and Redo in the Mod view are the mod list's, but for a text box. */
  function modViewKey(e: KeyboardEvent) {
    const press = pressOf(e);
    if (e.defaultPrevented || !press) return;
    if (sideParts.maximized && partOf('mod') === 'secondary') {
      if (press === 'escape') return (e.preventDefault(), void leaveLarge());
      if (press === 'alt+up' || press === 'alt+down') return (e.preventDefault(), stepMod(press === 'alt+up' ? -1 : 1));
    }
    if (!['ctrl+z', 'ctrl+y', 'ctrl+shift+z', 'f2'].includes(press)) return;
    if (e.target instanceof HTMLTextAreaElement || e.target instanceof HTMLInputElement) return;
    e.preventDefault();
    if (press === 'f2') return void (modCard.mod && renameBeside(modCard.mod));
    const redo = press !== 'ctrl+z';
    if (modActions.canUndo(redo)) void modActions.undo(redo);
  }

  // (each mod's view is built anew: the keyboard stays in it, on the same part, when its mod changes from within)
  $effect.pre(() => {
    void [modCard.place, modCard.mod === undefined]; // (or is gone)
    if (!document.activeElement?.closest('.mod-view')) return;
    void tick().then(() => {
      if (!nothingFocused()) return;
      const parts = document.querySelectorAll<HTMLElement>(
        '.mod-view :is(.content textarea, .content [role="tree"], .navbar .checked)',
      );
      const part = [...parts].filter((e) => e.checkVisibility()).at(-1);
      if (part) part.focus({ preventScroll: true });
      else focusContent();
    });
  });

  // --- The Conflicts tab (#89, lib/conflicttab.ts)
  const conflictTabs = new ConflictTabs();
  /** The tab whose document Save, Revert and Undo are for: a Conflicts tab changes the mod list it shows, a comparison
   *  its right one. */
  const documentTab = () => (conflictTabs.tabs[activeTab] || pairOf(activeTab) ? profileTab : activeTab);

  // --- Comparing two profiles (#166): lib/workbench/comparetabs.svelte.ts
  const compareTabs = new CompareTabs({
    readView: (game, profile) => invoke<GameView>('game_view', { game, profile }),
    readPlugins: async (game, profile) =>
      (await invoke<PluginsList | null>('plugin_files', { game, profile }))?.plugins ?? null,
  });
  /** Its buttons beside the tabs, in the diff editor's order. */
  const COMPARE_ACTIONS = ['previous-change', 'next-change', 'swap-compared', 'collapse-unchanged', 'compare-one-list'];
  const comparePages = $state<Record<number, ReturnType<typeof ComparePage>>>({});
  const comparePage = $derived<ReturnType<typeof ComparePage> | undefined>(comparePages[groups.active.id]);
  let compareState = $state<CompareState>({ 'one-list': false, unchanged: false });
  /** The two profiles the open tab compares. */
  const compared = $derived(pairOf(activeTab));
  const comparison = $derived(compared && valueOf(compareTabs.read[activeTab] ?? READING));
  // (`views` is new with every change to a profile of the shown game: so is what the tab shows)
  $effect(() => {
    // (in every group: one beside the active group shows its comparison as well)
    const shown = new Set([groups.active, ...groups.others].map((g) => g.shown).filter((tab) => pairOf(tab)));
    void views;
    if (!loading) untrack(() => shown.forEach((tab) => void compareTabs.load(tab)));
  });
  /** The comparison just opened: it takes the keyboard once both profiles are read. */
  let compareOpened = $state<string | null>(null);
  function openCompare(pair: ComparedPair) {
    openTab(compareTabs.tab(pair, games));
    compareOpened = compareTabId(pair);
  }
  $effect(() => {
    if (!compareOpened || (compareOpened === activeTab && !comparison)) return;
    const shows = compareOpened === activeTab;
    compareOpened = null;
    if (shows) void tick().then(() => focusContent());
  });
  /** Swap Left and Right Side: in the same tab, unless the two are open that way round already. */
  function swapCompared() {
    if (!compared) return;
    const [from, swapped] = [activeTab, { ...compared, left: compared.right, right: compared.left }];
    const to = compareTabId(swapped);
    if (groups.active.has(to)) return void (groups.active.shown = to);
    renameTabs(
      (id) => (id === from ? to : id),
      (id) => (id === to ? compareTabs.tab(swapped, games) : {}),
    );
  }
  /** Compare Profiles...: the left one (the open one is offered first), then the right one. */
  function pickCompared() {
    if (!current) return;
    const { game, profiles } = current;
    const pick = (placeholder: string, names: string[], then: (name: string) => void) => {
      quick = {
        placeholder,
        items: names.map((name) => ({
          ...{ id: name, label: name, icon: 'layers' },
          description: profiles.find((p) => p.name === name)?.main ? 'Main' : undefined,
        })),
        onpick: ({ id }) => then(id),
      };
    };
    const all = profiles.map((p) => p.name);
    const first = [game.profile, ...all.filter((name) => name !== game.profile)];
    pick('Select the profile for the left side', first, (left) =>
      pick(
        `Select the profile to compare '${left}' with`,
        all.filter((name) => name !== left),
        (right) => openCompare({ game: game.id, left, right }),
      ),
    );
  }
  /** Shows what a line of the comparison is about, in the profile of one side. */
  async function showCompared(line: Line, side: 'left' | 'right') {
    if (!compared) return;
    const { game } = compared;
    const profile = compared[side];
    const name = (line[side] ?? line.left ?? line.right)?.name;
    if (!name) return;
    const id = profileTabId(game, profile);
    openProfile(game, profile);
    if (!views[id]) await showView(viewOf(id), id);
    await tick();
    if (line.section === 'mods') return showInModList(name);
    if (line.section === 'rules') return openConflicts('rules');
    await plugins.load({ game, profile }, () => profileTab === id);
    void showPlugin(name);
  }
  /** Takes differences over into the right profile, all as one change. */
  async function takeCompared(lines: Line[]) {
    const taken = comparison && takeOver(comparison.lists, lines);
    if (!taken || !compared) return;
    await edit('take_over', { from: compared.left, taken }, { game: compared.game, profile: compared.right });
  }
  /** Undo and Redo in a comparison, which are its right list's; whether there is something to undo. */
  function undoCompared(redo: boolean): boolean {
    if (!compared || current?.game.id !== compared.game || current.game.profile !== compared.right) return false;
    const can = modActions.canUndo(redo);
    if (can) void modActions.undo(redo, { game: compared.game, profile: compared.right }, true);
    return can;
  }
  /** The menu of a comparison's lines. */
  function compareMenu(line: Line, picked: Line[]): MenuEntry[] {
    if (!compared) return [];
    const show = (['left', 'right'] as const).flatMap((side): MenuEntry[] =>
      // (a mod is in every list, if only off; a plugin or rule just where it shows)
      line[side] || line.section === 'mods'
        ? [{ label: `Show in '${compared[side]}'`, run: () => void showCompared(line, side) }]
        : [],
    );
    const differ = picked.filter((l) => l.differs);
    return [
      ...(differ.length
        ? [
            {
              label: takingSays(differ, compared.right),
              keybinding: 'Space',
              disabled: differ.every((l) => needsMod(l, differ)),
              run: () => void takeCompared(differ),
            },
            'separator' as const,
          ]
        : []),
      ...(picked.length === 1 && line.kind === 'pair' ? [...show, 'separator' as const] : []),
      {
        label: picked.length > 1 ? 'Copy Names' : 'Copy Name',
        keybinding: 'Ctrl+C',
        run: () => void copyText(picked.map((l) => l.label).join('\r\n')),
      },
    ];
  }

  /** Opens the shown game's Conflicts tab, with `search` typed in it. */
  function openConflicts(show: ConflictShow = 'all', search = '') {
    if (!current) return;
    const { game } = current;
    conflictTabs.shows[game.id] = show;
    conflictTabs.searches[game.id] = search;
    openTab(conflictTabs.tab(game));
    void tick().then(() => focusContent());
  }

  /** The menu of the tab's rows: a rule's, two mods' or a folder's of theirs, or a file's as in the Conflicts view. */
  function conflictPageMenu(row: ConflictPageRow, picked: ConflictPageRow[]): MenuEntry[] | null {
    const rules = picked.flatMap((r) => r.rule ?? []);
    if (rules.length === picked.length) {
      const target = targetOf(current);
      const names = [...new Set(rules.flatMap((r) => [r.winner, r.loser]))].filter(inList);
      return [
        ...(rules.length === 1
          ? [{ label: 'Change Rule...', keybinding: 'Enter', run: () => askRule(rules[0], rules[0]) }]
          : []),
        ...(names.length <= 3 ? names : []).flatMap((name) => showEntries(name, { named: true })),
        'separator',
        {
          label: rules.length > 1 ? 'Remove Rules' : 'Remove Rule',
          keybinding: 'Del',
          run: () => void removeRules(rules, target),
        },
      ];
    }
    // (a mod or folder and what is in it: each file once)
    const files = picked.flatMap((r) => (r.rule ? [] : (r.files?.() ?? [r])));
    const each = [...new Map(files.map((f) => [`${f.others?.[0]}|${f.mod}|${f.path}|${f.label}`, f])).values()];
    const { pair } = row;
    if (picked.length > 1) return conflictsMenu(each);
    if (!pair) return row.rule || !row.path ? null : conflictMenu(row);
    const { winner, loser, folder } = pair;
    const there = [winner, loser].some(gameMods.has); // (the mod list and rules don't decide there)
    const where = folder === undefined ? {} : { folder };
    const byList = each.some((f) => f.losesTo) && loser !== OUTPUT && winner !== OUTPUT && !there;
    const rule = (wins: string, over: string, label: string) => ({
      label,
      run: () => askRule({ winner: wins, loser: over, ...where }),
    });
    const entries: MenuEntry[] = [
      ...[winner, loser].filter(inList).flatMap((name) => showEntries(name, { named: true })),
      ...(byList
        ? [
            {
              label: `Move '${loser}' Below '${winner}'`,
              disabled: isRunning,
              run: () => void modActions.moveBelow(loser, winner),
            },
          ]
        : []),
      ...gameMods.moveEntries([winner, loser]),
      'separator',
      ...(winner !== OUTPUT && loser !== OUTPUT && !there && !each.every((f) => f.merged)
        ? [
            rule(loser, winner, `Let '${loser}' Always Win Here...`),
            rule(winner, loser, `Keep '${winner}' Winning Here...`),
            'separator' as const,
          ]
        : []),
      ...ignoreEntries(...each),
    ];
    return entries.at(-1) === 'separator' ? entries.slice(0, -1) : entries;
  }
  /** Whether mod `name` is in the shown mod list. */
  const inList = (name: string) =>
    gameMods.has(name) || !!current?.entries.some((e) => !e.isSeparator && e.name.toLowerCase() === name.toLowerCase());

  /** The mod a row of the Conflicts tab is about: the one named first, which wins. */
  const winnerOf = ({ rule, others, mod }: ConflictPageRow) =>
    [rule?.winner, others?.[0], mod].find((m) => m && inList(m));
  /** Enter or a double click in the tab: a rule is changed, a text file compared; else the mod that wins is shown (in the
   *  Mod view, the mod `beside` the one it shows). */
  function openConflictRow(row: ConflictPageRow, beside?: string) {
    const target = targetOf(current);
    const [winner] = row.others ?? [];
    if (row.rule) askRule(row.rule, row.rule);
    else if (target && row.path && row.onePath && ![row.mod, winner].includes(OUTPUT) && isTextFile(row.path))
      void fileTabs.compare(target, row.path, row.mod, winner);
    else {
      const name = beside === undefined ? winnerOf(row) : [winner, row.mod].find((m) => m !== beside && inList(m));
      const mod = name && modOf(name);
      if (mod && beside !== undefined) void modCard.show(mod);
      else if (name) void showMod(name);
    }
  }

  /** Keys in the tab: Delete removes the rules, the others are the Conflicts view's. */
  function conflictPageKey(e: KeyboardEvent, row: ConflictPageRow, picked: ConflictPageRow[]): boolean {
    const rules = picked.flatMap((r) => r.rule ?? []);
    if (pressOf(e) === 'delete' && rules.length) return (void removeRules(rules, targetOf(current)), true);
    // (a rule and the rules' heading are no file to reveal)
    return (
      (!!row.others || !!pressOf(e)?.startsWith('ctrl+')) &&
      conflictKey(
        e,
        row,
        picked.filter((r) => r.others && !r.rule),
      )
    );
  }

  // --- Conflict rules (#89, lib/rules.ts): which mod wins, whatever the list's order is
  /** The rule window's question, while it is open: the profile it is for stays the one it was asked in. */
  let ruleAsk = $state.raw<{ target: Target; start: Rule; instead: Rule | null } | null>(null);
  function askRule(start: Rule, instead: Rule | null = null) {
    const target = targetOf(current);
    if (target) ruleAsk = { target, start, instead };
  }
  const ruleFiles = (rule: Rule) =>
    invoke<RuleFile[]>('rule_files', { ...ruleAsk?.target, rule, instead: ruleAsk?.instead });
  /** The window closes, and what was answered in it is done to the profile it was opened for (null: nothing). */
  async function answerRule(rule: Rule | null | 'remove') {
    if (!ruleAsk) return;
    const { target, instead } = ruleAsk;
    ruleAsk = null;
    if (rule === 'remove') return void (instead && (await removeRules([instead], target)));
    if (rule && (await edit('set_rule', { rule, instead }, target)))
      offerUndo(`${ruleInWords(rule)} now, wherever they are in the list.`, target);
  }
  async function removeRules(rules: Rule[], target: Target | null) {
    if (!target || !(await edit('remove_rules', { rules }, target))) return;
    const [one] = rules;
    offerUndo(
      rules.length > 1 ? `${rules.length} rules are removed.` : `The rule ${ruleInWords(one)} is removed.`,
      target,
    );
  }
  /** Clear Rules...: all of the profile's go, after a question that says how many. */
  async function clearRules() {
    const target = targetOf(current);
    const rules = current?.rules ?? [];
    if (!target || !rules.length) return;
    const question = `Remove ${rules.length === 1 ? 'the conflict rule' : `all ${rules.length} conflict rules`} of '${target.profile}'?`;
    const detail = 'The mod list alone decides then. Undo brings them back until Stroma is closed.';
    if (await confirm(question, detail, 'Remove')) await removeRules(rules, target);
  }
  /** Import Rules from Another Profile...: which profile, then which of its rules. */
  async function importRules() {
    const target = targetOf(current);
    if (!target || !current) return;
    const others = current.profiles.filter((p) => p.name !== target.profile);
    if (!others.length) return notify('info', `${current.game.name} has no other profile to import rules from.`);
    quick = {
      title: 'Import Conflict Rules',
      placeholder: 'Select the profile to import from',
      items: others.map((p) => ({ id: p.name, label: p.name, icon: 'layers' })),
      onpick: ({ id }) => void pickRules(target, id),
    };
  }
  async function pickRules(target: Target, from: string) {
    const theirs = await call<Rule[]>('profile_rules', { game: target.game, profile: from });
    // (another profile shows meanwhile: what it has says nothing of this one)
    if (!theirs || !current || profileTab !== profileTabId(target.game, target.profile)) return;
    if (!theirs.length) return notify('info', `'${from}' has no conflict rules.`);
    const mods = current.entries.filter((e) => !e.isSeparator && !e.missing).map((e) => e.name);
    const items = rulePicks(theirs, current.rules ?? [], mods);
    if (!items.length) return notify('info', `'${target.profile}' has all rules of '${from}' already.`);
    const picked = await picks.many({
      title: `Import Conflict Rules from '${from}'`,
      rows: items,
      accept: (n) => (n ? `Import ${plural(n, 'Rule')}` : 'Import'),
    });
    const rules = items.filter((i) => picked?.includes(i.id)).map((i) => i.rule);
    if (rules.length && (await edit('add_rules', { rules }, target)))
      offerUndo(`${plural(rules.length, 'conflict rule')} imported from '${from}'.`, target);
  }
  /** Lets mod `name` always win over another: over the first of `over` unless it is changed in the window (`more`: for which
   *  files it opens), and the rules there are with the mod. */
  function ruleEntries(name: string, over: string[], more: Partial<Rule> = {}): MenuEntry[] {
    if (name === OUTPUT || gameMods.has(name)) return [];
    const losers = over.filter((other) => other !== OUTPUT && !gameMods.has(other));
    const own = (current?.rules ?? []).filter((r) => aboutMod(r, name));
    const change = own.map((rule) => ({
      label: `'${rule.winner}' over '${rule.loser}', ${ruleWhere(rule)}...`,
      run: () => askRule(rule, rule),
    }));
    const entries = [
      ...(losers.length
        ? [{ label: 'Always Win Over...', run: () => askRule({ winner: name, loser: losers[0], ...more }) }]
        : []),
      ...(change.length
        ? [
            {
              label: 'Conflict Rules',
              run: () => {},
              submenu: [...change, 'separator' as const, { label: 'Show All Rules', run: () => openConflicts() }],
            },
          ]
        : []),
    ];
    return entries.length ? [...entries, 'separator'] : [];
  }

  /** Ignore Conflict (#84), ticked on one that is: that file between this mod and the row's others isn't shown any
   *  more, here or in the mod list's flags. The game gets the same mod's copy as before. */
  function ignoreEntries(...rows: ConflictRow[]): MenuEntry[] {
    const found = rows.flatMap(({ mod, conflict }) => (conflict ? [{ mod, ...conflict }] : []));
    if (!found.length) return [];
    const ignored = found.every((c) => c.ignored);
    const conflicts = found
      .filter((c) => c.ignored === ignored)
      .map(({ mod, file, others }) => ({ name: mod, file, others }));
    const run = () => void edit('ignore_conflicts', { conflicts, ignore: !ignored });
    return [{ label: found.length > 1 ? 'Ignore Conflicts' : 'Ignore Conflict', checked: ignored, run }, 'separator'];
  }

  /** Rows of a mod's page in Explorer: its files, or its conflicts. */
  function revealInWindow(area: Pick<typeof modCard.area, 'reveal'>, rows: (FileRow | ConflictRow)[]) {
    const files = rows.flatMap((r) => ('file' in r ? [r.file.path] : []));
    if (files.length) area.reveal(files);
    else revealConflicts(rows.filter((r): r is ConflictRow => !('file' in r)));
  }
  /** Whether there is something of a Conflicts row in Explorer. */
  const hasPlace = (row: ConflictRow) => !!row.path || row.mod !== OUTPUT;
  /** Conflicts rows in Explorer: a file as its mod has it (the part it comes from), else the mod's folder. */
  function revealConflicts(rows: ConflictRow[]) {
    if (!current) return;
    const { id: game, profile } = current.game;
    const there = rows.filter((r) => gameMods.has(r.mod)).map((r) => r.mod);
    if (there.length) gameMods.reveal(there);
    const files = rows
      .filter((r) => hasPlace(r) && !gameMods.has(r.mod))
      .map(({ mod, path }) => ({ name: mod, path: path || null }));
    if (files.length) void call('reveal_conflicts', { game, profile, files });
  }

  /** Keys on a Conflicts row, the Explorer's: Shift+Alt+R reveals it. */
  function conflictKey(e: KeyboardEvent, row: ConflictRow, picked: ConflictRow[] = [row]): boolean {
    const press = pressOf(e);
    if (press === 'ctrl+z' || press === 'ctrl+y' || press === 'ctrl+shift+z') {
      const redo = press !== 'ctrl+z';
      if (modActions.canUndo(redo)) void modActions.undo(redo);
    } else if (press === 'shift+alt+r') revealConflicts(picked);
    else return false;
    return true;
  }

  // (the game's list of its own paths arrived (#62): the Conflicts view names the packed files it only counted)
  $effect(() =>
    unlisten(
      listen('packed-names', () => {
        if (current) void loadConflicts(current.game.id, current.game.profile);
      }),
    ),
  );

  interface ConflictsFound {
    mods: ModConflicts[];
    unread: string[];
    unfit: Misfits | null;
    outdated: Outdated[];
    scripts: ScriptOfSeveral | null;
  }
  /** They are read (again), and the user turned a conflict round (Let the Other Win): until then the old winner shows. */
  let conflictsReading = $state(false);
  let turned = $state(false);
  let conflictsLoading: Promise<void> = Promise.resolve();
  const loadConflicts = (game: string, profile: string) => (conflictsLoading = readConflicts(game, profile));
  /** How often each profile's were asked for: only the last answer counts. */
  const conflictsAsked: Record<string, number> = {};
  /** Answers once no edit is at work and the conflicts are those of the list as it is. */
  async function conflictsEnded() {
    for (let last; last !== conflictsLoading;) {
      await edits();
      await tick();
      await (last = conflictsLoading);
    }
  }
  /** Keeps what was found in the profile whose tab is `of`, beside that of the other profiles that show. */
  function takeConflicts(of: string, found: FoundConflicts) {
    const shown = new Set(groups.all.map((g) => g.list.id));
    const others = Object.entries(foundConflicts).filter(([id]) => shown.has(id));
    foundConflicts = { ...Object.fromEntries(others), [of]: found };
  }
  async function readConflicts(game: string, profile: string) {
    const of = profileTabId(game, profile);
    const asked = (conflictsAsked[of] = (conflictsAsked[of] ?? 0) + 1);
    if (of === profileTab) conflictsReading = true;
    // (the same profile's stay until the answer; those of profiles that no longer show go)
    const before = foundConflicts[of];
    takeConflicts(
      of,
      before && before.read.state !== 'failed' ? before : { ...(before ?? NOT_FOUND_YET), read: READING },
    );
    const uninstalled = games.find((g) => g.id === game && !g.install);
    if (uninstalled) {
      if (of === profileTab) conflictsReading = false;
      return takeConflicts(of, { ...foundConflicts[of], read: notInstalled(uninstalled) });
    }
    const found = await load(
      `conflicts of ${game}`,
      () => invoke<ConflictsFound>('conflicts', { game, profile }),
      () => void loadConflicts(game, profile),
    );
    if (asked !== conflictsAsked[of]) return;
    if (of === profileTab) conflictsReading = turned = false;
    if (found.state === 'there') {
      const { mods, unread, unfit, outdated, scripts } = found.value;
      const why = unread.length > 1 ? `${unread[0]} (and ${unread.length - 1} more, in the log)` : unread[0];
      const retry = () => void loadConflicts(game, profile);
      const read = { state: 'there' as const, value: mods, missing: why ? { why, retry } : undefined };
      takeConflicts(of, { read, misfits: unfit, outdated, scripts });
    } else takeConflicts(of, { ...foundConflicts[of], read: found });
    if (of !== profileTab) return;
    checkRules(of);
    explainScripts({ game, profile });
  }

  /** A script that several mods of the shown profile change, and the game gets as one (#169). */
  const scriptOfSeveral = $derived(list.scripts);
  /** Its walkthrough shows. */
  let scriptsExplained = $state(false);
  /** Says once per game that such mods go together. */
  function explainScripts(target: Target) {
    const game = games.find((g) => g.id === target.game);
    if (!game || !scriptOfSeveral || welcome.shown || explained.includes(scriptsOnce(game))) return;
    explained = [...explained, scriptsOnce(game)];
    const loser = contradicted(scriptOfSeveral, allConflicts);
    const show = async (then: () => void) => {
      await openProfile(target.game, target.profile);
      await conflictsEnded();
      if (here?.game.id === target.game) then();
    };
    notify(
      'info',
      togetherInWords(scriptOfSeveral),
      '',
      togetherActions(
        () => void show(() => (scriptsExplained = true)),
        loser === undefined ? undefined : () => void show(() => void showConflicts(loser)),
      ),
      scriptOfSeveral.mods,
    );
  }

  /** The rules as they last stood, in the profile whose tab is `of`. */
  let rulesStood: { of: string; states: RuleState[] } | null = null;
  /** The mods the user just moved, in the profile whose tab is `of`. */
  let justMoved: { of: string; names: string[] } | null = null;
  /** The notification about rules that shows (each has an id of its own: its time to hide starts anew). */
  let ruleNotice = '';
  /** The rules it says stopped working; none: it is about a move, and goes with the next change. */
  let noticeAbout: RuleState[] = [];
  /** Says what became of the rules with a change (#89): those that stopped working because a mod or its files are gone, and
   *  those that hold against a move in the list, which would look as if it did nothing. */
  function checkRules(of: string) {
    const all = valueOf(conflictsRead);
    if (!all || !current || profileTabId(current.game.id, current.game.profile) !== of) return;
    const before = rulesStood?.of === of ? rulesStood : null;
    const states = ruleStates(current.rules ?? [], all, current.entries);
    rulesStood = { of, states };
    const moved = justMoved?.of === of ? justMoved.names : [];
    justMoved = null;
    if (!before) return;
    // (what it says has to be true still)
    const stillLost = (one: RuleState) => states.some((s) => s.lost && ruleKey(s.rule) === ruleKey(one.rule));
    if (!noticeAbout.every(stillLost) || !noticeAbout.length) notifications.clear(ruleNotice);
    const lost = rulesLost(before.states, states);
    const against = lost.length ? [] : rulesAgainst(states, moved);
    if (!lost.length && !against.length) return;
    notifications.clear(ruleNotice);
    noticeAbout = lost;
    ruleNotice = `ui-${++noticeCount}`;
    notifications.add({
      id: ruleNotice,
      severity: lost.length ? 'warning' : 'info',
      message: lost.length ? lostInWords(lost) : againstInWords(against),
      suggestion: '',
      actions: [
        lost.length
          ? { label: 'Show Rules', run: () => openConflicts('check') }
          : { label: 'Show Rules', run: () => openConflicts('all', against.length > 1 ? '' : against[0].rule.winner) },
      ],
    });
  }

  // --- The Plugins view (Skyrim's .esp): lib/workbench/plugins.svelte.ts
  const plugins: Plugins = new Plugins({
    call,
    notify,
    get current() {
      return current;
    },
    ask: (request) => (quick = request),
    edit: (command, args) => edit(command, args),
    get locked() {
      return isRunning ? `${current?.game.name} is running` : undefined;
    },
    showMod,
    showEntries: (name, key) => showEntries(name, { key }),
    copyText: (text) => void copyText(text),
    isMod: (name) => name !== OUTPUT,
    messagesOf: (name) => (loot.byPlugin[name] ? () => showLootMessages(name) : undefined),
    pressOf,
    undo: (redo) => modActions.canUndo(redo) && void modActions.undo(redo),
  });
  /** Plugin `name` in the Plugins view. */
  const showPlugin = (name: string) => showGameSide('plugins', () => plugins.view?.reveal(name));
  /** The mod list's "Show Plugins": the first of the mod's in the Plugins view. */
  async function showPlugins(name: string) {
    const first = plugins.ofMod(name)[0];
    await showGameSide('plugins', () => first && plugins.view?.reveal(first.name));
  }

  // --- LOOT's messages on them (#116): lib/workbench/lootmessages.svelte.ts
  const loot = new LootArea();
  $effect(() => {
    const list = plugins.list;
    if (!list?.advised || !(viewShowing('plugins') || loot.tabs[activeTab])) return;
    untrack(() => {
      const of = targetOf(current);
      if (of) void loot.load(of, list);
    });
  });
  // (their tab in a group beside, of another game than the window's)
  $effect(() => {
    if (loading) return;
    for (const group of groups.others) {
      const view = loot.tabs[group.shown] && views[group.list.id];
      if (!view || view.game.id !== loot.tabs[group.shown] || view.game.id === current?.game.id) continue;
      const of = { game: view.game.id, profile: view.game.profile };
      untrack(() => void loot.loadBeside(of, view));
    }
  });
  /** Opens LOOT's messages on the shown profile's plugins, at `plugin`. */
  function showLootMessages(plugin: string | null = null) {
    if (!here) return;
    loot.to = plugin;
    openTab(loot.tab(here.game));
    void tick().then(() => focusContent());
  }
  async function checkLoot() {
    const of = targetOf(current);
    if (!of || !plugins.list || loot.checking) return;
    const before = loot.advice?.since;
    await loot.load(of, plugins.list, true);
    // (a failed one says so in the tab)
    if (loot.advice && !loot.advice.failed && loot.advice.since === before)
      notify('info', "LOOT's list is the newest there is.");
  }
  function openLootLink(to: LootLink) {
    if (to.to === 'plugin') void showPlugin(to.name);
    else if (to.to === 'mod') void showMod(to.name);
    else void checkLoot();
  }

  // --- The Tools view (#65, #56): lib/workbench/tools.svelte.ts
  const tools: Tools = new Tools({
    call,
    notify,
    get current() {
      return current;
    },
    ask: (request) => (quick = request),
    edit,
    get runs() {
      return runs;
    },
    launchGame: (game) => void launchGame(game),
    showOutput: () => void openView('output'),
    get openModName(): string | null {
      return modCard.name ?? null;
    },
    showTools: () => void showGameSide('tools'),
  });
  $effect(() => {
    if (!contextMenu.open) tools.choicesOpen = false;
  });

  // --- The Collections view (#64): lib/workbench/collections.svelte.ts; its effects stay here.
  const collections: Collections = new Collections({
    call,
    notify,
    signInFor: (reason) => nexus.signInFor(reason),
    get current() {
      return current;
    },
    ask: (request) => (quick = request),
    get games() {
      return games;
    },
    get account() {
      return nexus.account;
    },
    get downloads(): Downloads {
      return downloads;
    },
    openTab: (tab) => openTab(tab),
    openProfile: (game, profile) => openProfile(game, profile),
    edit: (command, args, target) => edit(command, args, target),
    createProfile: async (name) => (await profileChange('create_profile', { name }))?.game.profile ?? null,
    isLocked: listLock.isLocked,
    duplicate: duplicateProfile,
    operations,
    installMods: (files, options) => installing.install(files, options),
    getFile: (modId, fileId, options) => downloads.getFile(modId, fileId, options),
    tellLeft: (of, message, first) => {
      const id = `left:${of}`;
      if (!message) notifications.clear(id);
      else if (!first) notifications.update(id, { message });
      else {
        notifications.clear(id);
        const suggestion =
          "Nexus Mods asks free accounts to download each file from its page: the collection's Mods tab has a " +
          'Download button for each. Mod Manager Download installs it here, turned on and in its place.';
        notifications.add({ id, message, suggestion, severity: 'info' });
      }
    },
    showAgain: async (target) => {
      const view = await call<GameView>('game_view', { ...target });
      if (view) await takeProfiles(view);
    },
    cleanUpUnusedMods: (outdated, target) => modActions.cleanUpUnused(outdated, target),
  });

  const showCollections = () => showSide('collections');
  // (the records read each time the view shows, or shows another game)
  $effect(() => {
    const game = current?.game.id;
    if (sideView === 'collections' && game) untrack(() => void collections.loadInstalled());
  });
  // (an opened collection newer than the profile's revision: that revision's mods read, to show what changes)
  $effect(() => {
    const open = collections.tabs[activeTab];
    void collections.record(open?.game ?? '', open?.details?.slug ?? '');
    untrack(() => void collections.readOld(open));
  });

  // --- The Nexus Mods tab (#87): lib/workbench/browse.svelte.ts
  const browse: NexusBrowse = new NexusBrowse({
    call,
    notify,
    get current() {
      return current;
    },
    ask: (request) => (quick = request),
    get downloads(): Downloads {
      return downloads;
    },
    get nexusDomain() {
      return nexusDomain;
    },
    openTab: (tab, preview) => openTab(tab, preview),
    showDetails: (row, passing) => (showGameTab(), void showDownload(row, passing)),
    get detailsShown() {
      return viewShowing('mod');
    },
    showMod,
    get adult() {
      return nexus.adult;
    },
    readAdult: () => nexus.readAdult(),
    get signedIn() {
      return !!nexus.account?.account;
    },
    get accountKnown() {
      return nexus.who !== undefined;
    },
    signIn: () => void nexus.signIn(),
  });
  /** Choose Its Page... of a mod (lib/workbench/nexuspage.ts). */
  const pageHost: NexusPageHost = {
    call,
    notify,
    get current() {
      return current;
    },
    ask: (request) => (quick = request),
    get nexusDomain() {
      return nexusDomain;
    },
    get adultShown() {
      return nexus.adult.shown;
    },
    lists: browse.lists,
    filesOf: async (id) => {
      await downloads.readFiles(id);
      return valueOf(downloads.filesOf(id));
    },
    edit: (command, args, target) => edit(command, args, target),
    changed: (game) => downloads.changed(game),
  };
  $effect(() => unlisten(listen<HistoryStep>('nexus-history', (e) => browse.step(e.payload))));
  /** Opens `game`'s Nexus Mods tab, in its `profile` (the open one's when it is the open game). */
  async function browseNexus(game: string, profile: string) {
    if (here?.game.id !== game) {
      openProfile(game, profile);
      await tick();
    }
    await browse.open();
  }
  /** "Browse Nexus Mods" and "Open Game Settings (TOML)", in a game's menus (its tab's, Home's). */
  const browseEntry = (game: Game, profile: string): MenuEntry => ({
    label: 'Browse Nexus Mods',
    keybinding: game.id === here?.game.id ? keyOf('browse-nexus') : undefined,
    disabled: !game.nexusDomain,
    run: () => void browseNexus(game.id, profile),
  });
  const gameSettingsEntry = (game: Game): MenuEntry => ({
    label: 'Open Game Settings (TOML)',
    run: () => fileTabs.game(game),
  });
  /** A card's menu: its details, the Downloads area's entries for it, and hiding it from the tab. */
  function cardMenu(game: string, card: BrowseCard): MenuEntry[] {
    const hidden = browse.choice(game).hidden.includes(card.modId);
    return [
      { label: 'Details', run: () => browse.details(card) },
      'separator',
      ...downloads.menu(browse.row(card)),
      'separator',
      {
        label: hidden ? 'Show in Browser' : 'Hide from Browser',
        run: () => browse.setHidden(game, card.modId, !hidden),
      },
    ];
  }

  const showTools = () => showSide('tools');

  /** Reads the games and the shown profile's view again; the others are read when they show next. A game gone
   *  closes its tabs; with the shown one gone, the first game shows. */
  async function refresh() {
    updateChecked = new Set();
    const list = await call<Game[]>('games');
    if (list) games = list;
    const there = (id: string) => games.some((g) => g.id === profileOf(id)?.game);
    for (const t of groups.tabs) if (profileOf(t.id) && !there(t.id)) closeTab(t.id);
    const shown = there(profileTab) ? profileTab : '';
    const shows = new Set([shown, ...besideLists]);
    views = Object.fromEntries(Object.entries(views).filter(([id]) => shows.has(id) && there(id)));
    if (shown) await showView(viewOf(shown), shown);
    else if (games.length) await showView(call<GameView>('game_view', { game: games[0].id }), '');
    else {
      viewsAsked++;
      profileTab = '';
    }
    void readBeside((id) => profileOf(id)?.game !== profileOf(profileTab)?.game);
    loading = false;
  }

  /** Said once, as the first page opens for a free account. */
  function pageOpened() {
    if (explained.includes('nexus-page')) return;
    explained = [...explained, 'nexus-page'];
    notify(
      'info',
      "Press 'Mod Manager Download' on the page that opened: the file comes to Stroma by itself.",
      'Nexus Mods lets only Premium accounts download without the page.',
    );
  }

  /** Refresh: the games and the open profile, and what the open view reads for itself. */
  async function refreshAll() {
    await refresh();
    if (!sideParts.sidebar) return;
    if (sideShown === 'downloads') await downloads.load(true);
    if (sideShown === 'saves') await loadSaves();
  }

  /** What shows of the disk read again, without a sign of it: the window has the focus again, or a game or a tool ended
   *  (explorerService.ts:161-197 "Refresh explorer when window gets focus"). The views follow the profile's. */
  let readingAgain = false;
  async function readAgain() {
    const shown = profileOf(profileTab);
    if (loading || !current || !shown || readingAgain) return;
    readingAgain = true;
    try {
      const asked = viewsAsked;
      const view = await invoke<GameView>('game_view', shown).catch((e) => (log.warn(`read again: ${e}`), null));
      // (closing a question gives the window the focus too: what its answer does shows its own, newer view)
      if (asked === viewsAsked) await showView(Promise.resolve(view));
      await downloads.readAgain();
    } finally {
      readingAgain = false;
    }
  }
  $effect(() => {
    // (not beside a game: the disk is its own then, and it is read as the game ends)
    const back = () => {
      void modCard.area.lookAtClipboard();
      if (!isRunning) void readAgain();
    };
    window.addEventListener('focus', back);
    return () => window.removeEventListener('focus', back);
  });

  // --- Installing mods (#5) and the questions archives wait for: lib/workbench/installing.svelte.ts
  const installing: Installing = new Installing({
    call,
    core,
    operations,
    showInstalled,
    showSaves: async ({ game, profile }) => {
      await openProfile(game, profile);
      await showGameSide('saves');
    },
    newMods: (names) => void modList?.showNew(names),
    notify,
    get current() {
      return current;
    },
    ask: (request) => (quick = request),
    get downloads(): Downloads {
      return downloads;
    },
    get running() {
      return isRunning;
    },
    takeView: (view) => takeView(view),
    keepProfileTab: (target) => groups.keep(profileTabId(target.game, target.profile)),
    get needed(): NeededMods {
      return needed;
    },
    get tools(): Tools {
      return tools;
    },
    showTools: () => void showGameSide('tools'),
    installed: (target) => collections.settle(target),
    lock: listLock,
    refresh: () => refresh(),
    edit: (command, args, target) => edit(command, args, target),
  });

  // --- Downloads (#10), their Nexus pages, and the account's tracked (#47) and endorsed mods:
  // lib/workbench/downloads.svelte.ts
  const downloads: Downloads = new Downloads({
    call,
    edit: (command, args, target) => edit(command, args, target),
    notify,
    signInFor: (reason) => nexus.signInFor(reason),
    get current() {
      return current;
    },
    ask: (request) => (quick = request),
    pagesRead: (game, changed) => {
      if (changed && current?.game.id === game)
        void showView(call<GameView>('game_view', { game, profile: current.game.profile }));
      // (the mods named after their files are offered their pages' names once per game)
      if (pageNamesOffered.includes(game)) return;
      pageNamesOffered = [...pageNamesOffered, game];
      void modActions.renameToPages(true).then((settled) => {
        if (!settled) pageNamesOffered = pageNamesOffered.filter((g) => g !== game);
      });
    },
    get premium() {
      return !!nexus.account?.account?.premium;
    },
    get adult() {
      return nexus.adult;
    },
    get nexusDomain() {
      return nexusDomain;
    },
    get installing(): Installing {
      return installing;
    },
    get needed(): NeededMods {
      return needed;
    },
    operations,
    updateEntries: (mods) => modActions.updateEntries(mods),
    showEntries,
    showInstalled,
    showUpdates: () => void showGameSide('downloads'),
    cardName: (game, modId) => browse.cardName(game, modId),
    moveTo: (names, place) => modActions.moveTo(names, place),
    get locked() {
      return listLocked;
    },
    pageOpened,
  });

  /** What a mod needs, asked before it is installed: lib/workbench/needed.ts */
  const needed: NeededMods = new NeededMods({
    call,
    notify,
    get current() {
      return current;
    },
    ask: (request) => (quick = request),
    operations,
    get premium() {
      return !!nexus.account?.account?.premium;
    },
    edit: (command, args, target) => edit(command, args, target),
    getFile: (modId, fileId, options) => downloads.getFile(modId, fileId, options),
    whichFile: (title, files) => downloads.whichFile(title, files, true),
  });

  /** What a mod that doesn't fit the game's version is put right with (a launch's question): lib/workbench/misfits.ts */
  const misfitsHost: MisfitsHost = {
    call,
    checkFiles: (id) => {
      const game = games.find((g) => g.id === id);
      if (game) void checkGameFiles(game);
    },
    signInFor: (reason) => nexus.signInFor(reason),
    get premium() {
      return !!nexus.account?.account?.premium;
    },
    edit: (command, args, target) => edit(command, args, target),
    // (also of a game that isn't open: Home starts it too)
    placeOf: (target) => {
      const game = games.find((g) => g.id === target.game);
      return game?.nexusDomain ? { game, target, domain: game.nexusDomain } : null;
    },
    getFile: (modId, fileId, options) => downloads.getFile(modId, fileId, options),
  };

  // --- The games on Nexus Mods: a plugin names its game; the others are looked up once and kept (core: nexus/games.rs)
  /** The shown game's name on Nexus Mods (null: not there, or not known yet). From the games' list, which learns it
   *  first. */
  const nexusDomain = $derived(games.find((g) => g.id === current?.game.id)?.nexusDomain ?? null);
  /** The games asked about this run. */
  const nexusSought = new Set<string>();
  async function findOnNexus(game: Game) {
    nexusSought.add(game.id);
    try {
      const domain = await invoke<string | null>('nexus_find_game', { game: game.id });
      if (!domain) return;
      games = games.map((g) => (g.id === game.id ? { ...g, nexusDomain: domain } : g));
      if (downloads.game === game.id && current?.game.id === game.id) void downloads.load();
    } catch (e) {
      log.warn(`${game.name} on Nexus Mods: ${e}`);
    }
  }
  $effect(() => {
    const unknown = games.filter((g) => !g.nexusDomain && !nexusSought.has(g.id));
    untrack(() => unknown.forEach((g) => void findOnNexus(g)));
  });

  // (adult content shows as the account signed in has it on Nexus Mods)
  $effect(() => {
    void nexus.who; // (not the account itself: it is replaced whenever it is read again)
    untrack(() => (void nexus.readAdult(), browse.accountChanged()));
  });

  // (the mod list's marks: read for the game shown once Nexus's name for it is known, and again when someone signs in
  // or out)
  let marksFor = '';
  $effect(() => {
    const who = nexus.who;
    const game = current?.game.id;
    const marks = `${who}|${game}|${nexusDomain}`;
    untrack(() => {
      if (!who) {
        downloads.signedOut();
        marksFor = '';
      } else if (game && marksFor !== marks) {
        marksFor = marks;
        void downloads.loadTracked(game, false);
        void downloads.loadEndorsed(game);
      }
    });
  });

  // (read when the view opens, and again for another game)
  $effect(() => {
    if (gameParts.sidebar && sideShown === 'downloads' && current && current.game.id !== downloads.game)
      void downloads.load();
  });
  // A game with mods from Nexus Mods has their updates read when it shows, for the mod list's flags and Auto Update, as
  // VS Code checks in the background (Nexus's files: no API requests spent).
  $effect(() => {
    const game = current?.game.id;
    const nexus = nexusDomain && current?.entries.some((e) => e.nexusId != null);
    if (game && nexus && game !== downloads.game) untrack(() => void downloads.load());
  });
  // Auto Update: a mod set to it updates once its update is found (each file once a run).
  $effect(() => {
    const found = downloads.updates;
    if (nexus.account?.account?.premium) untrack(() => downloads.autoUpdate(found));
  });

  // The installed mods changed (installed, deleted, renamed, updated, gone from the folder): what the downloads and the
  // tracked mods say of them is read again, so their rows and the open page follow the mod list.
  const installedMods = $derived(
    current &&
      JSON.stringify([
        current.game.id,
        ...current.entries.flatMap((e) => (e.isSeparator ? [] : [`${e.name}|${e.version ?? ''}`])).sort(),
      ]),
  );
  let installedSeen = '';
  $effect(() => {
    const now = installedMods;
    untrack(() => {
      const game = current?.game.id;
      const before = installedSeen;
      installedSeen = now ?? '';
      // (another game's are read as it shows)
      if (!game || !before || before === now || JSON.parse(before)[0] !== game) return;
      if (downloads.game === game) void downloads.load();
      else if (downloads.tracked) void downloads.loadTracked(game, false);
    });
  });

  /** The download whose page the Mod view shows. */
  const openDownload = $derived(modCard.page === undefined ? null : downloads.row(modCard.page));
  /** Its page on Nexus Mods. */
  const openPage = $derived(openDownload?.modId == null ? undefined : downloads.pages[openDownload.modId]);
  $effect(() => {
    // (installed while its page was open: the page goes on as the mod's, #144)
    const mod = openDownload && modActions.profileModOf(openDownload);
    if (mod) untrack(() => void pageInstalled(mod));
  });
  async function pageInstalled(mod: Entry) {
    const before = modCard.place;
    const held = !!document.activeElement?.closest('.mod-view');
    modCard.installed(mod);
    history.rename(before, modCard.place);
    await tick();
    // (the keyboard was on Install, which is gone)
    if (held && document.activeElement === document.body)
      document.querySelector<HTMLElement>('.mod-view .actions button:not(:disabled)')?.focus();
  }
  /** The page's Manage menu, while open (under its gear). */
  let pageMenu = $state<{ x: number; y: number; keyboard: boolean } | null>(null);
  // --- Nexus Mods' links and "Install with Stroma" on archives (#10, #36, #46): lib/workbench/links.svelte.ts
  const links: Links = new Links({
    get restores(): Restores {
      return restores;
    },
    call,
    notify,
    signInFor: (reason) => nexus.signInFor(reason),
    operations,
    get current() {
      return current;
    },
    ask: (request) => (quick = request),
    get games() {
      return games;
    },
    get downloads(): Downloads {
      return downloads;
    },
    get installing(): Installing {
      return installing;
    },
    get collections(): Collections {
      return collections;
    },
    launch: (game) => launchFromHome(game),
    addGame: (appId) => void addForLink(appId),
    takeBack: (message) =>
      notifications.all.filter((n) => n.message === message).forEach((n) => notifications.clear(n.id)),
    isDismissed: (notice) => settings['dismissed-notices'].includes(notice),
    takeLinks: () => void changeSetting('windows-nexus-links', true, true),
  });

  // --- The mod list's menu and its actions (#42): lib/workbench/modlist.svelte.ts
  const modActions: ModListActions = new ModListActions({
    async conflicts({ game, profile }) {
      await progress.during('Reading the conflicts', conflictsEnded());
      const found = foundConflicts[profileTabId(game, profile)];
      if (!found) return null;
      return games.some((g) => g.id === game && !g.install) ? [] : valueOf(found.read);
    },
    showRestore: () => current && restores.show(current.game),
    isOutdated: (mod) => list.outdated.some((o) => o.mod === mod),
    async dismissOutdated(name) {
      const target = targetOf(current);
      if (!target || !(await call<boolean>('dismiss_outdated', { ...target, name }))) return;
      const of = profileTabId(target.game, target.profile);
      const found = foundConflicts[of];
      if (found) takeConflicts(of, { ...found, outdated: found.outdated.filter((o) => o.mod !== name) });
    },
    call,
    notify,
    get current() {
      return current;
    },
    ask: (request) => (quick = request),
    get downloads(): Downloads {
      return downloads;
    },
    get installing(): Installing {
      return installing;
    },
    get gameMods(): GameMods {
      return gameMods;
    },
    get tools(): Tools {
      return tools;
    },
    get running() {
      return isRunning;
    },
    get premium() {
      return !!nexus.account?.account?.premium;
    },
    get nexusDomain() {
      return nexusDomain;
    },
    get modList() {
      return modList;
    },
    lock: listLock,
    edit: (command, args, target) => edit(command, args, target),
    offerUndo: (message, target) => offerUndo(message, target),
    command: (id) => menuEntry(command(id), bindings),
    foldEntries: () => foldEntries(),
    openMod: (mod, tab) => void openMod(mod, tab),
    openLarge: (mod) => void openLarge(mod),
    conflictEntries: (mod) => [
      ...(conflictCounts[mod.name] ? [{ label: 'Show Conflicts', run: () => void showConflicts(mod.name) }] : []),
      ...(plugins.ofMod(mod.name).length ? [{ label: 'Show Plugins', run: () => void showPlugins(mod.name) }] : []),
      ...ruleEntries(mod.name, rivalsOf(mod.name, allConflicts, OUTPUT)),
    ],
    logEntries: (mod) => {
      const game = current?.game.id;
      if (!game || !output.games.includes(game)) return [];
      const run = () => (output.showOf(game, mod.name), void openView('output', true));
      return [{ label: 'Show in Game Log', run }];
    },
    choosePage: (mod) => void choosePage(pageHost, mod),
    modUpdate: (name) => modUpdate(name),
    unsavedIn: (names) => names.flatMap((name) => (current ? fileTabs.unsavedIn(current.game.id, name) : [])),
    openRecord: (mod) => current && fileTabs.inMod(current.game.id, mod.name, 'Mod.toml', 'Mod.toml'),
  });

  // --- The mods in the game's own folder (#114): lib/workbench/gamemods.ts
  const gameMods: GameMods = new GameMods({
    call,
    core,
    notify,
    confirm: (message, detail, button) => confirm(message, detail, button),
    lock: listLock,
    get current() {
      return current;
    },
    get operations(): Operations {
      return operations;
    },
    get running() {
      return isRunning;
    },
    runs: (id) => (running.includes(id) ? (games.find((g) => g.id === id)?.name ?? 'The game') : undefined),
    told(message, action) {
      const id = 'game-mods';
      notifications.clear(id);
      notifications.add({ id, severity: 'info', message, suggestion: '', actions: action ? [action] : [] });
    },
    async took({ view, moved }, { game }, gone) {
      if (gone.length) followMods('delete_mods', { names: gone }, game);
      await takeView(view);
      if (moved.length && current?.game.id === game) await modList?.showNew(moved);
    },
    conflictEntries: (mod) =>
      conflictCounts[mod.name] ? [{ label: 'Show Conflicts', run: () => void showConflicts(mod.name) }] : [],
    foldEntries: () => foldEntries(),
    unsavedIn: (game, names) => names.flatMap((name) => fileTabs.unsavedIn(game, name)),
  });

  /** A big change to a profile's list has a way back in a notification, which goes with the list's next change. */
  const UNDO_NOTICE = 'undo';
  function offerUndo(message: string, target: Target) {
    notifications.clear(UNDO_NOTICE);
    notifications.add({
      id: UNDO_NOTICE,
      severity: 'info',
      message,
      suggestion: '',
      actions: [{ label: 'Undo', run: () => void modActions.undo(false, target) }],
    });
  }

  // --- Files dragged in from Windows (lib/drag.svelte.ts): into the mod list at a place, or anywhere over the window
  /** The game and profile archives go into. */
  const intoWhat = () => here && `${here.game.name} · ${here.game.profile}`;
  const takesFiles: DropPlace = {
    over(dragged) {
      if (dragged.kind !== 'mods' || !dragged.files) return null;
      return here && dragged.game === here.game.id
        ? { accept: true, sheet: `Install into ${intoWhat()}` }
        : { accept: false, says: noDrop };
    },
    drop: (dragged) => dragged.kind === 'mods' && dragged.put({ above: null, group: null }),
  };
  /** Why the files over the window can't be dropped. */
  let noDrop = $state('');
  /** What the sheet over the editor says (kept while it fades out). */
  let sheet = $state('');
  $effect(() => {
    if (drag.reaction?.sheet) sheet = drag.reaction.sheet;
  });
  $effect(() =>
    unlisten(
      getCurrentWebview().onDragDropEvent(({ payload }) => {
        if (payload.type === 'leave') return drag.end(false);
        if (payload.type === 'enter') {
          const { paths } = payload;
          const target = targetOf(here);
          noDrop = target ? 'Stroma installs .zip, .7z and .rar archives' : 'Open a game to install into';
          const game = target && paths.some(isArchive) ? target.game : '';
          const put = (place: ListPlace) =>
            void installing.install(paths, { target: target ?? undefined, place: place.above ? place : undefined });
          drag.enter({ kind: 'mods', files: paths, game, put }, '');
        }
        const { x, y } = payload.position.toLogical(window.devicePixelRatio);
        drag.move(x, y);
        if (payload.type === 'drop') drag.end(true);
      }),
    ),
  );

  /** What the status bar says while an edit takes a while (150 ms on: VS Code's "Deleting 3 files", fileActions.ts). */
  const TAKES_LONG: Record<string, (args: Record<string, unknown>) => string> = {
    delete_mods: (a) => `Deleting ${plural((a.names as string[]).length, 'mod')}`,
    rename_mod: (a) => `Renaming ${a.old}`,
    output_to_mod: (a) => `Moving ${plural((a.paths as string[]).length, 'file')} to ${a.name}`,
    take_tool_mod: (a) => `Copying what ${a.tool} made into ${a.name}`,
    delete_output: (a) => `Deleting ${plural((a.paths as string[]).length, 'file')}`,
    copy_saves: () => 'Copying saves',
    add_to_mod: (a) => `Copying ${plural((a.paths as string[]).length, 'file')} into ${a.name}`,
    save_action: (a) =>
      `${a.action === 'delete' ? 'Deleting' : 'Copying'} ${plural((a.files as unknown[]).length, 'file')}`,
    set_own_folders: () => "Copying the profile's folders",
    create_profile: (a) => `Creating ${a.name}`,
    delete_profile: (a) => `Deleting ${a.profile}`,
  };
  /** The edits sent so far. The core works on several at once: each waits for the one before it, so that none
   *  overtakes another. */
  let sent: Promise<unknown> = Promise.resolve();
  /** Answers once no edit is at work any more. */
  async function edits() {
    for (let last; last !== sent;) await (last = sent);
  }
  /** Whether Stroma may close: an edit at work is waited for (deleting mods, copying saves). One that takes long says
   *  so, with Close Anyway (VS Code's, when closing takes a while: its windows' before-shutdown notification). Not when
   *  one fails meanwhile: the window stays for its message. */
  async function editsEnded(): Promise<boolean> {
    const failedBefore = callsFailed;
    let anyway = false;
    const ended = edits().then(() => true);
    if (await Promise.race([ended, new Promise<boolean>((late) => setTimeout(() => late(false), CLOSES_LATE_MS))]))
      return callsFailed === failedBefore;
    const id = 'closing';
    await new Promise<void>((close) => {
      void ended.then(() => close());
      notifications.clear(id);
      notifications.add({
        id,
        severity: 'info',
        message: `Stroma closes once this is done: ${progress.doing || 'saving changes'}.`,
        suggestion: '',
        actions: [{ label: 'Close Anyway', run: () => ((anyway = true), close()) }],
      });
    });
    notifications.clear(id);
    return anyway || callsFailed === failedBefore;
  }
  /** How long closing waits without a word (VS Code's 1.7 s). */
  const CLOSES_LATE_MS = 1700;
  function inTurn<T = GameView>(command: string, args: Record<string, unknown>): Promise<T | null> {
    const answer = sent.then(() => call<T>(command, args));
    sent = answer;
    return TAKES_LONG[command] ? progress.during(TAKES_LONG[command](args), answer) : answer;
  }

  /** A change to `target`, the open profile unless given: the core saves it and answers with the new view (null: it
   *  couldn't, said already). */
  async function edit(command: string, args: Record<string, unknown>, target: Target | null = targetOf(current)) {
    if (!target) return null;
    const allowed = listLock.allows(command, args, target);
    if (allowed !== true && !(await allowed)) return null;
    const tab = profileTabId(target.game, target.profile);
    groups.keep(tab); // (an edit keeps a preview tab, as VS Code's first change to a previewed file)
    notifications.clear(UNDO_NOTICE);
    if (command === 'move_entries') {
      const entries = args.entries as { name: string; separator: boolean }[];
      justMoved = { of: tab, names: entries.filter((e) => !e.separator).map((e) => e.name) };
    }
    if (command === 'rename_mod') modCard.renaming = { old: String(args.old), now: String(args.new).trim() };
    const own = ownOutput(target); // (as it is now: the change may be this)
    const answer = inTurn(command, { ...target, ...args });
    if (tab === profileTab) await showView(answer, tab);
    const view = await answer;
    // (no tab has it open, none can show the dot: saved at once)
    if (view?.unsaved && !isOpen(tab)) void modLists.save([tab]);
    if (view && tab !== profileTab) await takeView(view);
    // (switched from another profile's tab: the switched one's own view has to know)
    if (view && command === 'set_own_folders')
      for (const other of Object.values(views)) if (other.game.id === target.game) other.profiles = view.profiles;
    if (view) followMods(command, args, target.game, own);
    // (some may be gone, or have moved, before the one that couldn't)
    else if (['delete_mods', 'delete_mod_files', 'paste_mod_files', 'add_to_mod'].includes(command)) {
      await refresh();
      modCard.area.readAgain();
      if (command !== 'delete_mods') await followMoved(command, args, target.game);
      else if (current?.game.id === target.game)
        followMods(command, { names: (args.names as string[]).filter((name) => !modOf(name)) }, target.game);
    }
    return view;
  }

  // --- Mods an earlier version of Stroma put where the game doesn't look (lib/workbench/putright.ts): asked once for each
  // game opened, while it isn't running
  const putRight = new PutRight({ core, notify, takeView, lock: listLock });
  $effect(() => {
    const target = targetOf(current);
    if (target && !isRunning) untrack(() => void putRight.look(target, current!.game.name));
  });

  // --- The mod lists as documents (lib/workbench/modlists.ts): a dot while there are changes, Save, the question at closing
  const modLists = new ModLists({
    get views() {
      return views;
    },
    change: (command, target) => edit(command, {}, target),
  });
  $effect(() => {
    void Object.values(views).map((v) => v.unsaved);
    void groups.tabs;
    untrack(() => {
      groups.change((tabs) => modLists.dotted(tabs));
    });
  });
  // (switched on, it saves what isn't yet: VS Code's Auto Save)
  const autoSaves = $derived(settings['auto-save-mod-lists']);
  $effect(() => {
    if (autoSaves) untrack(() => void modLists.save(Object.keys(views)));
  });

  /** The profile of `target` when it has a Game Output of its own (#147). */
  function ownOutput({ game, profile }: Target): string | undefined {
    const known = (views[profileTabId(game, profile)] ?? current)?.profiles.find((p) => p.name === profile);
    return known?.own.some((o) => o.kind === 'output' && o.on) ? profile : undefined;
  }

  /** The open files of a mod that was renamed go on under its new name; those of a deleted one close (asked before). `own`:
   *  the profile the change was for, when it had its own Game Output. */
  function followMods(command: string, args: Record<string, unknown>, game: string, own?: string) {
    if (command === 'rename_mod') {
      const [old, now] = [String(args.old), String(args.new).trim()];
      fileTabs.renameMod(game, old, now);
      modCard.rename(game, old, now);
      history.rename(`${game}|${old}`, `${game}|${now}`);
    }
    if (command === 'delete_mods')
      for (const name of args.names as string[]) {
        for (const id of fileTabs.ofMod(game, name)) closeTab(id);
        history.forget(`${game}|${name}`);
      }
    if (command === 'delete_mod_files')
      for (const path of args.paths as string[])
        for (const id of fileTabs.at(game, String(args.name), path)) closeTab(id);
    if (command === 'delete_output')
      for (const id of fileTabs.outputAt(game, args.paths as string[], own)) closeTab(id);
    if (command === 'output_to_mod') fileTabs.outputToMod(game, args.paths as string[], String(args.name), own);
    if (command === 'set_own_folders' && args.kind === 'output' && !args.on)
      for (const id of fileTabs.outputShared(game, String(args.name), args.off === 'merge')) closeTab(id);
    if (command === 'rename_mod_file' || command === 'paste_mod_files')
      for (const { old, now } of movesOf(command, args)) fileTabs.movePath(game, old, now);
  }

  /** After a command that did only some of its work: the open files of what did move, or go, follow ({@link followMods}). */
  async function followMoved(command: string, args: Record<string, unknown>, game: string) {
    const there = await call<FileView[]>('mod_files', { game, name: args.name });
    if (!there) return;
    const has = (path: string) => there.some((f) => shownPath(f.path).toLowerCase() === shownPath(path).toLowerCase());
    if (command === 'delete_mod_files')
      followMods(command, { ...args, paths: (args.paths as string[]).filter((path) => !has(path)) }, game);
    const { paths = [], ...files } = (args.files ?? {}) as { paths?: string[]; cut?: boolean };
    if (files.cut)
      followMods(
        command,
        { ...args, files: { ...files, paths: paths.filter((path) => has(pathIn(String(args.into), baseName(path)))) } },
        game,
      );
  }

  // Restart to Update: the new Stroma quit before taking over (handoff.rs), so this one stays and says so.
  const loadedAgain = (stopped: boolean) =>
    notify(
      'warning',
      "Stroma's window stopped working and was loaded again.",
      `Changes to files that weren't saved are lost.${stopped ? ' Work that was running was stopped, and downloads are paused.' : ''}`,
      { label: 'Show Output', run: () => void openView('output') },
    );
  $effect(() => unlisten(listen<string>('handoff-failed', (e) => notify('error', e.payload))));
  // A library's marker opened from Explorer while Stroma runs (core: commands::open_paths): its games show.
  $effect(() => unlisten(listen<string>('library-added', (e) => libraryAdded(e.payload))));
  // "Mod Manager Download" links and archives Stroma was started with, or handed by a second start (#10, #36): taken
  // once the games are read (the core keeps them until then).
  $effect(() => unlisten(listen('given', () => !loading && void links.takeGiven())));
  $effect(() => {
    if (!loading) untrack(() => void links.takeGiven());
  });
  // (a download for a game that wasn't here yet; not over the first start's card, which may be bringing its mods)
  $effect(() => {
    void games.map((g) => g.nexusDomain).join();
    if (!loading && !welcome.shown) untrack(() => void links.gamesChanged());
  });
  $effect(() => unlisten(listen<string>('open-failed', (e) => notify('error', e.payload))));
  // (what a game's mods need in Steam is known once they are ready, after the change that asked for it)
  $effect(() => unlisten(listen('games-changed', () => void reloadGames())));

  // At start: where Stroma.exe was put (notices, once until dismissed), and the games.
  onMount(() => {
    invoke<Notice[]>('library_notices')
      .then((found) => notifications.add(...found))
      .catch((e) => log.warn(`library notices: ${e}`));
    // (a game's move to another drive that a power cut or a crash ended: settled in the background, told once it is)
    void listen('moves-settled', tellCutMoves).then(tellCutMoves);
    // (what didn't fit in Settings.toml: its default is used meanwhile)
    invoke<string[]>('settings_problems')
      .then((found) => found.forEach(showSettingsProblem))
      .catch((e) => log.warn(`settings problems: ${e}`));
    // (the window shows once the workbench is as it was left: never half-built)
    Promise.all([call<[string, string][]>('moved_games').then(restoreUiState), refresh()])
      .finally(() => windowReady(loadedAgain))
      .then(welcomed)
      .then(settleOutside)
      .then(() => links.offerAtStart());
    // (Restart to Update: the Stroma taken over from has quit, its games are free: read them again, the active tab's
    // too when it was refused meanwhile)
    void listen('handed-over', async () => {
      await refresh();
      if (profileOf(activeTab) && !views[activeTab]) void showView(viewOf(activeTab), activeTab);
    });
  });

  /** What became of the moves that were cut short; the games are read again, as one may be elsewhere now. */
  async function tellCutMoves() {
    const moves = await call<CutMove[]>('cut_moves');
    if (!moves?.length) return;
    for (const move of moves) {
      const { name } = move;
      if (move.stands === 'arrived') await gameMoved(move.was, move.now);
      if (move.stands === 'before')
        notify('info', `Moving ${name} was interrupted. Nothing is lost: it's still in ${move.from}.`);
      else if (move.stands === 'both')
        notify(
          'warning',
          `Moving ${name} was interrupted, and you used it in the old place since. So it's in both libraries, ${move.from} and ${move.to}: remove the one you don't want in Storage.`,
        );
      else if (move.stands === 'left')
        notify('warning', `Moving ${name} was interrupted. Files of it that nothing uses are left in ${move.at}.`);
      else if (move.stands === 'waits')
        notify('warning', `Moving ${name} was interrupted: ${move.why.replace(/\.+$/, '')}.`);
      else if (move.left)
        notify(
          'warning',
          `Moving ${name} was interrupted. All of it is in ${move.to} now, but something of its old folder is still there: ${move.left.replace(/\.+$/, '')}.`,
        );
      else
        notify('info', `Moving ${name} was interrupted. All of it is in ${move.to} now, and its old folder is gone.`);
    }
    await refresh();
    // (its tab may have been refused while the move was settled)
    if (profileOf(activeTab) && !views[activeTab]) void showView(viewOf(activeTab), activeTab);
  }

  /** Mods Outside Stroma (#75) is on for a game that is added, without a question (#125): its mods play from wherever it
   *  is started. One whose anti-cheat may ban for mods stays off, and says so. What the user turned off stays off. */
  async function settleOutside() {
    const unsettled = games.filter((g) => settlesOutside(g) && g.install);
    if (!unsettled.length) return;
    const known = await call<Candidate[]>('game_candidates');
    if (!known) return; // (not known whether one may ban: at the next start)
    for (const game of unsettled) {
      const risk = known.find((c) => c.appId === game.appId)?.antiCheat;
      if (!(await call<Game>('set_mods_outside', { game: game.id, on: !risk })) || !risk) continue;
      notify('info', `${game.name}'s mods load only when you start it from Stroma: ${risk} may ban for mods.`, '', {
        label: 'Load Them Anyway...',
        run: () => {
          const now = games.find((g) => g.id === game.id);
          if (now && now.outside !== 'on') void storage.toggleOutside(now);
        },
      });
    }
    await refresh();
  }

  // The status bar is VS Code's "no folder open" purple until a game is set up, then its blue (app.css, has-game).
  $effect(() => {
    document.documentElement.classList.toggle('has-game', hasGame);
  });

  // On a game's tab it takes the colour of the game's artwork (app.css, game-tint; #104), or the user's own for the game
  // (#131), and while one is being picked in Settings that one.
  let artworkTint = $state.raw<Tint | null>(null);
  let triedColor = $state<string | null>(null);
  const artworkOf = $derived(here?.game.appId ?? null);
  $effect(() => {
    let wanted = true;
    void (artworkOf === null ? Promise.resolve(null) : gameTint(artworkOf)).then((tint) => {
      if (wanted) artworkTint = tint; // (else another tab since)
    });
    return () => (wanted = false);
  });
  const shownTint = $derived.by(() => {
    if (!here) return null;
    if (triedColor && modal === 'settings') return ownTint(triedColor);
    if (!settings['status-bar-game-color']) return null;
    return here.game.color ? ownTint(here.game.color) : artworkTint;
  });
  $effect(() => {
    const { classList, style } = document.documentElement;
    classList.toggle('game-tint', !!shownTint);
    if (!shownTint) return;
    style.setProperty('--tint', shownTint.background);
    style.setProperty('--tint-inactive', shownTint.inactive);
    style.setProperty('--tint-text', shownTint.text);
  });
  async function setGameColor(game: string, color: string | null) {
    const now = await call<Game>('set_game_color', { game, color });
    if (now) {
      games = games.map((g) => (g.id === game ? now : g));
      views = Object.fromEntries(
        Object.entries(views).map(([id, view]) => [
          id,
          view.game.id === game ? { ...view, game: { ...view.game, color: now.color } } : view,
        ]),
      );
    }
    triedColor = null;
  }

  // --- Quick input: adding a game, naming and deleting profiles, the command palette
  let quick = $state.raw<QuickRequest | null>(null);

  // --- Customize Layout (layoutActions.ts CustomizeLayoutAction): a quick pick of the layout's switches without a
  // field, open until closed (Escape, its Close button, the command again). A row or its eye runs the switch; the list
  // follows the layout while open, the row last picked staying active. Restore Defaults resets what VS Code's does
  // (menu bar, activity bar, status bar, the quick input's place), not the parts shown.
  const CUSTOMIZE_LAYOUT = 'Customize Layout';
  /** The gap between the cards and the window's edges (app.css --gutter). A card on the window's outer edge takes it
   *  out of its own size, as VS Code's (paneCompositePart.ts getFloatingInset: the secondary side bar; the side bar
   *  with the activity bar hidden). */
  const GUTTER = 4;
  /** The row last picked: active again when the list is redrawn. */
  let layoutPicked: string | undefined;
  /** The quick input's Center place: a quarter down the window, centred (quickInputController.ts setAlignment). */
  const quickInputCentre = () => ({ top: Math.round(window.innerHeight * 0.25) / window.innerHeight, centre: 0.5 });
  const isQuickInputCentre = (p: typeof palettePlace) =>
    !!p &&
    Math.abs(p.top - quickInputCentre().top) * window.innerHeight < 1 &&
    Math.abs(p.centre - 0.5) * window.innerWidth < 1;
  /** The switches: a visibility toggle (an eye) or an option of a group (a tick when in force). */
  type LayoutRow = { id: string; label: string; icon: string; on: boolean; run: () => void; group?: string };
  const layoutRows = (): (LayoutRow & { toggle?: boolean })[] => {
    const toggle = (id: string, label: string, icon: string, on: boolean, group?: string) => ({
      id,
      label,
      icon,
      on,
      group,
      toggle: true,
      run: command(id).run,
    });
    // (the side bars' icons follow their sides: layoutActions.ts' contextual icons)
    const [primary, secondary] = sidebarRight ? ['right', 'left'] : ['left', 'right'];
    return [
      toggle('toggle-menu-bar', 'Menu Bar', 'layout-menubar', titleBar['menu-bar'], 'Visibility'),
      {
        ...toggle('activity-bar-hide', 'Activity Bar', `layout-activitybar-${primary}`, activityBarVisible),
        id: 'toggle-activity-bar', // (workbench.action.toggleActivityBarVisibility: not in the palette)
        run: () => (activityBarVisible = !activityBarVisible),
      },
      toggle('toggle-sidebar', 'Primary Side Bar', `layout-sidebar-${primary}`, sideParts.sidebar),
      toggle('toggle-secondary-side-bar', 'Secondary Side Bar', `layout-sidebar-${secondary}`, sideParts.secondary),
      toggle('toggle-panel', 'Panel', 'layout-panel', panelVisible),
      toggle('toggle-statusbar', 'Status Bar', 'layout-statusbar', statusBarVisible),
      {
        id: 'move-sidebar-left',
        group: 'Primary Side Bar Position',
        label: 'Left',
        icon: 'layout-sidebar-left',
        on: !sidebarRight,
        run: () => (sidebarRight = false),
      },
      {
        id: 'move-sidebar-right',
        label: 'Right',
        icon: 'layout-sidebar-right',
        on: sidebarRight,
        run: () => (sidebarRight = true),
      },
      ...(['left', 'right', 'center', 'justify'] as const).map((value, i) => ({
        id: `align-panel-${value}`,
        group: i === 0 ? 'Panel Alignment' : undefined,
        label: value[0].toUpperCase() + value.slice(1),
        icon: `layout-panel-${value}`,
        on: panelAlignment === value,
        run: command(`align-panel-${value}`).run,
      })),
      {
        id: 'quick-input-top',
        group: 'Quick Input Position',
        label: 'Top',
        icon: 'arrow-up',
        on: !palettePlace,
        run: () => (palettePlace = null),
      },
      {
        id: 'quick-input-center',
        label: 'Center',
        icon: 'circle',
        on: isQuickInputCentre(palettePlace),
        run: () => (palettePlace = quickInputCentre()),
      },
    ];
  };
  const layoutItems = (): PickItem[] =>
    layoutRows().map((r) => {
      const ariaLabel = r.toggle
        ? `${r.label} (${r.on ? 'Select to Hide' : 'Select to Show'})`
        : `${r.label}${r.on ? ' (Active)' : ''}`;
      return {
        id: r.id,
        label: r.label,
        icon: r.icon,
        keybinding: keyOf(r.id),
        separator: r.group,
        checked: !r.toggle && r.on,
        ariaLabel,
        button: r.toggle ? { icon: r.on ? 'eye' : 'eye-closed', tooltip: ariaLabel } : undefined,
      };
    });
  function pickLayout(item: PickItem) {
    layoutPicked = item.id;
    layoutRows()
      .find((r) => r.id === item.id)
      ?.run();
  }
  const layoutRequest = (): QuickRequest => ({
    title: CUSTOMIZE_LAYOUT,
    placeholder: '',
    hideInput: true,
    keepOpen: true,
    ignoreFocusOut: true,
    items: layoutItems(),
    active: layoutPicked,
    buttons: [
      { icon: 'discard', tooltip: 'Restore Defaults', run: restoreLayoutDefaults },
      { icon: 'close', tooltip: 'Close', run: () => (quick = null) },
    ],
    onpick: pickLayout,
    onbutton: pickLayout,
  });
  function customizeLayout() {
    if (quick?.title === CUSTOMIZE_LAYOUT) {
      quick = null;
      return;
    }
    layoutPicked = undefined;
    quick = layoutRequest();
  }
  function restoreLayoutDefaults() {
    titleBar = { ...titleBar, 'menu-bar': true };
    activityBarVisible = true;
    sidebarRight = false;
    panelAlignment = 'center';
    panelPosition = 'bottom'; // (VS Code resets workbench.panel.defaultLocation)
    statusBarVisible = true;
    palettePlace = null;
  }
  // Open, it follows the layout (VS Code redraws it when a layout context key changes).
  $effect(() => {
    layoutItems();
    untrack(() => quick?.title === CUSTOMIZE_LAYOUT && (quick = layoutRequest()));
  });

  // --- The Nexus Mods account (#32): lib/workbench/nexusaccount.svelte.ts; its listeners stay here.
  const nexus: NexusAccount = new NexusAccount({
    call,
    notify,
    get current() {
      return current;
    },
    ask: (request) => (quick = request),
    offerLinks: () => void links.offer(),
    showTracked: () => {
      if (!here || !nexusDomain) return openLink('https://www.nexusmods.com/mods/trackingcentre');
      browse.choose(here.game.id, { show: 'tracked' });
      void browse.open();
    },
    showWhatFor: () => openGuide('nexus/downloads.md#sign-in'),
    operations,
  });
  void nexus.load();
  $effect(() => unlisten(listen<boolean>('nexus-refused', (e) => nexus.refused(e.payload))));
  $effect(() => unlisten(listen<NexusLimits>('nexus-limits', (e) => (nexus.limits = e.payload))));

  // --- Colour theme (Settings.toml `color-theme`): Dark+ is app.css's :root, the others set <html data-theme>; the user's
  // own ones lie over the one they are based on (ownthemes.svelte.ts)
  const ownThemes = new OwnThemes({ read: () => call<ThemeFile[]>('own_themes'), notify });
  $effect(() => void untrack(() => ownThemes.load()));
  $effect(() => unlisten(listen('themes-changed', () => void ownThemes.load())));
  const designer = new ThemeDesigner({
    shown: () => ownThemes.of(settings),
    builtIn: (): ColorTheme => colorTheme,
    known: () => ownThemes.known,
    reload: () => ownThemes.load(),
    pick: changeTheme,
    make: (name, basedOn, from) => call<string>('make_theme', { name, basedOn, from }),
    write: (id, lines) => themeFile('change_theme', { id, lines }),
    remove: async ({ id, theme }) =>
      (await confirm(
        `Delete the theme “${theme.name}”?`,
        'Its file goes to the Recycle Bin. You can bring it back from there.',
        '&Move to Recycle Bin',
      )) && themeFile('delete_theme', { id }),
  });
  /** Changes a theme's file; whether it worked: what doesn't is said. */
  const themeFile = (command: string, args: Record<string, unknown>) =>
    core(command, args).then(
      () => true,
      (e) => {
        if (!(e instanceof Declined)) notify('error', String(e));
        return false;
      },
    );
  const ownTheme = $derived(designer.current?.theme);
  const colorTheme = $derived(ownTheme?.basedOn ?? settings['color-theme']);
  $effect(() => showTheme(colorTheme, ownTheme));

  async function changeTheme(row: string) {
    const to = ownThemes.settingsFor(row);
    if (!to) return;
    await changeSetting('color-theme', to['color-theme']);
    await changeSetting('own-theme', to['own-theme']);
  }

  /** VS Code's "Preferences: Color Theme" (themes.ts SelectColorThemeAction): its groups, the current theme active,
   *  each theme previewed as it becomes active, the old one back on Escape; a pick is remembered. */
  function pickColorTheme() {
    const NEW = 'create';
    const preview = (row: string) => {
      const to = row === NEW ? null : ownThemes.settingsFor(row);
      if (to) showTheme(to['color-theme'], ownThemes.of(to)?.theme);
      else showTheme(colorTheme, ownTheme);
    };
    const edit = { icon: 'edit', tooltip: 'Edit in Theme Designer' };
    quick = {
      placeholder: 'Select Color Theme',
      active: ownThemes.picked(settings),
      items: [
        { id: 'light-plus', label: 'Light+', separator: 'light themes' },
        { id: 'dark-plus', label: 'Dark+', separator: 'dark themes' },
        { id: 'dark-hc', label: 'Dark High Contrast', separator: 'high contrast themes' },
        { id: 'light-hc', label: 'Light High Contrast' },
        ...ownThemes.rows().map((row) => ({ ...row, button: edit })),
        { id: NEW, label: 'Create Theme...', icon: 'add', separator: '' },
      ],
      onactive: (item) => preview(item.id),
      onpick: (item) => (item.id === NEW ? createTheme() : changeTheme(item.id)),
      onbutton: async (item) => {
        quick = null;
        await changeTheme(item.id);
        openTab(DESIGNER_TAB);
      },
      oncancel: () => showTheme(colorTheme, ownTheme),
    };
  }

  /** The Theme Designer (ThemeDesigner.svelte): one tab, for the user's own theme that shows. */
  const DESIGNER_TAB: Tab = { id: 'theme-designer', label: 'Theme Designer', icon: 'symbol-color' };
  let designerPage = $state<ThemeDesignerPage>();
  /** A new theme over the built-in one that shows, in the designer, its name ready to be typed. */
  async function createTheme() {
    if (!(await designer.create())) return;
    openTab(DESIGNER_TAB);
    await tick();
    void designerPage?.focusName();
  }

  // --- Libraries (#36): where the games' mods live. Opening a library's marker in Explorer adds it too (the core's
  // `library-added`).
  function libraryAdded(dir: string) {
    void refresh();
    notify('info', `Added the library ${dir}.`);
  }

  /** "Add Library...": Windows' folder picker; the library picked (or, asked first, made there) is added. */
  async function addLibrary() {
    const dir = await call<string | null>('add_library');
    if (dir) libraryAdded(dir);
  }

  /** "Find Libraries": the libraries where Stroma makes them on this PC's drives that it doesn't know yet (`quiet`:
   *  nothing said when there are none: the first start's own look). */
  async function findLibraries(quiet = false) {
    const found = await call<string[]>('find_libraries');
    found?.forEach(libraryAdded);
    if (found && !found.length && !quiet) notify('info', "Found no other Stroma libraries on this PC's drives.");
  }

  // --- The game-file check's card (GameCheck.svelte): the window locked while it reads or moves a game's files.
  let gameCheck = $state<GameCheckState | null>(null);
  $effect(() =>
    unlisten(
      listen<[number, number]>('vanilla-progress', ({ payload }) => {
        if (gameCheck?.phase === 'checking') gameCheck.progress = payload;
      }),
    ),
  );
  $effect(() =>
    unlisten(
      listen<[number, string]>('prepare-progress', ({ payload: [prepared, doing] }) => {
        if (gameCheck?.phase === 'checking') [gameCheck.prepared, gameCheck.doing] = [prepared, doing];
      }),
    ),
  );

  /** Check Game Files (quick, or reading every file: `full`): its card shows how far, then what it found. */
  async function checkGameFiles(game: Game, full = false) {
    gameCheck = { game, launch: false, full, phase: 'checking', progress: null };
    const report = await call<VanillaReport | null>('check_game_files', { game: game.id, full });
    gameCheck = report ? { ...gameCheck, phase: 'result', report } : null;
  }

  /** The card's Clean Up: the files ticked, taken out as `how` says (its button asked; the core checks again);
   *  not done after all, the card shows the result again. */
  async function cleanUpGameFiles(paths: string[], how: CleanUpKind) {
    const check = gameCheck;
    if (!check) return;
    gameCheck = { ...check, phase: 'cleaning' };
    const done = await call<CleanedUp | null>('clean_up_game_files', { game: check.game.id, paths, how });
    if (!done) gameCheck = check;
    // (none of them is there any more: what is, is read again)
    else if (!done.files && !done.failed.length && !done.repairing) await checkGameFiles(check.game);
    else gameCheck = { ...check, launch: false, phase: 'cleaned', cleaned: { ...done, how } };
    if (done) await refresh(); // (Game Output's row, Found Files)
  }

  /** Takes Vortex's mods out of the game's folder (#149), and says what became of them; false: it couldn't be done. */
  async function takeOutVortex(game: Game): Promise<boolean> {
    const again = () => void takeOutVortex(game);
    const out = await operations.run<VortexOut>(
      {
        id: `vortex-out:${game.id}`,
        title: `Taking Vortex's mods out of ${game.name}'s folder`,
        failed: "Couldn't take Vortex's mods out",
        again,
      },
      (tell) => invoke<VortexOut>('take_out_vortex', { game: game.id, progress: filesTold(tell) }),
    );
    if (!out) return false;
    const { files, found, failed } = out;
    const said = `vortex-left:${game.id}`;
    notifications.clear(said); // (what an earlier try said)
    const toFound: NoticeAction = { label: 'Show Found Files', run: () => void showFound(game) };
    const kept = found.length
      ? `${plural(found.length, 'file')} that Vortex has no copy of ${found.length === 1 ? 'is' : 'are'} in Found Files.`
      : '';
    if (failed.length)
      notifications.add({
        id: said,
        severity: 'warning',
        message: `${plural(failed.length, 'file')} of Vortex's couldn't be taken out of ${game.name}'s folder: ${failed[0][1].replace(/\.+$/, '')}.`,
        suggestion: kept,
        actions: [{ label: 'Try Again', run: again }, ...(found.length ? [toFound] : [])],
      });
    else
      notify(
        'info',
        files
          ? `Vortex's mods are out of ${game.name}'s folder.`
          : `Vortex has no mods in ${game.name}'s folder any more.`,
        kept,
        found.length ? toFound : undefined,
      );
    await importReports.changed(game.id);
    await refresh(); // (Found Files)
    return true;
  }

  /** The import report's Take Vortex's Mods Out: asked about first, as in the check's card. */
  async function askOutVortex(game: Game) {
    const detail =
      "They leave the folder and the game's own files come back, so the setup you play with now stops working. Vortex keeps its own copies: Deploy Mods there puts them back.";
    if (await confirm(`Take Vortex's mods out of ${game.name}'s folder?`, detail, 'Take Them Out'))
      await takeOutVortex(game);
  }

  /** The check's card: Vortex's mods out, then the folder checked again. */
  async function takeOutVortexInCheck() {
    const check = gameCheck;
    if (!check) return;
    gameCheck = { ...check, phase: 'cleaning' };
    if (await takeOutVortex(check.game)) await checkGameFiles(check.game);
    else gameCheck = check;
  }

  // --- Running a game (M3): the tab strip's ▷; the status bar is VS Code's debugging orange while it runs.
  /** The games starting or running now, however they were started (core: running.rs). */
  let runs = $state<RunningGame[]>([]);
  const running = $derived(runs.map((r) => r.game));
  /** Those Steam was asked to start and hasn't yet (one cancelled there stays so until Stop Waiting). */
  const starting = $derived(runs.filter((r) => r.phase === 'starting').map((r) => r.game));
  /** The games whose lock was opened (Unlock), for the rest of their run. */
  let unlocked = $state<string[]>([]);
  /** The run that locks the window (GameRunning.svelte). */
  const lockedBy = $derived(settings['lock-while-running'] ? runs.find((r) => !unlocked.includes(r.game)) : undefined);
  const isRunning = $derived(!!current && running.includes(current.game.id));
  $effect(() => {
    document.documentElement.classList.toggle('game-running', isRunning);
  });
  function takeRuns(now: RunningGame[]) {
    for (const r of now) if (!running.includes(r.game)) output.started(r.game);
    // (Get Started's last step: its mods are in the game)
    if (!explained.includes('launch') && now.some((r) => r.modded && !r.tool && r.arrived))
      explained = [...explained, 'launch'];
    // (launching saved its mod list: read again, since a start outside Stroma didn't)
    for (const { game, profile } of now)
      if (profile && modLists.isUnsaved(profileTabId(game, profile)))
        void call<GameView>('game_view', { game, profile }).then((view) => view && takeView(view));
    runs = now;
    unlocked = unlocked.filter((id) => now.some((r) => r.game === id));
  }
  $effect(() => {
    const listening = listen<RunningGame[]>('games-running', (e) => takeRuns(e.payload));
    // (asked once listening, so a change between isn't missed)
    void listening.then(() => call<RunningGame[]>('running_games')).then((now) => now && takeRuns(now));
    return unlisten(listening);
  });
  $effect(() =>
    unlisten(
      listen<GameEnded>('game-ended', ({ payload }) => {
        const name = payload.tool ?? games.find((g) => g.id === payload.game)?.name ?? 'The game';
        const here = current?.game.id === payload.game;
        if (here) readAgain(); // (Game Output's row, the new saves, what a tool wrote)
        if (payload.error) notify('error', `${name} ended, but its session couldn't be ended: ${payload.error}`);
        else runEnded(payload, payload.tool ? `'${name}'` : name, here);
        for (const said of payload.loader) notify('error', `${name}: ${said}.`);
        const played = payload.search && games.find((g) => g.id === payload.game);
        if (played) void faultSearch.ended({ ...played, profile: payload.profile ?? played.profile });
        if (payload.order) void askToolOrder(payload.game, name, payload.order);
        if (payload.plugins) void takeOverPlugins(payload.game, name, payload.plugins);
        offerSteam(payload);
      }),
    ),
  );
  /** What an earlier run left is looked for once, as soon as the games are read: what a game or a tool changed in its
   *  plugin list while Stroma was closed, and downloads that were cut off. */
  let lookedBack = false;
  $effect(() => {
    if (lookedBack || !games.length) return;
    lookedBack = true;
    void untrack(() => call<[string, RunPlugins][]>('plugins_left')).then(async (left) => {
      for (const [game, plugins] of left ?? []) {
        const name = games.find((g) => g.id === game)?.name ?? game;
        await takeOverPlugins(game, `While Stroma was closed, ${name} or a tool`, plugins);
      }
    });
    void untrack(() => downloads.showLeft(games));
    void untrack(() => otherManagers.showLeft());
    void untrack(() => importReports.look());
  });

  /** What a run comes to for the user: it never started right, its mods weren't in it, or what it wrote. */
  function runEnded(
    {
      game,
      profile,
      tool,
      failed,
      withoutMods,
      loader,
      output: files,
      outputMod,
      made,
      madeWithout,
      crash,
      search,
    }: GameEnded,
    name: string,
    here: boolean,
  ) {
    const showOutput = { label: 'Show Output', run: () => void openView('output') };
    if (crash) {
      const { message, hint, mods } = crashText(name, crash);
      const target = { game, profile: profile ?? '' };
      const log = { game, profile, files: [{ kind: 'settings', path: crash.path }], action: 'reveal' };
      const played = games.find((g) => g.id === game);
      const find = {
        label: 'Find the Faulty Mod',
        run: () => played && void faultSearch.open({ ...played, profile: profile ?? played.profile }),
      };
      // (a search asks about it itself, and its log is in the copies that the next start replaces)
      const more = [{ label: 'Show Crash Log', run: () => void call('save_action', log) }, ...(played ? [find] : [])];
      notify('error', message, hint, [...(mods.length ? [showInstalled(target, mods)] : []), ...(search ? [] : more)]);
    } else if (failed) {
      const index = tool && here ? tools.list.tools.findIndex((t) => t.name === tool) : -1;
      const show = { label: 'Show Tool', run: () => void showGameSide('tools').then(() => tools.view?.reveal(index)) };
      notify('error', `${name} ended right away: ${failed}.`, '', [...(index < 0 ? [] : [show]), showOutput]);
    } else if (withoutMods) {
      const again = games.find((g) => g.id === game);
      const launch = {
        label: 'Launch Again',
        run: () => again && void launchGame({ ...again, profile: profile ?? again.profile }),
      };
      notify(
        'warning',
        `${name} ran without its mods: nothing of Stroma's came into it.`,
        // (with a reason of its own, that is told beside this)
        loader.length
          ? ''
          : "A virus scanner may have taken Stroma's files away. Launching from Stroma puts them back.",
        [...(tool || !again ? [] : [launch]), showOutput],
      );
    }
    if (tool && made) tools.toldMade(game, tool, made, madeWithout);
    if (search || !files.length) return; // (a search's card asks how it went, again and again)
    const place = outputMod ? `the mod '${outputMod}'` : 'Game Output';
    const mod = outputMod && current?.entries.find((e) => !e.isSeparator && e.name === outputMod);
    const show = { label: 'Show Files', run: () => void (mod ? openMod(mod, 'files') : openOutput()) };
    notify(
      'info',
      `${name} ended. ${plural(files.length, 'file')} it wrote ${files.length === 1 ? 'is' : 'are'} in ${place}.`,
      'The log lists them.',
      here && (mod || !outputMod) ? show : undefined,
    );
  }

  /** A tool wrote an order for the mods' archives that changes who wins (taken out again by the core): the winners it
   *  comes down to are picked if the user says so (#56). */
  async function askToolOrder(game: string, tool: string, order: ToolOrder) {
    const { message, detail } = orderQuestion(tool, order);
    if (!(await confirm(message, detail, 'Use This Order'))) return;
    const { profile, picks } = order;
    const target = { game, profile };
    if (await edit('use_tool_order', { picks }, target)) offerUndo(`${tool}'s order is used.`, target);
  }

  /** A tool (LOOT) or the game's own menu changed the plugin list: that is what it was opened for, so it counts at once. */
  async function takeOverPlugins(game: string, by: string, { profile, changed }: RunPlugins) {
    const target = { game, profile };
    if (await edit('take_over_plugins', { changed }, target)) offerUndo(listChanged(by, changed), target);
  }

  /** Launch: the card shows the check before it; Steam asked to start the game (or the launch refused), it goes, and
   *  the running game's takes its place. A game updated since its mods were last played is asked about first
   *  (`updated`: the user said to go on), and so is one whose folder isn't as Steam installed it (`anyway`), and mods
   *  that don't work with its version (`unfit`). */
  async function launchGame(game: Game, said: LaunchSaid = { updated: false, anyway: false, unfit: false }) {
    // (its button says it already; the keys and menus come here)
    const problem = launchProblem(game, running, starting);
    if (problem) return notify('info', problem);
    gameCheck = { game, launch: true, full: false, phase: 'checking', progress: null, said };
    const answer = await call<
      | {
          kind: 'started';
          notes: string[];
          told: string[];
          clashes: { message: string; at: string } | null;
          folder: { new: string[]; unchecked: boolean };
        }
      | { kind: 'cancelled' }
      | { kind: 'updated'; update: VersionUpdate; unfit: Misfits | null }
      | { kind: 'unfit'; unfit: Misfits }
      | { kind: 'notVanilla'; report: VanillaReport; inTheWay: string | null }
    >('launch_game', { game: game.id, profile: game.profile, said });
    if (answer?.kind === 'updated')
      gameCheck = { ...gameCheck, phase: 'updated', update: answer.update, unfit: answer.unfit };
    else if (answer?.kind === 'unfit') gameCheck = { ...gameCheck, phase: 'unfit', unfit: answer.unfit };
    else if (answer?.kind === 'notVanilla')
      gameCheck = { ...gameCheck, phase: 'result', report: answer.report, inTheWay: answer.inTheWay };
    else gameCheck = null;
    if (answer?.kind !== 'started') return;
    const { new: found, unchecked } = answer.folder;
    if (found.length)
      notify(
        'info',
        `${found.length === 1 ? `'${found[0]}'` : plural(found.length, 'file')} in ${game.name}'s folder ${
          found.length === 1 ? "isn't" : "aren't"
        } as Steam installed ${found.length === 1 ? 'it' : 'them'}, and ${found.length === 1 ? 'is' : 'are'} new since the last start.`,
        'The game starts with it as it is.',
        { label: 'Check Game Files', run: () => void checkGameFiles(game) },
      );
    if (unchecked) tellUnchecked(game);
    // (a search leaves mods out, so what others miss then says nothing about the list)
    if (answer.notes.length && !said.search)
      notify(
        'warning',
        answer.notes.length === 1
          ? `Not all of ${game.name}'s mods could be used. ${answer.notes[0]}`
          : `${answer.notes.length} things of ${game.name}'s mods couldn't be used. The game starts without them.`,
        '',
        { label: 'Show Output', run: () => void openView('output') },
      );
    if (answer.told.length)
      notify(
        'info',
        answer.told.length === 1
          ? answer.told[0]
          : `There are ${answer.told.length} new things to know about ${game.name}'s mods. They are all used.`,
        '',
        { label: 'Show Output', run: () => void openView('output') },
      );
    const { clashes } = answer;
    if (clashes)
      notify('info', clashes.message, '', {
        label: 'Show Conflicts',
        run: () =>
          void withGame(
            { game, name: game.profile, main: false, only: false, locked: false, original: null },
            () => void showConflicts(clashes.at),
          ),
      });
  }

  /** The search for the faulty mod (its card: FaultSearch.svelte), which starts the game again and again. */
  const faultSearch = new FaultSearch({
    call,
    edit,
    play: (game) => void launchGame(game, { updated: false, anyway: false, unfit: false, search: true }),
    showMods: (target, names) => void showMods(target, names),
  });

  /** Puts right what doesn't fit the game's version, in the card that asks about it. */
  async function fixMisfit(misfit: Misfit) {
    if (!gameCheck) return;
    const { id, profile } = gameCheck.game;
    misfit.outcome = 'working';
    misfit.outcome = await putMisfitRight(misfitsHost, { game: id, profile }, misfit);
  }

  /** The launch the card asks about goes on: all said before still counts, and `more`. */
  function goOn(more: Partial<LaunchSaid>) {
    if (!gameCheck) return;
    const { game, said } = gameCheck;
    void launchGame(game, { anyway: false, unfit: false, ...said, ...more, updated: true });
  }

  const tellUnchecked = (game: Game) =>
    notify(
      'info',
      `Steam has no list of ${game.name}'s files on this PC, so Stroma couldn't check its folder.`,
      "The game starts all the same. Steam's Verify integrity of game files brings the list back.",
    );

  /** Play Without Mods (#44): the game without its mods (its folder DLL is out of the folder). The card shows the check before
   *  it, and asks when files that could be a mod's are in the folder (`anyway`: the user said to start with them, #175). */
  async function playVanilla(game: Game, anyway = false) {
    gameCheck = { game, launch: true, plain: true, full: false, phase: 'checking', progress: null };
    const answer = await call<
      | { kind: 'started'; unchecked: boolean }
      | { kind: 'cancelled' }
      | { kind: 'modsLeft'; report: VanillaReport; new: string[] }
    >('play_vanilla', { game: game.id, anyway });
    gameCheck =
      answer?.kind === 'modsLeft' ? { ...gameCheck, phase: 'result', report: answer.report, fresh: answer.new } : null;
    if (answer?.kind === 'started' && answer.unchecked) tellUnchecked(game);
  }
  const stopWaiting = (game: string) => void call('stop_waiting', { game });
  /** What can be done with a game and with a profile, the same in every menu (lib/workbench/gamecommands.ts). */
  const ofGame = gameCommands({
    get running() {
      return running;
    },
    get starting() {
      return starting;
    },
    stopWaiting: (game) => stopWaiting(game.id),
    launchGame: (game) => void launchGame(game),
    playVanilla: (game) => void playVanilla(game),
    checkGameFiles: (game) => void checkGameFiles(game),
    findFaultyMod: (game) => void faultSearch.open(game),
  });
  /** Runs `then` with the profile's game open (its tab shown first when another game is), its name typed in the side
   *  bar's Profiles. */
  const withGame = async ({ game, name }: ProfileTarget, then: () => void) => {
    if (here?.game.id !== game.id) {
      openProfile(game.id, name);
      await tick();
    }
    then();
  };
  const ofProfile = profileCommands({
    setMain: ({ game, name }) => void setMainProfile(game.id, name),
    duplicate: (p) => void withGame(p, () => void showSide('mods', () => sideBar?.newProfile(p.name))),
    rename: (p) => void withGame(p, () => void showSide('mods', () => sideBar?.renameProfile(p.name))),
    delete: (p) => void withGame(p, () => void deleteProfile(p.name)),
    setLocked: ({ game, name }, locked) => void listLock.set({ game: game.id, profile: name }, locked),
    selectForCompare: ({ game, name }) => (compareTabs.selected = { game: game.id, profile: name }),
    canCompare: ({ game, name }) => compareTabs.canCompare(game.id, name),
    compareWithSelected: ({ game, name }) =>
      compareTabs.selected && openCompare({ game: game.id, left: compareTabs.selected.profile, right: name }),
    compareWithOriginal: ({ game, name, original }) =>
      original && openCompare({ game: game.id, left: original, right: name }),
  });
  const openTarget = () => here && profileTarget(here);
  /** A profile of `view`'s game, for its commands. */
  function profileTarget(view: GameView, name = view.game.profile): ProfileTarget {
    const { game, profiles } = view;
    const { main = false, locked = false, basedOn } = profiles.find((p) => p.name === name) ?? {};
    return { game, name, main, only: profiles.length <= 1, locked, original: basedOn?.original ?? null };
  }

  // --- The Storage page (#39): read when it opens; each game's sizes after, one by one (they walk every file).
  // (lib/workbench/storage.svelte.ts: the libraries, the games' sizes, backups, moves, imports and their menus)
  // --- The mods of Lite backups: lib/workbench/restores.svelte.ts
  const restores: Restores = new Restores({
    call,
    get activeTab() {
      return activeTab;
    },
    notify,
    get games() {
      return games;
    },
    get operations() {
      return operations;
    },
    get downloads(): Downloads {
      return downloads;
    },
    get premium() {
      return !!nexus.account?.account?.premium;
    },
    signInFor: (reason) => nexus.signInFor(reason),
    refresh: refreshAll,
    openTab: (tab) => {
      openTab(tab);
      void tick().then(() => focusContent());
    },
    pageOpened,
  });
  // (one that came back with the start: read when it shows)
  $effect(() => {
    const game = restores.tabs[activeTab];
    // (again when mods that wait were deleted, installed or restored meanwhile)
    void (current?.game.id === game && current?.entries.filter((e) => e.trouble?.kind === 'to-restore').length);
    if (game) untrack(() => restores.runs(game) || void restores.look(game));
  });
  function openRestoreLink(game: Game, check: RestoreCheck, to: RestoreLink) {
    if (to.to === 'mod') return void showMod(to.name);
    if (to.to === 'files') return void restores.chooseFiles(game);
    if (to.to !== 'get') return void restores.fill(game, { download: to.to === 'all' });
    const wanted = check.download.find((m) => m.nexusFileId === to.file);
    if (wanted) void restores.get(game, wanted);
  }

  const storage: Storage = new Storage({
    restores,
    call,
    notify,
    get current() {
      return current;
    },
    ask: (request) => (quick = request),
    get games() {
      return games;
    },
    get running() {
      return running;
    },
    showFound: (game) => void showFound(game),
    get shown() {
      return modal === 'storage';
    },
    moved: gameMoved,
    refresh,
    gameCommands: ofGame,
    confirmOutside: (game) => confirmOutside(game),
    confirmSteam: async (game, on) => {
      const change = await call<LaunchOptions>('preview_steam_options', { game: game.id, on });
      if (!change) return false;
      if (change.now === change.then) return true; // (nothing to do: Steam isn't touched)
      return confirm(
        on ? `Set up ${game.name} in Steam?` : `Take Stroma out of ${game.name}'s Launch Options?`,
        `Its Launch Options in Steam\nNow: ${change.now || '(empty)'}\nAfter this: ${change.then || '(empty)'}\n\nSteam restarts for this.`,
        '&Restart Steam',
      );
    },
    operations,
  });

  // --- Mods Outside Stroma (#75): the card that asks before the user turns it on, with its warning about online games.
  const OUTSIDE_NOTICE = 'mods-outside-stroma';
  let outsideAsk = $state<{
    game: Game;
    /** What Set Up in Steam would do, for one that needs it (null: it can't be told). */
    options: LaunchOptions | null;
    answer: (on: boolean | 'steam' | null) => void;
  } | null>(null);
  let outsideNoAsk = $state(false);
  /** Whether it is still to be settled. (Not for one that needs a line in Steam: its plug is there when it's wanted.) */
  const settlesOutside = (game: Game) => game.outside === 'unasked' && !game.throughSteam;
  /** Whether to turn it on (null: put off); a turn-on the user said not to ask about again goes on at once. */
  async function confirmOutside(game: Game): Promise<boolean | 'steam' | null> {
    if (!game.throughSteam && settings['dismissed-notices'].includes(OUTSIDE_NOTICE)) return true;
    const options = game.throughSteam
      ? await invoke<LaunchOptions>('preview_steam_options', { game: game.id, on: true }).catch(() => null)
      : null;
    outsideNoAsk = false;
    return new Promise((answer) => (outsideAsk = { game, options, answer }));
  }
  function answerOutside(on: boolean | 'steam' | null) {
    const ask = outsideAsk;
    outsideAsk = null;
    if (on && outsideNoAsk && ask) void call('dismiss_notice', { id: OUTSIDE_NOTICE });
    ask?.answer(on);
  }

  /** Set Up in Steam is offered once for each game that needs it, after it was played from Stroma (#125): Skyrim, which
   *  Steam starts without any mods, and mods that only come along with something in the Launch Options (REDmods). */
  const STEAM_NOTICE = 'steam-options'; // ("Don't Show Again" of earlier versions)
  function offerSteam({ game: id, profile, tool, error, failed, withoutMods, crash, search }: GameEnded) {
    const game = games.find((g) => g.id === id);
    if (!game || !profile || tool || search || error || failed || withoutMods || crash) return;
    if (game.steamOptions !== 'missing' || game.outside !== (game.throughSteam ? 'unasked' : 'on')) return;
    const once = `steam-${game.appId}`;
    if (explained.includes(once) || settings['dismissed-notices'].includes(STEAM_NOTICE)) return;
    explained = [...explained, once];
    notify(
      'info',
      game.throughSteam
        ? `Started from Steam, ${game.name} has no mods: its Launch Options need setting up, once.`
        : `Started from Steam, ${game.name} leaves out some of its mods: its Launch Options need setting up, once.`,
      '',
      {
        label: 'Set Up in Steam...',
        run: () => void (game.throughSteam ? storage.toggleOutside(game) : storage.setInSteam(game, true)),
      },
    );
  }

  /** The setting of the open game that Settings opens at ('': the game's tab, at none of them). */
  let settingsAt = $state<string | null>(null);
  function openSettings(at: string | null = null) {
    settingsAt = at;
    modal = 'settings';
  }
  /** Choose Game's Color...: the open game's tab of Settings, at its color. */
  const chooseColor = () => openSettings('game-color');
  /** The open game's settings, for its tab there. */
  const openGameSettings = $derived.by(() => {
    if (modal !== 'settings' || !here) return null;
    const { game, profiles } = here;
    const profile = profiles.find((p) => p.name === game.profile);
    if (!profile) return null;
    return {
      name: game.name,
      settings: gameSettings({
        game,
        profile,
        running: isRunning,
        own: ownHost,
        downloads: downloads.game === game.id ? downloads.view : null,
        chooseDownloads: (reset) => void downloads.chooseFolder(reset),
        toggleOutside: () => void storage.toggleOutside(game),
        makeMain: () => void setMainProfile(game.id, profile.name),
        artwork: artworkTint?.background ?? null,
        colored: settings['status-bar-game-color'],
        turnOnColors: () => void changeSetting('status-bar-game-color', true),
        setColor: (color) => void setGameColor(game.id, color),
        tryColor: (color) => (triedColor = color),
      }),
    };
  });
  /** The ways from Settings to what is set elsewhere: Settings closes first. */
  const settingsElsewhere = $derived.by(() => {
    const go = (run: () => unknown) => () => {
      modal = null;
      void tick().then(run);
    };
    const target = here?.game;
    return elsewhere({
      openGame: here ? undefined : go(pickProfile),
      modList: here ? go(showModList) : undefined,
      columns: here
        ? go(async () => {
            await showModList();
            // (its titles, or without them the View button)
            const head = (
              document.querySelector('.mod-table .columns .monaco-table-tr') ??
              document.querySelector('.list-view-button')
            )?.getBoundingClientRect();
            if (head) contextMenu.show(columnsMenu(), head.left, head.bottom, true);
          })
        : undefined,
      output: here ? go(() => openOutput()) : undefined,
      withoutMods:
        target && ofGame.playVanilla.enabled?.(target) !== false ? go(() => ofGame.playVanilla.run(target)) : undefined,
      storage: go(openStorage),
      adult: () => openLink(ACCOUNT_PAGE),
    });
  });

  async function openStorage() {
    modal = 'storage';
    await storage.load();
  }

  // --- Where everything is (#48, core: locations.rs): every library, its games and their folders, and Stroma's own,
  // for the breadcrumbs' pickers and Home's game menus (lib/workbench/places.svelte.ts: what a folder's click, Enter,
  // menu and keys do)
  const places: Places = new Places({
    call,
    notify,
    get current() {
      return current;
    },
    ask: (request) => (quick = request),
    storage,
    get games() {
      return games;
    },
    openProfile,
    showDownloads: () => void showGameSide('downloads'),
    showOutput: () => void openView('output', true),
  });
  // --- The Explorer view (#78): the open profile's game folder as the game sees it (lib/workbench/gamefolder.svelte.ts)
  const gameFolder: GameFolder = new GameFolder({
    call,
    notify,
    get current() {
      return current;
    },
    ask: (request) => (quick = request),
    showEntries,
    hasConflicts: (name) => !!conflictCounts[name],
    compareEntries,
    showConflicts: (name) => void showConflicts(name),
    get textOpen() {
      return ['mod', 'in-game', 'output'].includes(openFile?.kind ?? '');
    },
    followMod,
    viewText: (path, name, preview) => current && fileTabs.inGame(current.game.id, path, name, preview),
    editText: openText,
    edit,
  });
  let gameFolderTree = $state<GameFolderTree>();
  // (its Found Files pane: lib/workbench/found.svelte.ts)
  const found: Found = new Found({
    call,
    notify,
    get current() {
      return current;
    },
    refresh,
    confirm,
    core,
    operations,
    makeMod: (game, folder) => storage.makeModFromFound(game, folder),
    readText: (game, folder, path) => fileTabs.found(game, folder, path),
  });
  const FOUND = 'found-files';
  let foundTree = $state<FoundTree>();
  /** Show Found Files: the game opened, the Explorer with the pane unfolded, at the newest clean-up. */
  async function showFound(game: Game) {
    if (modal === 'storage') modal = null;
    if (current?.game.id !== game.id || activeTab !== profileTab) openFromHome(game);
    sections = { ...sections, [FOUND]: true };
    foundAsked = game.id;
    await showSide('explorer', () => {}); // (the focus goes to the pane, once its files are read)
  }
  /** The pane's share of the Explorer's room, the game's folder having 1; until its sash moves it, half (paneview.ts). */
  let foundShare = $state(1);
  let explorerPanes = $state<HTMLElement>();
  const foundSash = () => {
    let [all, height] = [0, 0];
    return {
      onstart: () => {
        const pane = explorerPanes?.parentElement?.querySelector<HTMLElement>('[data-section="Found Files"]');
        height = pane?.offsetHeight ?? 0;
        all = height + (explorerPanes?.offsetHeight ?? 0);
      },
      onmove: (_: number, dy: number) => {
        const next = Math.max(PANE_MIN, Math.min(all - PANE_MIN, height - dy));
        if (all > 2 * PANE_MIN) foundShare = next / (all - next);
      },
      onreset: () => (foundShare = 1),
      cursor: () => 'ns-resize',
    };
  };
  const PANE_MIN = 148; // (viewPane.ts minimumBodySize 120, and the header)
  let foundAsked = $state<string | null>(null);
  $effect(() => {
    if (!foundAsked || !foundTree || current?.game.id !== foundAsked || !found.has(foundAsked)) return;
    foundAsked = null;
    void tick().then(() => foundTree?.focus());
  });
  // (read when the view opens and, while it shows, again with each change to the game's view: its mods, its profile)
  $effect(() => {
    if (gameParts.sidebar && sideShown === 'explorer' && current)
      untrack(() => {
        void gameFolder.load();
        void found.load();
      });
  });

  const showExplorer = () => showSide('explorer');

  /** VS Code's Reveal in Explorer View: the Explorer, unfolded down to file `path` of the game's folder, at it. */
  async function revealInExplorer(path: string) {
    await showGameSide('explorer');
    const key = await gameFolder.unfoldTo(path);
    await tick();
    gameFolderTree?.focus(key ?? undefined);
  }

  /** A profile tab's menu (#42): its profile's launch and the side bar's profile actions (on the tab, shown first), its
   *  game's check, and its folder in the library, as a file's tab offers Reveal in File Explorer. Removing the game is
   *  the game's menus' (Home, Storage): the tab is a profile. */
  function tabActions(id: string): MenuEntry[] {
    if (fileTabs.tabs[id]) return fileTabs.menu(id);
    const view = views[id];
    const game = view?.game;
    if (!game) return [];
    const [library, folder] = [game.id.slice(0, game.id.indexOf('/')), game.id.slice(game.id.indexOf('/') + 1)];
    const profile = game.profile;
    const target = profileTarget(view);
    return [
      ...playEntries(ofGame, game, id === profileTab ? keyOf('launch-game') : undefined),
      entryOf(ofGame.checkFiles, game),
      entryOf(ofGame.findFaulty, game),
      browseEntry(game, profile),
      ...storage.outsideEntry(game),
      ...storage.foundEntry(game),
      'separator',
      entryOf(ofProfile.setMain, target),
      lockEntry(ofProfile, target),
      entryOf(ofProfile.duplicate, target),
      entryOf(ofProfile.rename, target),
      entryOf(ofProfile.delete, target),
      'separator',
      ...compareProfileEntries(ofProfile, target),
      'separator',
      { label: 'Reveal in File Explorer', run: () => storage.revealFolder(library, folder) },
      storage.openFolderEntry(game.id),
      gameSettingsEntry(game),
    ];
  }

  /** Open Profile... (#29): every game's profiles, the game as each one's description (as Quick Open names a file's
   *  folder), then Add a Game...; the pick opens in its tab (an open one switches to it). */
  async function pickProfile() {
    const found = await call<HomeGame[]>('home');
    if (!found) return;
    const items: PickItem[] = found.flatMap(({ game, profiles }) =>
      profiles.map((p) => ({
        id: `${game.id}|${p.name}`,
        label: p.name,
        icon: 'layers',
        description: [game.name, p.main && 'Main', ownText(p)].filter(Boolean).join(' · '),
      })),
    );
    items.push({ id: 'add-game', label: 'Add a Game...', icon: 'add', separator: games.length ? '' : undefined });
    quick = {
      placeholder: 'Select a profile to open',
      items,
      matchOnDescription: true,
      onpick: (item) => {
        if (item.id === 'add-game') return void addGame();
        const bar = item.id.lastIndexOf('|');
        openProfile(item.id.slice(0, bar), item.id.slice(bar + 1));
      },
    };
  }

  async function addGame() {
    const found = await call<Candidate[]>('game_candidates');
    if (!found) return;
    quick = {
      placeholder: found.length ? 'Pick a game to add' : 'No installed Steam games found',
      items: found.map((c) => ({
        id: String(c.appId),
        label: c.name,
        description:
          [
            c.managed ? 'Added' : c.supported ? 'Supported' : '',
            c.antiCheat ? `${c.antiCheat[0].toUpperCase()}${c.antiCheat.slice(1)} may ban for mods` : '',
          ]
            .filter(Boolean)
            .join(' · ') || undefined,
        disabled: c.managed,
      })),
      onpick: (item) => void addFound(Number(item.id)),
    };
  }

  /** Adds the game and opens its mod list; null: it wasn't added. Its mods live on the game's drive: the empty list shows
   *  where, with Change (#125). `importing`: its mods come next, so its folder isn't looked at now. */
  async function addFound(appId: number, importing = false): Promise<Game | null> {
    const game = await call<Game | null>('add_game', { appId, own: null });
    if (!game) return null;
    const list = await call<Game[]>('games');
    if (list) games = list;
    const view = await call<GameView>('game_view', { game: game.id });
    if (view) {
      views = { ...views, [profileTabId(game.id, view.game.profile)]: view };
      openProfile(game.id, view.game.profile);
    }
    void (importing ? Promise.resolve() : lookAtFolder(game)).then(settleOutside);
    return game;
  }

  /** Adds the game a download waits for (added meanwhile: opens it), and the first start's card is done with. */
  async function addForLink(appId?: number) {
    if (appId === undefined) return void addGame();
    const there = games.find((g) => g.appId === appId);
    if (there) openProfile(there.id, there.profile);
    if (there || (await addFound(appId))) welcome.close();
  }

  /** A new game's folder is looked at by itself (#125): only what Steam didn't put there is told, before the first launch.
   *  A game Stroma doesn't support yet keeps its folder as it is, and that is said (#161). */
  async function lookAtFolder(game: Game) {
    if (!game.supported)
      return notify(
        'info',
        `Stroma doesn't support ${game.name} yet, so it can't start it with your mods.`,
        "You can install and organise mods for it here. The game's folder stays as it is.",
        { label: 'Ask for Support', run: () => openGuide('games/add-a-game.md') },
      );
    // (nobody asked for it: a check that can't be made, as after Steam's cache was cleared, is told where it is asked for)
    const report = await core<VanillaReport | null>('check_game_files', { game: game.id, full: false }).catch((e) => {
      if (!(e instanceof Declined)) log.warn(`${game.name}'s folder wasn't checked: ${e}`);
      return null;
    });
    const found = report ? report.extra.length + report.changed.length + report.missing.length : 0;
    if (!found) return;
    notify('warning', `${game.name}'s folder isn't as Steam installed it: ${plural(found, 'file')}.`, '', {
      label: 'Clean Up...',
      run: () => void checkGameFiles(game),
    });
  }

  // --- Setups of Mod Organizer 2 and Vortex: lib/workbench/othermanagers.ts
  const otherManagers: OtherManagers = new OtherManagers({
    call,
    notify,
    get current() {
      return current;
    },
    ask: (request) => (quick = request),
    get games() {
      return games;
    },
    get operations() {
      return operations;
    },
    addGame: (appId) => addFound(appId, true),
    refresh: refreshAll,
    openProfile,
    setMainProfile,
    imported: (game, report) => {
      importReports.done(game.id, report);
      tools.changed(game.id);
      if (!report.stopped && !explained.includes(CAME_OVER)) cameOver = { game: game.id, from: report.manager };
    },
    showReport: (game) => void showImportReport(game),
    reportChanged: (game) => importReports.changed(game),
    compareArchives: (game) => archiveChecks.compare(game),
  });
  const archiveChecks: ArchiveChecks = new ArchiveChecks({
    call,
    notify,
    get operations() {
      return operations;
    },
    showReport: (game) => void showImportReport(game),
  });
  const importReports = new ImportReports();
  const triedTip = (manager: string) =>
    `These mods share their files with ${manager}, for a while only: keep them, or stop trying`;
  /** Opens the report of a game's last import. */
  async function showImportReport(id: string) {
    const game = games.find((g) => g.id === id);
    if (!game) return;
    const report = await importReports.read(id);
    if (report.state === 'there' && !report.value)
      return notify('info', `Nothing was imported into ${game.name} from another mod manager yet.`, '', {
        label: 'Import...',
        run: () => void otherManagers.start(game),
      });
    openTab(importReports.tab(game));
    void tick().then(() => focusContent());
  }
  /** The shown game's report; with none shown, that of the only game or the one picked. */
  function pickImportReport() {
    const only = here?.game ?? (games.length === 1 ? games[0] : null);
    if (only) return void showImportReport(only.id);
    quick = {
      placeholder: 'Select the game whose import report to show',
      items: games.map((g) => ({ id: g.id, label: g.name, icon: 'checklist' })),
      onpick: (item) => void showImportReport(item.id),
    };
  }
  // (one that came back with the start: read when it shows)
  $effect(() => {
    const game = importReports.tabs[activeTab];
    if (game) untrack(() => void importReports.read(game));
  });
  // (its mods may have been changed since: read again with each view of them, unless the comparison brings its own)
  $effect(() => {
    const game = importReports.tabs[activeTab];
    void current;
    if (game) untrack(() => archiveChecks.runs(game) || void archiveChecks.read(game));
  });
  function openReportLink(game: Game, report: Imported, to: ReportLink) {
    if (to.to === 'mod') void showMod(to.name);
    else if (to.to === 'profile') openProfile(game.id, to.name);
    else if (to.to === 'mods') {
      // (in a profile that came along: in the others these mods are off)
      const came = profilesOf(report).filter((name) => current?.profiles.some((p) => p.name === name));
      const shown = current?.game.profile ?? game.profile;
      const profile = came.includes(shown) ? shown : (came[0] ?? shown);
      void showMods(
        { game: game.id, profile },
        report[to.which].filter((name) => modOf(name)),
      );
    } else if (to.to === 'tools') void showGameSide('tools');
    else if (to.to === 'again') void otherManagers.start(game);
    else if (to.to === 'compare') void archiveChecks.compare(game);
    else if (to.to === 'vortex') void askOutVortex(game);
    else if (to.to === 'back') {
      const moved = importReports.canGoBack[game.id]?.find((m) => m.at.dir === to.dir);
      if (moved) void otherManagers.moveBack(game, moved);
    } else if (to.to === 'trial') {
      const moved = importReports.canGoBack[game.id]?.find((m) => m.at.dir === to.dir);
      if (moved) void otherManagers.endTrial(game, moved, to.how);
    } else if (to.to === 'keep') void archiveChecks.keep(game.id, to.names).then(refresh);
    else if (to.to === 'options') {
      if (isRunning) return notify('info', `${game.name} is running. The options can be changed once it is closed.`);
      const mod = modOf(to.name);
      if (mod) void installing.changeOptions(mod);
    } else openGuide('start/coming-from.md');
  }
  /** New Profile...: its name typed in the side bar's Profiles, where the active profile's copy goes. */
  const newProfile = () => showSide('mods', () => sideBar?.newProfile());
  let sideBar = $state<ReturnType<typeof SideBar>>();

  // --- A profile's own saves and settings (#74), and the Saves view: lib/workbench/own.ts
  const ownHost: OwnHost = {
    get profiles() {
      return current?.profiles ?? [];
    },
    get running() {
      return isRunning;
    },
    get target() {
      return targetOf(current);
    },
    confirm,
    edit,
    replaced: async (target, kind, from, to, paths) =>
      target && (await call<string[]>('replaced_saves', { game: target.game, kind, from, to, paths })),
    reveal: (name, kind) => current && void call('reveal_own_folder', { game: current.game.id, name, kind }),
    openText: (target, name) => target && fileTabs.ownSettings(target, name),
    async act(target, files, action, to = null) {
      if (!target) return;
      const args = { ...target, files, action, to };
      if (action === 'reveal') return void (await call('save_action', args));
      await inTurn<void>('save_action', args);
      if (action === 'delete')
        for (const { kind, path } of files)
          if (kind === 'settings')
            for (const id of fileTabs.settingsOf(target.game, target.profile, [baseName(path)])) closeTab(id);
      void loadSaves();
    },
  };
  /** The Saves view's content (null: the game names no such folders). */
  let saves = $state.raw<Loaded<SavesView | null>>(READING);
  /** The profile's tab it is of. */
  let savesOf = '';
  let savesTree = $state<SavesTree>();
  /** What those saves need that the game wouldn't load now (it comes after them: every save is opened for it). */
  let saveNeeds = $state.raw<Record<string, NeededPlugin[]>>({});
  /** What is different now from when each of them was made. */
  let savesMade = $state.raw<Record<string, MadeThen>>({});
  /** Read while the view shows: again after each change to the game's view (a profile's own turned on, a game run). */
  $effect(() => {
    if (gameParts.sidebar && sideShown === 'saves' && current) untrack(() => void loadSaves());
  });
  async function loadSaves() {
    const game = current?.game;
    if (!game) return;
    const of = profileTabId(game.id, game.profile);
    if (of !== savesOf || saves.state === 'failed') saves = READING;
    if (of !== savesOf) [saveNeeds, savesMade] = [{}, {}];
    savesOf = of;
    const found = await load(
      `saves of ${game.id}`,
      () => invoke<SavesView | null>('saves_view', { game: game.id, profile: game.profile }),
      () => void loadSaves(),
    );
    const open = () => current?.game.id === game.id && current.game.profile === game.profile;
    if (!open()) return;
    saves = found;
    const made = await call<typeof savesMade | null>('saves_made', { game: game.id, profile: game.profile });
    if (!open()) return;
    savesMade = made ?? {};
    const needs = await call<typeof saveNeeds | null>('save_needs', { game: game.id, profile: game.profile });
    if (open()) saveNeeds = needs ?? {};
  }
  const savesProfile = () => current?.profiles.find((p) => p.name === current?.game.profile);
  function savesMenu(row: SaveRow, picked: SaveRow[]): MenuEntry[] | null {
    const profile = savesProfile();
    return profile ? saveMenu(ownHost, profile, row, () => void loadSaves(), picked) : null;
  }
  function savesKey(e: KeyboardEvent, row: SaveRow, picked: SaveRow[]): boolean {
    const press = pressOf(e);
    if (!row.item || (press !== 'delete' && press !== 'shift+alt+r')) return false;
    if (press === 'delete') void deleteSaves(ownHost, picked);
    else revealSaves(ownHost, picked);
    return true;
  }
  /** The profile `name`'s own-folder entries, after a separator (`separated`) where they follow others. */
  function profileOwnEntries(name: string, separated = false): MenuEntry[] {
    const profile = current?.profiles.find((p) => p.name === name);
    const entries = profile ? ownEntries(ownHost, profile) : [];
    return separated && entries.length ? ['separator', ...entries] : entries;
  }

  /** As VS Code's Profiles editor asks (userDataProfilesEditorModel.ts removeProfile). */
  async function deleteProfile(profile: string) {
    const found = current?.profiles.find((p) => p.name === profile);
    const others = (current?.profiles ?? []).filter((p) => p !== found);
    // (the main one: which takes over is the user's to say)
    if (found?.main && others.length > 1) {
      const main = await picks.one({
        title: `Delete '${profile}', the Main Profile`,
        detail: 'Launch on Home and a start outside Stroma play the main profile. Which one should it be then?',
        rows: others.map((p) => ({ id: p.name, label: p.name, icon: 'layers', aside: ownText(p) || undefined })),
        accept: 'Continue',
      });
      if (main) await confirmDeleteProfile(found, main);
    } else if (found) await confirmDeleteProfile(found, found.main ? others[0]?.name : undefined);
  }
  async function confirmDeleteProfile(found: Profile, main?: string) {
    // (its own saves, settings and Game Output are in its folder: they go too)
    const own = ownText(found)
      .split(' · ')
      .join(', ')
      .replace(/, (?=[^,]*$)/, ' and ');
    const detail = ['The mods themselves stay.'];
    if (own) detail.push(`Its ${own} go with it.`);
    if (main) detail.push(`'${main}' becomes the main profile.`);
    // (not "to the Recycle Bin": Windows may be set to delete at once; VS Code's has no detail at all)
    const sure = await confirm(
      `Are you sure you want to delete the profile '${found.name}'?`,
      detail.join(' '),
      '&Delete',
    );
    if (sure) await profileChange('delete_profile', { profile: found.name, main }, found.name);
  }

  /** The profile shown, and whether it is the game's main one. */
  const shownProfile = $derived(current?.profiles.find((p) => p.name === current?.game.profile));

  /** The status bar's plug, which goes with what it stands for: said, with the way back. */
  async function outsideOff() {
    const game = current?.game;
    const toggle = command('mods-outside');
    if (!game) return;
    if (toggle.enabled && !toggle.enabled())
      return notify('info', `Close ${game.name} first to change what it loads when started outside Stroma.`);
    await storage.toggleOutside(game);
    if (game.steamOptions === 'ours') return; // (said with the way out of Steam)
    const now = games.find((g) => g.id === game.id);
    if (now?.outside === 'on') return;
    notify('info', `Started outside Stroma, ${game.name} has no mods now.`, '', {
      label: 'Turn On',
      run: () => now && void storage.toggleOutside(now),
    });
  }

  /** Set as Main Profile: what Launch on Home and a start outside Stroma play from the next start on. */
  async function setMainProfile(game: string, profile: string) {
    if (!(await call<GameView>('switch_profile', { game, profile }))) return;
    await reloadGames();
    // (every tab of the game marks it: the others are read again as they show)
    const mine = (id: string) => profileOf(id)?.game === game;
    views = Object.fromEntries(Object.entries(views).filter(([id]) => !mine(id) || id === profileTab));
    if (mine(profileTab)) await showView(viewOf(profileTab));
    if (running.includes(game)) notify('info', `'${profile}' is played from the game's next start.`);
  }

  /** Tabs whose profile or file goes by another name now (`to`: a tab's new id, or its own): each stays at its place
   *  with what it keeps, as VS Code's editors do when their file moves (editorService.ts handleMovedFile). */
  function renameTabs(to: (id: string) => string, describe?: (id: string) => Partial<Tab>) {
    const keys = <T,>(record: Record<string, T>) =>
      Object.fromEntries(Object.entries(record).map(([id, value]) => [to(id), value]));
    views = keys(views);
    sorts = keys(sorts);
    listState.folded = keys(listState.folded);
    listState['hide-off'] = listState['hide-off'].map(to);
    recentProfiles = recentProfiles.map(to);
    renamePlaces(to);
    compareTabs.follow(to);
    foundConflicts = keys(foundConflicts);
    profileTab = to(profileTab);
    groups.rename(to, describe);
  }

  /** A game moved to another library: its id has the library in it. */
  async function gameMoved(old: string, id: string) {
    followGame(old, id);
    await refresh();
  }

  /** What the window knows by the game's id, open tabs too, goes with it to the new one. */
  function followGame(old: string, id: string) {
    fileTabs.follow((file) => ('game' in file && file.game === old ? { ...file, game: id } : file));
    renameTabs((tab) => {
      const p = profileOf(tab);
      if (tab === browseTabId(old)) return browseTabId(id);
      if (tab === conflictTabId(old)) return conflictTabId(id);
      if (pairOf(tab)) return comparedAs(tab, old, { to: id });
      if (tab === importReportTabId(old)) return importReportTabId(id);
      if (tab === lootTabId(old)) return lootTabId(id);
      if (tab === restoreTabId(old)) return restoreTabId(id);
      const open = collections.tabs[tab];
      if (open?.game === old) return collectionTabId(id, open.card.slug);
      return p?.game === old ? profileTabId(id, p.profile) : tab;
    });
    conflictTabs.moved(old, id);
    compareTabs.gameMoved(old, id);
    importReports.moved(old, id);
    restores.moved(old, id);
    archiveChecks.moved(old, id);
    loot.moved(old, id);
    const renamed = (ids: string[]) => ids.map((game) => (game === old ? id : game));
    homeOrder = renamed(homeOrder);
    pageNamesOffered = renamed(pageNamesOffered);
    renamePlaces((of) => (of === old ? id : of));
    browse.gameMoved(old, id);
    collections.gameMoved(old, id);
    operations.failures.forget(old);
  }

  /** A profile created, renamed or deleted (its view; nothing: refused): a change to the game, not to a tab's profile. A new profile opens in its
   *  tab; a renamed one's tab follows it (`old` -> `renamed`); a deleted one's (`old`) closes. */
  async function profileChange(command: string, args: Record<string, unknown>, old?: string, renamed?: string) {
    if (!current) return;
    const game = current.game.id;
    const main = current.profiles.find((p) => p.main)?.name;
    const view = await inTurn(command, { game, ...args });
    if (!view) return;
    if (old) operations.failures.forget(game, old);
    if (old) compareTabs.profileChanged(game, old, renamed);
    const before = old && profileTabId(game, old);
    if (before && renamed) {
      renameTabs(
        (id) => (id === before ? profileTabId(game, renamed) : comparedAs(id, game, { old, name: renamed })),
        (id) => {
          const pair = pairOf(id);
          return pair ? compareTabs.tab(pair, games) : {};
        },
      );
      fileTabs.renameProfile(game, old, renamed);
    } else if (before) {
      closeTab(before);
      for (const id of fileTabs.settingsOf(game, old)) closeTab(id);
      for (const id of fileTabs.outputAt(game, [], old)) closeTab(id);
      for (const { id } of groups.tabs) {
        const pair = pairOf(id);
        if (pair?.game === game && [pair.left, pair.right].includes(old!)) closeTab(id);
      }
      recentProfiles = recentProfiles.filter((r) => r !== before);
      const { [before]: _, ...others } = listState.folded;
      listState.folded = others;
      listState['hide-off'] = listState['hide-off'].filter((id) => id !== before);
    }
    // (the game's other tabs: read again when they show; the shown one's stays until its answer is in)
    views = Object.fromEntries(
      Object.entries(views).filter(([id]) => profileOf(id)?.game !== game || id === profileTab),
    );
    if (command === 'create_profile') {
      const made = view.game.profile;
      const target = { game, profile: made };
      const copied = args.copyOf ? view.profiles.find((p) => p.name === made) : undefined;
      // (before its tab opens, which then shows them)
      const own = copied && (await ownForCopy(edit, copied, target));
      views = { ...views, [profileTabId(game, made)]: own?.view ?? view };
      openProfile(game, made);
      await tick(); // (its row takes the focus as it shows: the question after that)
      const detail = `Launch on Home and starts outside Stroma play the main profile, now '${main}'.`;
      if (await confirm(`Make '${made}' the main profile?`, detail, '&Make Main')) await setMainProfile(game, made);
      if (own?.saves)
        notifications.add({
          id: `own-saves|${profileTabId(game, made)}`,
          severity: 'info',
          message: `'${made}' plays with its own saves, which are empty so far.`,
          suggestion: 'Own Saves in its menu changes that.',
          actions: [
            {
              label: 'Copy the Current Saves',
              run: () => void copySaves({ ...ownHost, target }, String(args.copyOf), made),
            },
          ],
        });
    } else {
      const shown = profileOf(profileTab)?.game === game && profileTab !== before;
      await showView(shown ? viewOf(profileTab) : Promise.resolve(view), profileTab);
    }
    return view;
  }

  /** A profile picked in the side bar: its tab. */
  function switchProfile(profile: string, preview = false) {
    if (!current) return;
    openProfile(current.game.id, profile, preview);
    if (!preview) void tick().then(() => focusContent()); // (a preview leaves the focus in the list, as the Explorer's)
  }

  async function about() {
    const text = await call<string | null>('about', {
      date: builtOn === undefined ? null : new Date(builtOn).toISOString().slice(0, 10),
    });
    if (text) await copyText(text);
  }

  /** Help > Report a Problem... (#69): about the game that is open. */
  const problemReport = new ProblemReport();
  function openReport() {
    // (asked before its tab is the open one, which has no game)
    const game = here?.game.id ?? '';
    const wasOpen = isOpen(REPORT_TAB.id);
    openTab(REPORT_TAB);
    if (!wasOpen) void problemReport.read(game);
  }
  const openBugForm = () => void openLink(bugForm(appVersion, games.find((g) => g.id === problemReport.game)?.name));
  async function packReport(open: boolean) {
    try {
      await problemReport.make();
      if (open && problemReport.pack) openBugForm();
    } catch (e) {
      notify('error', `The report couldn't be packed: ${String(e)}`);
    }
  }

  /** Set Log Level... (logsActions.ts): how much Stroma writes into its log. */
  function pickLogLevel() {
    quick = {
      placeholder: 'Select log level',
      active: output.level,
      items: LEVELS.map(({ id, label }) => ({
        id,
        label,
        description: id === output.level ? 'Current' : undefined,
      })),
      onpick: ({ id }) => void output.setLevel(id as Level),
    };
  }

  /** The commands run from the palette, by id, newest first (commandsQuickAccess.ts: VS Code keeps 50). */
  let recentCommands = $state.raw<string[]>([]);
  const COMMANDS_KEPT = 50;
  const COMMANDS = '>';

  /** The box at the top by what is typed (VS Code's quick access: files, and commands after ">"): the mods of the
   *  open profile, or the commands. `modes`: the title bar's box, which says on top what it can do
   *  (workbench.action.quickOpenWithModes). On a tab without a game they are the
   *  games; with none in Stroma there are only commands. */
  function quickAccess(value: string, modes = false) {
    const inCommands = value.startsWith(COMMANDS) || !games.length;
    const ontype = (typed: string) => {
      if (typed.startsWith(COMMANDS) !== inCommands && games.length) quickAccess(typed, modes);
      else if (!inCommands && here) gameFolder.search(typed);
    };
    quick = inCommands ? { ...commandPicks(), value, ontype } : { ...modPicks(modes), value, prefix: '', ontype };
  }
  const openPalette = () => quickAccess(COMMANDS);

  /** The guide's rows show under the commands that match once this many letters are typed. */
  const GUIDE_FROM = 3;

  /** With no game open: the games, the pick opened as from Home. */
  function gamePicks(first: PickItem[]): QuickRequest {
    const items = (homeList?.map((g) => g.game) ?? games).map((g): PickItem => ({
      id: g.id,
      label: g.name,
      description: [g.profile, libraryIfTwo(g, games)].filter(Boolean).join(' · '),
      icon: 'layers',
    }));
    return {
      placeholder: 'Search your games by name (type > for commands)',
      noMatches: 'No matching games',
      find: (typed) =>
        typed
          ? bestFirst(typed, items)
          : [...first, ...(first.length ? items.map((g, i) => (i ? g : { ...g, separator: 'games' })) : items)],
      onpick: ({ id }) => {
        const game = games.find((g) => g.id === id);
        if (id === 'mode:go-to-mod') quickAccess('');
        else if (id === 'mode:command-palette') openPalette();
        else if (game) openFromHome(game);
      },
    };
  }

  function commandPicks(): QuickRequest {
    const items = paletteItems(commands, bindings, recentCommands);
    return {
      placeholder: 'Type the name of a command to run.',
      prefix: COMMANDS,
      noMatches: 'No matching commands',
      find: (typed) => {
        if (!typed) return items;
        const found = bestFirst(typed, items).map((item) => ({ ...item, separator: undefined }));
        const guide = typed.length < GUIDE_FROM ? [] : findInGuide(typed, true);
        return [...found, ...guide.map((row, i) => (i ? row : { ...row, separator: 'guide' }))];
      },
      onpick: ({ id }) => {
        if (id.startsWith(GUIDE_ROW)) return openGuide(id.slice(GUIDE_ROW.length));
        recentCommands = [id, ...recentCommands.filter((c) => c !== id)].slice(0, COMMANDS_KEPT);
        command(id).run();
      },
      onbutton: ({ id }) => {
        quick = null;
        openKeyboardShortcuts(id);
      },
    };
  }

  /** Search Guide...: the guide's pages, and what is in them as it is typed; the one picked opens in the guide's tab. */
  function searchGuide() {
    quick = {
      placeholder: 'Search the guide',
      noMatches: 'Nothing in the guide',
      find: (typed) => findInGuide(typed),
      onpick: ({ id }) => openGuide(id.slice(GUIDE_ROW.length)),
    };
  }

  // --- Layout
  /** Whether the side bars show, kept apart for a game's tabs and for the others (Home, Release Notes): there they start
   *  hidden, as they have nothing to show, and opened they say that no game is open (#102). */
  interface SideParts {
    sidebar: boolean;
    secondary: boolean;
    /** The secondary side bar maximized (VS Code's setAuxiliaryBarMaximized, layout.ts): it takes the editor's place with
     *  the side bar and the panel hidden; this is what showed before, given back on Restore. Showing the side bar or the
     *  panel, or hiding the secondary side bar, restores first, as VS Code's setSideBarHidden / setPanelHidden do. */
    maximized: { sidebar: boolean; panel: boolean } | null;
  }
  const gameParts = $state<SideParts>({ sidebar: true, secondary: false, maximized: null });
  const plainParts = $state<SideParts>({ sidebar: false, secondary: false, maximized: null });
  const sideParts = $derived(gameTab === undefined ? plainParts : gameParts);
  /** The side bar's open container (src/lib/views.ts). */
  let sideView = $state('mods');
  /** The side bar's width: VS Code's default 300 and minimum 170 (sidebarPart.ts, layout.ts). */
  const SIDEBAR_DEFAULT = 300;
  const SIDEBAR_MIN = 170;
  /** The editor always keeps this much of the window when the side bar is dragged wider. */
  const EDITOR_ROOM = 600;
  let sidebarWidth = $state(SIDEBAR_DEFAULT);
  let windowWidth = $state(window.innerWidth);

  // The secondary side bar right of the editor (VS Code's auxiliary bar, auxiliaryBarPart.ts): starts hidden, at least
  // 170 px wide as the side bar; the editor keeps EDITOR_ROOM when either side bar is dragged wider.
  /** Shows `node` as the element's only child (a drag image made outside Svelte). */
  const holds = (node: HTMLElement) => (box: HTMLElement) => {
    if (box.firstChild !== node) box.replaceChildren(node);
  };

  const SECONDARY_DEFAULT = 300;
  /** Its width as it is kept: the default stands for {@link secondaryRoom}. */
  let secondaryWidth = $state(SECONDARY_DEFAULT);
  /** Until the user drags it: a mod's page reads better with more than VS Code's 300, where the window has it (#130). */
  const secondaryRoom = $derived(windowWidth >= 1500 ? 420 : SECONDARY_DEFAULT);
  const secondaryShown = $derived(secondaryWidth === SECONDARY_DEFAULT ? secondaryRoom : secondaryWidth);
  /** A list and a page fit side by side (Stroma's window can be 960 wide). */
  const roomBeside = $derived(windowWidth - (sideParts.sidebar ? sidebarWidth : 0) >= 750);
  function maximizeSecondary(on: boolean) {
    if (on === !!sideParts.maximized) return;
    openedLarge = false;
    if (on) {
      sideParts.maximized = { sidebar: sideParts.sidebar, panel: panelVisible };
      sideParts.sidebar = false;
      panelVisible = false;
      sideParts.secondary = true;
      void tick().then(() => focusPart('secondary'));
    } else {
      const was = sideParts.maximized!;
      sideParts.maximized = null;
      sideParts.sidebar ||= was.sidebar;
      panelVisible ||= was.panel;
    }
  }
  $effect(() => {
    if (sideParts.maximized && (sideParts.sidebar || panelVisible || !sideParts.secondary)) maximizeSecondary(false);
  });

  // The panel under the editor (#24): VS Code's starts hidden, 300 px, at least 77 (panelPart.ts, measured live); the
  // editor keeps at least EDITOR_MIN_HEIGHT above it when it is dragged taller.
  const PANEL_DEFAULT = 300;
  const PANEL_MIN = 77;
  const EDITOR_MIN_HEIGHT = 100;
  let panelVisible = $state(false);
  let panelHeight = $state(PANEL_DEFAULT);
  let panelMaximized = $state(false);
  let panelAlignment = $state<PanelAlignment>('center');
  /** Where the panel is; left or right it is a column beside the editor, `panelWidth` wide (at least 300). */
  let panelPosition = $state<UiState['panel-position']>('bottom');
  const PANEL_MIN_WIDTH = 300;
  let panelWidth = $state(PANEL_MIN_WIDTH);
  const panelAcross = $derived(panelPosition === 'bottom' || panelPosition === 'top');
  /** Maximize Panel's place: VS Code's for a centred panel or one that isn't at the bottom (layoutActions.ts). */
  const canMaximize = $derived(panelAlignment === 'center' || panelPosition !== 'bottom');
  let bodyHeight = $state(0);

  // --- The body's grid (VS Code's workbench grid, layout.ts): the parts as columns, mirrored with the side bar on the
  // right; the panel under the columns its alignment covers (center: the editor's; left / right: out to that side;
  // justify: all; never the activity bar's), the columns it doesn't cover running down past it. Maximized, it takes
  // the editor's place.
  const grid = $derived.by(() => {
    const cols = [
      activityBarVisible && 'act',
      sideParts.sidebar && 'side',
      's1',
      'ed',
      sideParts.secondary && 's2',
      sideParts.secondary && 'aux',
    ].filter((c) => c !== false);
    if (sidebarRight) cols.reverse();
    // (left or right of the editor: a column of its own, with its sash between it and the editor)
    if (panelVisible && !panelMaximized && !panelAcross) {
      const at = cols.indexOf('ed');
      cols.splice(
        panelPosition === 'left' ? at : at + 1,
        0,
        ...(panelPosition === 'left' ? ['pan', 'hs'] : ['hs', 'pan']),
      );
    }
    const ed = cols.indexOf('ed');
    const covered = (i: number) =>
      cols[i] !== 'act' &&
      (i === ed ||
        panelAlignment === 'justify' ||
        (panelAlignment === 'left' && i < ed) ||
        (panelAlignment === 'right' && i > ed));
    const split = panelVisible && !panelMaximized && panelAcross;
    const rows = !split ? ['top'] : panelPosition === 'top' ? ['pan', 'hs', 'top'] : ['top', 'hs', 'pan'];
    const cell = (row: string, c: string, i: number) =>
      row === 'top'
        ? panelVisible && panelMaximized && c === 'ed'
          ? 'pan'
          : sideParts.maximized && (c === 'ed' || c === 's2')
            ? 'aux'
            : c
        : covered(i)
          ? row
          : c;
    // (beside the activity bar the panel keeps the gap that the side bar, joined to it, doesn't: measured live)
    const act = cols.indexOf('act');
    const nextToActivity = act >= 0 && split && covered(act + (sidebarRight ? -1 : 1));
    // Where the sashes meet (gridview.ts links each sash's ends to the crossing sashes, measured live): the panel's,
    // across, ends on the vertical sash beside the columns it covers; a covered vertical sash ends on the panel's.
    const corners: Partial<Record<SashId, { start?: SashId; end?: SashId }>> = {};
    if (split) {
      const span = cols.flatMap((c, i) => (covered(i) ? [i] : []));
      const crossing = (c: string | undefined) => (c === 's1' || c === 's2' ? c : undefined);
      corners.hs = { start: crossing(cols[span[0] - 1]), end: crossing(cols[span[span.length - 1] + 1]) };
      for (const i of span) {
        const c = crossing(cols[i]);
        if (c) corners[c] = panelPosition === 'top' ? { start: 'hs' } : { end: 'hs' };
      }
    }
    return {
      corners,
      areas: rows.map((row) => `"${cols.map((c, i) => cell(row, c, i)).join(' ')}"`).join(' '),
      columns: cols.map((c) => (c === 'ed' ? 'minmax(0, 1fr)' : 'auto')).join(' '),
      rows: rows.map((r) => (r === 'top' ? 'minmax(0, 1fr)' : 'auto')).join(' '),
      panelGap: nextToActivity ? (sidebarRight ? 'right' : 'left') : null,
    };
  });
  /** The sashes between the parts, for their corners: the side bar's, the panel's, the secondary side bar's. */
  type SashId = 's1' | 'hs' | 's2';
  let sashNodes = $state<Partial<Record<SashId, HTMLElement>>>({});
  const crossing = (id: SashId, at: 'start' | 'end') => {
    const other = grid.corners[id]?.[at];
    return other ? sashNodes[other] : undefined;
  };
  const output = new OutputState();
  onMount(() => output.follow());
  /** The games in the Output view's channel list: those with a log, and those running, which get one. */
  const loggedGames = $derived(games.filter((g) => [...output.games, ...running, output.channel].includes(g.id)));
  $effect(() => {
    void [games, runs];
    void output.findGames();
    if (!games.some((g) => g.id === untrack(() => output.channel))) output.channel = STROMA;
  });
  // The log of the game picked there is read while it shows, on and on while the game runs, and once more at its end.
  $effect(() => {
    const game = output.channel;
    if (game === STROMA || !viewShowing('output')) return;
    void untrack(() => output.readGame(game));
    if (!running.includes(game)) return;
    const reading = setInterval(() => void output.readGame(game), 1000);
    return () => clearInterval(reading);
  });
  let outputView = $state<OutputView>();
  let outputFilter = $state<HTMLInputElement>();
  /** The Output view is narrow: its filter is at its top, not in its title (OutputView.svelte). */
  let outputNarrow = $state(false);

  /** Shows or hides the panel; shown by a command, the focus goes into its view (VS Code's toggle does that). */
  async function setPanel(visible: boolean) {
    panelVisible = visible;
    if (!visible) panelMaximized = false;
    else if (shownViews(shownView('panel')).includes('output')) {
      await tick();
      outputView?.focus();
    }
  }

  /** Opens a web page in the browser (open_link opens web addresses only). */
  const openLink = (url: string) => void call('open_link', { url });

  // --- Where the views are (VS Code's view containers, src/lib/views.ts): the side bar's containers are the activity
  // bar's items, the panel's and the secondary side bar's are their tabs; each part shows one. A tab, an item or a
  // pane's header drags (lib/viewdrag.svelte.ts) to another part, along its own, or onto a container's content.
  const VIEW_LABELS: Record<string, string> = { output: 'Output', mod: 'Mod' };
  /** A moved view's activity bar icon (VS Code's: the view's own). */
  const VIEW_ICONS: Record<string, string> = { output: 'output', mod: 'extensions' };
  /** The view's command, whose shortcut its activity bar item names ("Output (Ctrl+Shift+U)"). */
  const VIEW_COMMANDS: Record<string, string> = {
    output: 'output',
    explorer: 'explorer',
    mods: 'mods-view',
    downloads: 'downloads-view',
    conflicts: 'conflicts-view',
    plugins: 'plugins-view',
    saves: 'saves-view',
    tools: 'tools',
    collections: 'collections',
  };
  /** What a view shows of a game, for the words in its place while none is open. */
  const NO_GAME: Record<string, string> = {
    explorer: 'its folder as the game sees it',
    mods: 'its profiles',
    downloads: 'its downloads',
    conflicts: "which of its mods get in each other's way",
    plugins: 'its plugins',
    saves: 'its saves and settings',
    tools: 'its tools',
    collections: 'its collections on Nexus Mods',
    download: 'a download of it',
    mod: 'its mods',
  };
  const BUILT_IN_ITEMS: Record<string, { label: string; icon: string }> = {
    explorer: { label: 'Explorer', icon: 'files' },
    mods: { label: 'Mods', icon: 'layers' },
    downloads: { label: 'Downloads', icon: 'cloud-download' },
    conflicts: { label: 'Conflicts', icon: 'git-compare' },
    plugins: { label: 'Plugins', icon: 'list-ordered' },
    saves: { label: 'Saves & Settings', icon: 'save' },
    tools: { label: 'Tools', icon: 'debug-alt' },
    collections: { label: 'Collections', icon: 'extensions' },
  };
  /** The built-in containers that show a tree of their own, not sections. */
  const TREES = ['explorer', 'conflicts', 'plugins', 'saves', 'tools', 'collections'];
  let layout = $state<Layout>(defaultLayout());
  /** The container the panel and the secondary side bar show. */
  let viewActive = $state<Record<PanePart, string>>({ panel: 'output', secondary: 'mod' });
  /** A view that has something to show (a mod's page once it was opened). */
  const viewPresent = (id: string) => id !== 'mod' || modCard.opened;
  /** A container's views that show (a built-in one's sections with them, while a game is open). */
  const shownViews = (c: string) =>
    (layout.views[c] ?? []).filter((v) => (isMovable(v) ? viewPresent(v) : !!here || !isBuiltIn(c)));
  /** (Plugins only for a game that has some) */
  const containerPresent = (c: string) =>
    c === 'plugins' ? !!here && plugins.present : isBuiltIn(c) || shownViews(c).length > 0;
  /** A container's name: a built-in one's, else its first view's (a container takes its view's name). */
  const containerLabel = (c: string) =>
    BUILT_IN_ITEMS[c]?.label ?? VIEW_LABELS[c.replace(/-\d+$/, '')] ?? VIEW_LABELS[layout.views[c]?.[0]] ?? c;
  const partViews = (part: PanePart): Tab[] =>
    layout.order[part].filter(containerPresent).map((id) => ({ id, label: containerLabel(id) }));
  /** Where a view is. */
  const partOf = (view: string): Location => locationOf(layout, containerOf(layout, view));
  const partVisible = (at: Location) =>
    at === 'panel' ? panelVisible : at === 'secondary' ? sideParts.secondary : sideParts.sidebar;
  /** The container a part shows: its active one, or its first while that has nothing to show. */
  const shownView = (part: PanePart) => {
    const views = partViews(part);
    return views.find((v) => v.id === viewActive[part])?.id ?? views[0]?.id ?? '';
  };
  /** The side bar's: the open one while it is there, else Mods. */
  const sideShown = $derived(layout.order.sidebar.includes(sideView) && containerPresent(sideView) ? sideView : 'mods');
  /** The view shows now: its part shown, its container open there. */
  function viewShowing(view: string) {
    const c = containerOf(layout, view);
    const at = locationOf(layout, c);
    return partVisible(at) && (at === 'sidebar' ? sideShown === c : shownView(at) === c);
  }
  const activityItems = $derived(
    layout.order.sidebar.filter(containerPresent).map((id) => {
      const view = layout.views[id]?.[0] ?? '';
      const command = VIEW_COMMANDS[BUILT_IN_ITEMS[id] ? id : view];
      return BUILT_IN_ITEMS[id]
        ? {
            id,
            ...BUILT_IN_ITEMS[id],
            keybinding: command ? keyOf(command) : undefined,
            badge: here && id === 'downloads' ? updatesBadge : null,
          }
        : {
            id,
            label: containerLabel(id),
            icon: VIEW_ICONS[view] ?? 'window',
            keybinding: command ? keyOf(command) : undefined,
          };
    }),
  );
  /** Shows or hides the secondary side bar; opened by hand with nothing in it, it shows the mod list's active mod. */
  function toggleSecondary() {
    sideParts.secondary = !sideParts.secondary;
    if (!sideParts.secondary || partOf('mod') !== 'secondary' || partViews('secondary').length) return;
    modCard.opened = true;
    void tick().then(() => modCard.follow(modList?.activeMod()));
  }
  function hidePart(at: Location) {
    if (at === 'panel') void setPanel(false);
    else if (at === 'secondary') sideParts.secondary = false;
    else sideParts.sidebar = false;
  }
  /** Shows one of the side bar's own containers (they never leave it), then does `then` once it is on screen: the
   *  focus goes into it unless told otherwise, as VS Code's openViewlet(id, focus) does it. */
  async function showSide(id: string, then = () => focusSide(id)) {
    sideView = id;
    sideParts.sidebar = true;
    await tick();
    then();
  }
  /** Shows what an action or a message is about in the side bar: on a tab without a game its game's tab comes first. */
  const showGameSide = (id: string, then?: () => void) => {
    showGameTab();
    return showSide(id, then);
  };
  function showGameTab() {
    if (!here && current) openProfile(current.game.id, current.game.profile);
  }
  /** "Open <game>" in a view with no game open: back to the last game, the view there too. */
  function backToGame() {
    const [side, secondary] = [sideParts.sidebar, sideParts.secondary];
    showGameTab();
    gameParts.sidebar ||= side;
    gameParts.secondary ||= secondary;
  }
  function focusSide(id: string) {
    sideBar?.focus();
    const view = { explorer: gameFolderTree, conflicts: conflictsTree, saves: savesTree }[id];
    if (id === 'tools') tools.view?.focus();
    else if (id === 'plugins') plugins.view?.focus();
    else if (id === 'collections') collections.view?.focus();
    else view?.focus();
  }

  /** Opens a view where it is, showing its part and its pane (VS Code's openView); with `focus`, into the view. */
  // (from a window, that window closes: the Output is behind it)
  giveOutputOpener(async () => {
    modal = null;
    await openView('output', true);
  });
  async function openView(id: string, focus = false) {
    const c = containerOf(layout, id);
    const at = locationOf(layout, c);
    if (at === 'sidebar') {
      if (id === 'mod' && !viewShowing(id))
        sideBefore = { view: sideShown === c ? 'mods' : sideShown, shown: sideParts.sidebar };
      sideView = c;
      sideParts.sidebar = true;
    } else {
      viewActive[at] = c;
      if (at === 'panel') panelVisible = true;
      else sideParts.secondary = true;
    }
    if (sections[`view:${id}`] === false) sections = { ...sections, [`view:${id}`]: true };
    if (focus && id === 'output') {
      await tick();
      outputView?.focus();
    }
  }
  // The panel and the secondary side bar hide when their last view goes (dragged away:
  // paneCompositePart.ts onDidDeregister) and at start with none to show (layout.ts initLayoutState). Opened by hand
  // without a view, one stays, to drop a view into.
  const hadViews = { panel: true, secondary: true };
  $effect(() => {
    if (!restored) return;
    for (const at of ['panel', 'secondary'] as const) {
      const has = layout.order[at].some(containerPresent);
      if (hadViews[at] && !has)
        untrack(() => {
          if (at === 'secondary') gameParts.secondary = plainParts.secondary = false;
          else if (panelVisible) hidePart(at);
        });
      hadViews[at] = has;
    }
  });
  /** What is dropped (compositeBar.ts, viewPaneContainer.ts drops): moved and opened. */
  function moveView(dragged: ViewDragged, drop: ViewDrop) {
    if (drop.part === 'editor') {
      const [from, to] = [groups.find(dragged.group), groups.find(drop.group)];
      if (!to) return;
      const target = to.tabs.findIndex((t) => t.id === drop.target);
      // (`side` is null over what the group shows: into it, where it opens; not given on a strip: at the end)
      const at = target >= 0 ? target + (drop.before ? 0 : 1) : drop.side === undefined ? to.tabs.length : undefined;
      if (dragged.open) groups.openedIn(to, dragged.open, { side: drop.side, at });
      // (a moved preview is kept, as VS Code's: checked live 2026-12-15)
      else if (from)
        groups.dropped(from, to, dragged.kind === 'group' ? null : dragged.id, {
          side: drop.side,
          at,
          copy: drop.copy,
        });
      groupHost.focus();
      return;
    }
    const was = layout;
    if (dragged.kind === 'group' || dragged.kind === 'new') return;
    const views = dragged.kind === 'view' ? [dragged.id] : movableViews(layout, dragged.id);
    if (drop.part === 'pane') layout = moveViews(layout, views, drop.container ?? '', drop.target, drop.before);
    else {
      const to: Location = drop.part === 'activity' ? 'sidebar' : drop.part;
      layout =
        dragged.kind === 'container'
          ? moveContainer(layout, dragged.id, to, drop.target, drop.before)
          : newContainer(layout, dragged.id, to, drop.target, drop.before);
    }
    if (layout === was || (dragged.kind === 'container' && isBuiltIn(dragged.id))) return;
    const shown = views.find(viewPresent);
    if (shown) void openView(shown);
  }
  viewDrag.onmove = moveView;
  /** The drop overlay glides once it has been placed (VS Code adds its transition a tick later: no first slide). */
  const settled = (node: HTMLElement) => void setTimeout(() => node.classList.add('moving'));
  viewDrag.onopen = (id, part, group) => {
    if (part === 'editor') groups.show(id, groups.find(group));
    else if (part === 'activity') {
      sideView = id;
      sideParts.sidebar = true;
    } else if (part !== 'pane') viewActive[part] = id;
  };
  /** The side bar's own containers stay on the activity bar; nothing drops onto its own content. */
  viewDrag.takes = (dragged, part, container) => {
    if (dragged.kind === 'container' && isBuiltIn(dragged.id)) return part === 'activity';
    if (part === 'pane') return !!container && !(dragged.kind === 'container' && container === dragged.id);
    return true;
  };
  viewDrag.groupTakes = (dragged, group, copy) => {
    const [from, to] = [groups.find(dragged.group), groups.find(group)];
    if (dragged.open) return !!to;
    return !!from && !!to && groups.takes(from, to, dragged.kind === 'group' ? null : dragged.id, copy);
  };
  /** View: Reset View Locations (layoutActions.ts): every view back where it starts. */
  function resetViewLocations() {
    layout = defaultLayout();
    viewActive = { panel: 'output', secondary: 'mod' };
    if (!isBuiltIn(sideView)) sideView = 'mods';
  }

  // --- How the app was left (State.toml, issue #20): read at start, written shortly after any of it changes
  let sections = $state<Record<string, boolean>>({});
  let hiddenSections = $state<string[]>([]);
  const DOWNLOAD_SORTS: { id: DownloadsSort; label: string }[] = [
    { id: 'name', label: 'Name' },
    { id: 'newest', label: 'Newest First' },
    { id: 'size', label: 'Size' },
  ];
  let downloadsSort = $state<DownloadsSort>('name');
  /** What is typed in the Downloads view's search (kept while the side bar is hidden). */
  let downloadsQuery = $state('');
  /** What was explained once, by name. */
  let explained = $state.raw<string[]>([]);
  /** Which mod wins, said once under the list, the first time its order decides it (#125). */
  const ORDER_EXPLAINED = 'conflict-order';
  const losesFirst = $derived(
    explained.includes(ORDER_EXPLAINED) || !inLoadOrder(list.sort) ? undefined : losesByOrder(conflicts, OUTPUT),
  );
  /** Said once after an import, in the other manager's words (#125): what goes by another name here. */
  const CAME_OVER = 'came-over';
  let cameOver = $state.raw<{ game: string; from: string } | null>(null);
  function cameOverExplained() {
    cameOver = null;
    explained = [...explained, CAME_OVER];
    focusContent();
  }
  function orderExplained() {
    explained = [...explained, ORDER_EXPLAINED];
    focusContent();
  }
  let statusBarVisible = $state(true);
  let hiddenStatusItems = $state<string[]>([]);
  let titleBar = $state<TitleBarShown>({
    'menu-bar': true,
    'command-center': true,
    navigation: true,
    'layout-controls': true,
    'hidden-layout-controls': [],
  });
  let activityBarVisible = $state(true);
  /** The side bar (with the activity bar) right of the editor; the secondary side bar then on the left. */
  let sidebarRight = $state(false);
  let palettePlace = $state<{ top: number; centre: number } | null>(null);
  let modalPlace = $state<ModalPlace>();
  /** The tabs as they were left, until the games are known (then they replace the default tabs once). */
  let savedTabs: {
    tabs: string[];
    active: string;
    names: Record<string, string>;
    groups?: TabGroupsState;
  } | null = null;
  /** Nothing is written before what was saved has been read (it would overwrite it with the defaults). */
  let restored = $state(false);
  /** Bumped when the find history changes (it isn't reactive itself). */
  let searches = $state(0);
  /** Writes are this long after the last change: a drag doesn't write on every frame. */
  const SAVE_DELAY_MS = 500;

  /** This build's version, and the one that ran last (State.toml): a major or minor change opens the release notes. */
  let appVersion = $state('');
  let lastVersion: string | undefined;
  /** No version ran before with this user data: a new install (VS Code: its storage's isNew). */
  let firstStart = false;
  /** The first start's card; Help > Get Started opens it again. */
  const welcome: Welcome = new Welcome({
    setups: () => call<OtherSetup[]>('other_setups'),
    candidates: () => call<Candidate[]>('game_candidates'),
    known: () => call<string[]>('known_games'),
    add: (game) => addFound(game.appId),
    plan: (setup) => otherManagers.plan(setup),
    bring: async (setup, game, profiles) => {
      const done = await otherManagers.bring(setup, game, profiles, () => welcome.shown);
      // (their own list, as they left it)
      if (done && !done.stopped && done.main) openProfile(game.id, done.main);
      return done;
    },
    moveInstead: (setup) => void otherManagers.into(setup),
    cancel: (id) => operations.cancel(id),
  });
  /** On the first start: the libraries already on this PC's drives (a reinstall, or brought from another PC) come in, and
   *  without a game in them the card asks for the first one. */
  async function welcomed() {
    if (!firstStart) return;
    await findLibraries(true);
    await refresh();
    if (!games.length) welcome.open();
  }

  async function restoreUiState(moved?: [string, string][] | null) {
    appVersion = await getVersion().catch(() => '');
    const ui = await call<UiState>('ui_state');
    if (ui) {
      sidebarWidth = ui['side-bar-width'];
      gameParts.sidebar = ui['side-bar-visible'];
      plainParts.sidebar = ui['without-game']['side-bar-open'];
      plainParts.secondary = ui['without-game']['secondary-side-bar-open'];
      sidebarRight = ui['side-bar-position'] === 'right';
      sideView = ui['side-bar-view'];
      panelVisible = ui['panel-visible'];
      panelHeight = ui['panel-height'];
      panelAlignment = ui['panel-alignment'];
      panelPosition = ui['panel-position'];
      panelWidth = ui['panel-width'];
      panelMaximized = ui['panel-maximized'] && canMaximize;
      gameParts.secondary = ui['secondary-side-bar'].visible;
      secondaryWidth = ui['secondary-side-bar'].width;
      const before = ui['secondary-side-bar'].maximized;
      if (before && gameParts.secondary && !gameParts.sidebar && !panelVisible)
        gameParts.maximized = { sidebar: before['side-bar'], panel: before.panel };
      layout = restoreLayout({
        order: { sidebar: ui.views['side-bar'], panel: ui.views.panel, secondary: ui.views['secondary-side-bar'] },
        views: ui.views.containers ?? {},
      });
      titleBar = ui['title-bar'];
      activityBarVisible = ui['activity-bar'].visible;
      sections = ui.sections;
      hiddenSections = ui['hidden-sections'];
      downloadsSort = DOWNLOAD_SORTS.find((s) => s.id === ui['downloads-sort'])?.id ?? 'name';
      explained = ui.explained ?? [];
      statusBarVisible = ui['status-bar'].visible;
      zoomLevel = ui['zoom-level'] ?? 0;
      hiddenStatusItems = ui['status-bar']['hidden-items'];
      palettePlace = ui.palette ?? null;
      modalPlace = ui.modal;
      findHistory.restore(ui['find-history']);
      recentProfiles = ui.recent;
      recentCommands = ui['recent-commands'] ?? [];
      homeOrder = ui['home-order'];
      pageNamesOffered = ui['page-names-offered'] ?? [];
      listState = ui['mod-list'];
      compareState = ui.compare;
      browse.restore(ui['nexus-browse'], ui['nexus-per-page']);
      // (0.11 saved its columns before there were notes: the new one shows, as it does for everyone)
      if (ui['last-version']?.startsWith('0.11.') && !listState.columns.includes('notes'))
        listState.columns = toggleColumn(shownColumns(listState.columns), 'notes');
      if (ui.tabs)
        savedTabs = {
          tabs: ui.tabs,
          active: ui['active-tab'] ?? '',
          names: ui['tab-names'] ?? {},
          groups: ui['tab-groups'],
        };
      lastVersion = ui['last-version'];
      firstStart = !lastVersion;
      appUpdate.reminderShown = ui['outdated-build-reminder-shown'];
      modUpdates.checked = ui['mod-updates'] ?? {};
      reshade.told = ui['reshade-told'];
      notifications.doNotDisturb = ui.notifications['do-not-disturb'];
    }
    // (games whose move was cut short and is done now: what was saved by their ids goes with them)
    for (const [old, id] of moved ?? []) {
      const names = Object.entries(savedTabs?.names ?? {}).map(([tab, name]) => [movedTabId(tab, old, id), name]);
      if (savedTabs)
        savedTabs = {
          tabs: savedTabs.tabs.map((tab) => movedTabId(tab, old, id)),
          active: movedTabId(savedTabs.active, old, id),
          names: Object.fromEntries(names),
          groups: savedTabs.groups && {
            ...savedTabs.groups,
            open: savedTabs.groups.open.map((g) => ({
              ...g,
              tabs: g.tabs.map((tab) => movedTabId(tab, old, id)),
              shown: movedTabId(g.shown, old, id),
            })),
          },
        };
      followGame(old, id);
    }
    await loadSettings();
    findHistory.onchange = () => searches++;
    restored = true;
  }

  $effect(() => {
    void searches; // (the find history changed)
    const groupsLeft = groups.saved(shownIn);
    const ui: UiState = {
      'side-bar-width': sidebarWidth,
      'side-bar-visible': gameParts.sidebar,
      'without-game': { 'side-bar-open': plainParts.sidebar, 'secondary-side-bar-open': plainParts.secondary },
      'side-bar-position': sidebarRight ? 'right' : 'left',
      'side-bar-view': sideView,
      'panel-visible': panelVisible,
      'panel-height': panelHeight,
      'panel-maximized': panelMaximized,
      'panel-alignment': panelAlignment,
      'panel-position': panelPosition,
      'panel-width': panelWidth,
      'secondary-side-bar': {
        visible: gameParts.secondary,
        width: secondaryWidth,
        maximized: gameParts.maximized
          ? { 'side-bar': gameParts.maximized.sidebar, panel: gameParts.maximized.panel }
          : undefined,
      },
      views: (({ order, views }) => ({
        'side-bar': order.sidebar,
        panel: order.panel,
        'secondary-side-bar': order.secondary,
        containers: views,
      }))(savedLayout(layout)),
      'title-bar': titleBar,
      'activity-bar': { visible: activityBarVisible },
      'mod-list': $state.snapshot(listState),
      compare: $state.snapshot(compareState),
      'nexus-browse': browse.saved(),
      'nexus-per-page': browse.perPage,
      sections,
      'hidden-sections': hiddenSections,
      'downloads-sort': downloadsSort,
      explained,
      'zoom-level': zoomLevel,
      'status-bar': { visible: statusBarVisible, 'hidden-items': hiddenStatusItems },
      tabs: [...new Set(groups.tabs.map((t) => shownIn(t.id)))],
      'active-tab': shownIn(activeTab),
      ...(groupsLeft ? { 'tab-groups': groupsLeft } : {}),
      'tab-names': Object.fromEntries(groups.tabs.filter((t) => collections.tabs[t.id]).map((t) => [t.id, t.label])),
      ...(palettePlace ? { palette: palettePlace } : {}),
      ...(modalPlace ? { modal: modalPlace } : {}),
      'find-history': findHistory.values(),
      'recent-commands': recentCommands,
      recent: recentProfiles,
      'home-order': homeOrder,
      'page-names-offered': pageNamesOffered,
      'mod-updates': modUpdates.checked,
      ...(reshade.told ? { 'reshade-told': reshade.told } : {}),
      ...(appVersion ? { 'last-version': appVersion } : {}),
      ...(appUpdate.reminderShown !== undefined ? { 'outdated-build-reminder-shown': appUpdate.reminderShown } : {}),
      ...(ownTheme ? { 'notice-colors': noticeColors(ownTheme, valuesOfBuiltIn(colorTheme)) } : {}),
      notifications: { 'do-not-disturb': notifications.doNotDisturb },
    };
    if (!restored || loading) return;
    unsavedUi = ui;
    const timer = window.setTimeout(saveUi, SAVE_DELAY_MS);
    return () => clearTimeout(timer);
  });
  /** The layout changed and isn't written yet (a change within SAVE_DELAY_MS of closing would be lost). */
  let unsavedUi: UiState | null = null;
  async function saveUi() {
    const ui = unsavedUi;
    unsavedUi = null;
    if (ui) await call('save_ui_state', { ui });
  }

  // --- Editor tabs
  /** Each group's strip of tabs, by its id. */
  const tabStrips = $state<Record<number, ReturnType<typeof EditorTabs>>>({});
  const editorTabs = $derived<ReturnType<typeof EditorTabs> | undefined>(tabStrips[groups.active.id]);
  let quickInput = $state<QuickInput>();
  const HOME: Tab = { id: 'home', label: 'Home', logo: true }; // (as VS Code's Welcome carries its product logo)
  /** Home is a browser's new tab page: any number of tabs show it (the first "home", the others "home:2", ...). */
  const isHome = (id: string) => id === HOME.id || id.startsWith(HOME.id + ':');
  /** Whether tab `id` is open. */
  const isOpen = (id: string) => groups.isOpen(id);
  function homeTab(): Tab {
    const idOf = (n: number) => (n === 1 ? HOME.id : `${HOME.id}:${n}`);
    let n = 1;
    while (isOpen(idOf(n))) n++;
    return { ...HOME, id: idOf(n) };
  }
  /** New Tab (+, Ctrl+N): Home in a new tab beside the one shown. */
  const newTab = () => {
    openTab(homeTab());
    void tick().then(() => focusContent());
  };
  /** View > Home: the Home tab shown, else the first one open, else a new one. */
  function showHome() {
    const open = isHome(activeTab) ? activeTab : tabs.find((t) => isHome(t.id))?.id;
    if (open) groups.active.shown = open;
    else newTab();
    void tick().then(() => focusContent());
  }
  /** This version's CHANGELOG section (built in), shown in the release notes tab. */
  const releaseNotes = $derived(appVersion ? changelogSection(CHANGELOG, appVersion) : null);

  // The reminder to update an outdated version (outdatedBuildReminder.ts): once this version is two months old (its
  // release date in the changelog; a development build has none), a banner says so when the window gets the focus.
  const builtOn = $derived(appVersion ? releaseDate(CHANGELOG, appVersion) : undefined);
  $effect(() => {
    if (!restored) return;
    const remind = () => appUpdate.remindIfDue();
    untrack(() => document.hasFocus() && remind());
    window.addEventListener('focus', remind);
    return () => window.removeEventListener('focus', remind);
  });
  // (turned off: a reminder showing goes)
  $effect(() => {
    if (!settings['update-show-outdated-build-reminder']) appUpdate.reminder = null;
  });
  $effect(() => appUpdate.followState());
  /** VS Code's "Release Notes: <version>" tab (releaseNotesEditor.ts; its product icon). */
  const RELEASE_NOTES = $derived<Tab>({ id: 'release-notes', label: `Release Notes: ${appVersion}`, logo: true });
  // --- The guide (GuidePage.svelte): one tab that turns to the page asked for, and Go Back / Go Forward through the pages
  // read. Its place among the tabs (State.toml, the history) says the page: guide:mods/conflicts.md
  const GUIDE_TAB: Tab = { id: 'guide', label: 'Guide', icon: 'book' };
  let guide = $state<{ file: string; to: string | null }>({ file: GUIDE_HOME, to: null });
  /** Opens the guide: at a place in it, or where it was left. */
  function openGuide(place?: string) {
    if (place) {
      const [file, to] = placeParts(place);
      guide = { file, to };
    }
    openTab(GUIDE_TAB);
  }
  /** A tab with what it shows. */
  const shownIn = (id: string) => (id === GUIDE_TAB.id ? GUIDE_ROW + guide.file : id);
  /** The tab of {@link shownIn}. */
  const tabOf = (shown: string) => (shown.startsWith(GUIDE_ROW) ? GUIDE_TAB.id : shown);

  /** A saved tab's id as this version knows it: the single "Mod List" tab of 0.1 became the shown profile's, the
   *  Welcome page (until 0.9) Home. */
  const savedTabId = (id: string) => {
    if (id === 'modlist' && current) return profileTabId(current.game.id, current.game.profile);
    return id === 'welcome' ? HOME.id : tabOf(id);
  };
  /** The active group's tabs. */
  const tabs = $derived(groups.active.tabs);
  /** The mod list is the open tab. */
  const listShown = $derived(!!current && activeTab === profileTab);
  // (another group is the active one, by a command or going back: the keyboard goes along)
  $effect(() => {
    void groups.active;
    void tick().then(() => document.activeElement?.closest(OTHER_GROUP) && focusContent());
  });
  // (what had the focus went with the tab before: the one shown now gets it)
  $effect(() => {
    void activeTab;
    void tick().then(() => nothingFocused() && focusContent());
  });
  /** The command center's text (VS Code's workspace name there): the active tab's game and profile, or the tab's own
   *  name for one without a game (Home, Release Notes). */
  const commandCenterLabel = $derived.by(() => {
    const game = views[activeTab]?.game;
    if (game) return `${game.name} · ${game.profile}`;
    return tabs.find((t) => t.id === activeTab)?.label ?? 'Search';
  });
  // The window's name in the taskbar and Alt+Tab: the open tab, then the game (windowTitle.ts:51 defaultWindowTitle).
  $effect(() => {
    const shown = views[activeTab]?.game;
    const tab = tabs.find((t) => t.id === activeTab);
    const parts = shown ? [shown.profile, shown.name] : [tab?.label, tab && here?.game.name];
    const title = [...parts, 'Stroma'].filter(Boolean).join(' - ');
    getCurrentWindow()
      .setTitle(title)
      .catch((e) => log.warn(`window title: ${e}`));
  });
  /** Each group's mod list, by its id. */
  const modListsShown = $state<Record<number, ModList>>({});
  const modList = $derived<ModList | undefined>(modListsShown[groups.active.id]);

  // At start, once the games and the saved state are known: the tabs as they were left (those whose game is still
  // there); with none, Home's tab when the setting says so (VS Code's startupPage.ts: only when no
  // editor was restored), else no tab (Home shows without one).
  let startedUp = false;
  $effect(() => {
    if (loading || !restored) return;
    untrack(() => {
      if (startedUp) return;
      startedUp = true;
      const saved = savedTabs;
      savedTabs = null;
      const isThere = (id: string) => games.some((g) => g.id === profileOf(id)?.game);
      const restoredTab = (id: string): Tab | null => {
        if (isHome(id)) return { ...HOME, id };
        if (profileOf(id)) return isThere(id) ? { id, label: '', icon: 'layers' } : null;
        if (id === RELEASE_NOTES.id) return releaseNotes ? RELEASE_NOTES : null;
        if (id === GUIDE_TAB.id) return GUIDE_TAB;
        if (id === DESIGNER_TAB.id) return DESIGNER_TAB;
        if (id === REPORT_TAB.id) return REPORT_TAB;
        return (
          fileTabs.restored(id, games) ??
          browse.restored(id, games) ??
          conflictTabs.restored(id, games) ??
          compareTabs.restored(id, games) ??
          importReports.restored(id, games) ??
          restores.restored(id, games) ??
          loot.restored(id, games) ??
          collections.restored(id, games, saved?.names[id])
        );
      };
      const read = saved?.tabs.find((id) => id.startsWith(GUIDE_ROW))?.slice(GUIDE_ROW.length);
      if (read && guidePage(read)) guide = { file: read, to: null };
      const restoredTabs = (ids: string[]) => [...new Set(ids.map(savedTabId))].flatMap((id) => restoredTab(id) ?? []);
      const left = saved?.groups;
      const open = left?.open.map((g) => ({ ...g, shown: savedTabId(g.shown) }));
      if (!left || !open || !groups.restore({ ...left, open }, restoredTabs)) {
        groups.active.tabs = restoredTabs(saved?.tabs ?? []);
        const active = saved && savedTabId(saved.active);
        groups.active.shown = active && isOpen(active) ? active : (tabs[0]?.id ?? '');
      }
      if (!groups.tabs.length && settings['startup-editor'] === 'home') newTab();
      // (after an update to a new major or minor version: its notes, as VS Code's ProductContribution)
      if (
        settings['update-show-release-notes'] &&
        lastVersion &&
        releaseNotes &&
        isMajorMinorUpdate(lastVersion, appVersion)
      )
        openTab(RELEASE_NOTES);
    });
  });

  // (a collection's and a game's Nexus Mods tab that came back with the start: read as they first show)
  $effect(() => {
    const shown = [...groups.others, groups.active].map((g) => g.shown);
    void [current?.game.id, nexusDomain];
    untrack(() => {
      for (const tab of shown) {
        collections.shown(tab);
        browse.shown(tab);
      }
    });
  });

  // A game gone (removed from Stroma): its profiles' tabs close (a game set up opens one: addGame).
  $effect(() => {
    if (loading) return;
    const ids = new Set(games.map((g) => g.id));
    untrack(() =>
      groups.tabs
        .filter((t) => {
          const game = profileOf(t.id)?.game ?? pairOf(t.id)?.game;
          return game !== undefined && !ids.has(game);
        })
        .forEach((t) => closeTab(t.id)),
    );
  });

  /** The file tab opened by a click in the Explorer: it shows without taking the focus. */
  let quietTab = $state<string | null>(null);
  $effect(() => {
    if (activeTab !== quietTab) quietTab = null;
  });
  /** Shows a tab, opening it if it isn't: which group takes it, and where, is the groups'. */
  function openTab(tab: Tab, preview = false) {
    quietTab = null;
    groups.open(tab, preview);
  }

  // --- Where the groups lie (lib/grouplayout.ts), in whole pixels; null: one fills the room
  let [editorWidth, editorHeight] = $state([0, 0]);
  const groupPlaces = $derived.by(() => {
    if (!groups.several || groups.maximized || !editorWidth || !editorHeight) return null;
    const room = { x: 0, y: 0, width: editorWidth, height: editorHeight };
    const { groups: rects, lines } = laidOut(groups.layout, room);
    const whole = ({ x, y, width, height }: Rect): Rect => {
      const [left, top] = [Math.round(x), Math.round(y)];
      return { x: left, y: top, width: Math.round(x + width) - left, height: Math.round(y + height) - top };
    };
    const sum = (of: number[]) => of.reduce((all, n) => all + n, 0);
    const key = (path: number[], after: number) => [...path, after].join('.');
    return {
      groups: new Map([...rects].map(([id, rect]) => [id, whole(rect)])),
      lines: lines.map((line) => {
        const { path, after, sizes, mins } = line;
        // (the lines of the branch around it, which it ends on)
        const [around, at] = [path.slice(0, -1), path.at(-1) ?? 0];
        return {
          ...line,
          rect: whole(line.rect),
          key: key(path, after),
          start: key(around, at - 1),
          end: key(around, at),
          at: Math.round(sum(sizes.slice(0, after + 1))),
          min: Math.min(sum(sizes), sum(mins.slice(0, after + 1))),
          max: Math.max(0, sum(sizes) - sum(mins.slice(after + 1))),
        };
      }),
    };
  });
  const groupSashes = $state<Record<string, HTMLElement | undefined>>({});
  /** The lines that are dragged (two at a corner) as they were before: what one pushed comes back when it is dragged back. */
  const linesFrom = new Map<string, GroupLine>();
  function dragLine(line: GroupLine & { key: string }, to: number) {
    const from = linesFrom.get(line.key) ?? line;
    linesFrom.set(line.key, from);
    const sizes = draggedTo(from, to);
    const all = sizes.reduce((sum, n) => sum + n, 0);
    groups.layout = resized(
      groups.layout,
      line.path,
      sizes.map((n) => n / all),
    );
  }
  // (what is dropped on a group is for what it shows)
  drag.onbeforedrop = (target) => {
    const group = groups.find(Number(target.closest<HTMLElement>('[data-group]')?.dataset.group));
    if (!group || group === groups.active) return;
    groups.activate(group);
    flushSync();
  };

  /** The tabs the user closed, the last one last (historyService.ts recentlyClosedEditors: at most 20). */
  let closedTabs = $state.raw<{ tab: Tab; at: number }[]>([]);
  /** Whether a closed tab still has something to show: its game is still in Stroma. */
  const hasGameStill = ({ id }: Tab) => {
    const game =
      profileOf(id)?.game ??
      pairOf(id)?.game ??
      collections.tabs[id]?.game ??
      browse.tabs[id] ??
      conflictTabs.tabs[id] ??
      importReports.tabs[id] ??
      restores.tabs[id] ??
      loot.tabs[id];
    return game === undefined || games.some((g) => g.id === game);
  };
  /** Reopen Closed Editor (Ctrl+Shift+T): the last tab closed, at its place. */
  function reopenTab() {
    const last = closedTabs.findLast(({ tab }) => !isOpen(tab.id) && hasGameStill(tab));
    if (!last) return;
    closedTabs = closedTabs.slice(Math.max(0, closedTabs.length - 20)).filter((c) => c !== last);
    const { tab, at } = last;
    if (tab.id.startsWith('file:') && !fileTabs.reopen(tab.id)) return reopenTab();
    groups.active.tabs = [...tabs.slice(0, at), tab, ...tabs.slice(at)];
    groups.active.shown = tab.id;
    void tick().then(() => focusContent());
  }
  /** Open Next and Previous Editor: on into the next group at the end of one. */
  function nextTab(by: -1 | 1) {
    groups.step(by);
    void tick().then(() => focusContent());
  }

  /** Whether tabs may close in these groups: what isn't saved, and isn't open in another one, is asked about. */
  const mayClose = (ids: string[], from: EditorGroup[]) => {
    const last = ids.filter((id) => !groups.all.some((g) => !from.includes(g) && g.has(id)));
    return leaveTexts(joined([fileTabs.unsavedTexts(last), modLists.unsavedTexts(last)]));
  };
  const keepClosed = (gone: { tab: Tab; at: number }[]) =>
    (closedTabs = [...closedTabs, ...gone.map((g) => ({ ...g, tab: { ...g.tab, dirty: false } }))]);
  const groupHost: GroupHost = {
    groups,
    closeGroups: (which, saved) => void closeGroups(which, saved),
    focus: () => void tick().then(() => focusContent()),
  };
  /** Closes groups with their tabs, or only their `saved` tabs: {@link GroupHost}. */
  async function closeGroups(which: EditorGroup[], saved = false) {
    const goes = (t: Tab) => !saved || !t.dirty;
    const ids = [...new Set(which.flatMap((g) => g.tabs.filter(goes).map((t) => t.id)))];
    if (!(await mayClose(ids, which))) return;
    for (const group of which) {
      keepClosed(group.tabs.flatMap((tab, at) => (goes(tab) ? [{ tab, at }] : [])));
      group.drop(group.tabs.filter(goes).map((t) => t.id));
      groups.emptied(group);
    }
    groupHost.focus();
  }
  /** Show Opened Editors: the active group's tabs to pick from, the one shown last first. */
  function pickOpened() {
    quick = {
      placeholder: 'Search open tabs by name',
      items: tabItems(editorTabs?.recent() ?? []),
      onpick: (item) => {
        groups.active.shown = item.id;
        groupHost.focus();
      },
    };
  }
  const tabItems = (of: Tab[]) =>
    of.map((t) => ({ id: t.id, label: t.label, description: t.description, icon: t.icon ?? 'home' }));
  /** Ctrl+Tab: the tabs in a list, the one shown before active, until Ctrl is let go; pressed again it moves on
   *  (editorActions.ts QuickAccessLeastRecentlyUsedEditorInGroupAction). */
  function recentTabs(by: -1 | 1) {
    if (quick?.whileCtrl) return quickInput?.step(by);
    const recent = editorTabs?.recent() ?? [];
    if (!recent.length) return;
    quick = {
      placeholder: '',
      title: 'Recent Tabs',
      hideInput: true,
      whileCtrl: true,
      items: tabItems(recent),
      active: (by > 0 ? recent[1] : recent.at(-1))?.id,
      onpick: (item) => {
        groups.active.shown = item.id;
        void tick().then(() => focusContent());
      },
    };
  }

  function closeTab(id: string) {
    if (!isOpen(id)) return;
    groups.close(id);
    delete sorts[id];
  }

  // --- Files in editor tabs (#78): lib/workbench/filetabs.svelte.ts; a closed tab's file goes, a tab's dot follows
  // its changes
  const fileTabs: FileTabs = new FileTabs({
    call,
    notify,
    get current() {
      return current;
    },
    ask: (request) => (quick = request),
    openTab(tab, preview) {
      modal = null;
      openTab(tab, preview);
      if (preview) quietTab = tab.id; // (before the effects: its editor leaves the focus alone)
    },
    renameTabs,
    mayChangeFiles: async (game, mod) => {
      const target = targetOf(current);
      const known = Object.values(views).find((v) => v.game.id === game);
      const its = target?.game === game ? target : known && { game, profile: known.game.profile };
      return !its || listLock.mayChangeFiles(its, [mod]);
    },
    ownOutput: (game) => (current?.game.id === game ? ownOutput(targetOf(current)!) : undefined),
    refresh,
  });

  // --- What Windows is told of the work: the PC stays awake, the taskbar button, a shutdown (lib/workbench/atwork.ts)
  const workNow = $derived(
    JSON.stringify(atWork(operations.all, progress.showing.length > 0, fileTabs.unsavedTexts().names)),
  );
  let workTold = '';
  let tellsWork = 0;
  // (at most every 150 ms, what is so by then: work that ends at once never shows, as in the status bar)
  $effect(() => {
    if (workNow === workTold || tellsWork) return;
    tellsWork = window.setTimeout(() => {
      tellsWork = 0;
      if (workNow === workTold) return;
      workTold = workNow;
      invoke('tell_work', { now: JSON.parse(workNow) }).catch((e) => log.warn(`tell_work: ${e}`));
    }, PROGRESS_DELAY);
  });

  // (the open tab's file is selected and in view in the Explorer, whatever has the focus: explorer.autoReveal,
  // explorerView.ts:497-509)
  const openFile = $derived(fileTabs.tabs[activeTab]?.file);
  // (values of their own: a mod switched reads the folder again, and mustn't take the selection back)
  const explorerShows = $derived(sideParts.sidebar && sideShown === 'explorer' && gameFolder.read?.state === 'there');
  const openGame = $derived(current?.game.id);
  $effect(() => {
    const file = openFile;
    if (!file || !explorerShows || (file.kind !== 'mod' && file.kind !== 'in-game') || file.game !== openGame) return;
    void untrack(async () => {
      const key = await gameFolder.rowOf(file.kind === 'mod' ? file.mod : null, file.path);
      await tick();
      if (key && openFile === file) gameFolderTree?.show(key);
    });
  });

  $effect(() => {
    const open = new Set(groups.tabs.map((t) => t.id));
    untrack(() => fileTabs.keep(open));
  });
  $effect(() => {
    void { ...fileTabs.dirty };
    untrack(() => {
      // (a preview typed in is kept, as VS Code's)
      for (const [id, dirty] of Object.entries(fileTabs.dirty)) if (dirty) groups.keep(id);
      groups.change((tabs) => fileTabs.dotted(tabs));
    });
  });

  /** The profiles opened, by tab id, most recent first (ui state `recent`): a profile tab shown goes first. */
  let recentProfiles = $state<string[]>([]);
  $effect(() => {
    const id = activeTab;
    if (profileOf(id))
      untrack(() => recentProfiles[0] !== id && (recentProfiles = [id, ...recentProfiles.filter((r) => r !== id)]));
  });
  // --- The Home page (#52, Home.svelte): the games, in its tab and where no tab is open
  let homeGames = $state<HomeGame[] | null>(null);
  /** The supported games found on this PC, offered while no game is managed. */
  let candidates = $state<Candidate[]>([]);
  /** The names of the games Stroma starts with mods (what an empty Home says). */
  let knownGames = $state<string[]>([]);
  /** The games in the user's own order, by id (ui state `home-order`). */
  let homeOrder = $state<string[]>([]);
  /** The games whose mods were offered their Nexus pages' names (once each). */
  let pageNamesOffered = $state<string[]>([]);
  const showsHome = (group: EditorGroup) => !loading && (isHome(group.shown) || !group.tabs.length);
  const homeShown = $derived(groups.all.some(showsHome));
  const homeList = $derived(homeGames && ordered(homeGames, settings['home-order'], homeOrder));

  async function loadHome() {
    const found = await call<HomeGame[]>('home');
    if (!found) return;
    homeGames = found;
    if (!found.length) {
      candidates = ((await call<Candidate[]>('game_candidates')) ?? []).filter((c) => c.supported && !c.managed);
      knownGames = (await call<string[]>('known_games')) ?? [];
    } else void storage.load(true); // (a game's menu names its library)
  }
  // (read as it shows, and while it does when the games or what runs change)
  $effect(() => {
    void [games, runs.length];
    if (homeShown) untrack(() => void loadHome());
  });

  /** How many of each game's mods have an update, by game: asked once a run, then as Downloads has the open
   *  game's (kept when another opens). */
  let updatesOf = $state<Record<string, number>>({});
  /** Update All Mods is a Premium account's: a free one gets each file on its page. */
  const canUpdateAll = () => !isRunning && !!nexus.account?.account?.premium && downloads.updatable.length > 0;
  /** The number of the open game's mods with an update, on Downloads' icon (extensionsViewlet.ts:1013 StatusUpdater). */
  const updatesBadge = $derived.by((): ActivityBadge | null => {
    const number = downloads.updatable.length;
    return number ? { kind: 'number', number, description: `${plural(number, 'mod')} to update` } : null;
  });
  const updatesAsked = new Set<string>();
  const countUpdates = (list: DownloadUpdate[]) => list.filter(isWaiting).length;
  $effect(() => {
    if (!homeShown || !nexus.account?.account) return;
    for (const { game } of homeGames ?? []) {
      if (!game.nexusDomain || updatesAsked.has(game.id)) continue;
      updatesAsked.add(game.id);
      invoke<DownloadUpdate[]>('download_updates', { game: game.id, fresh: false })
        // (Downloads may have read them meanwhile: its count is the newer)
        .then((list) => (updatesOf = { [game.id]: countUpdates(list), ...updatesOf }))
        .catch((e) => log.warn(`home, updates of ${game.name}: ${e}`));
    }
  });
  $effect(() => {
    const game = downloads.updatesGame;
    if (!game) return;
    updatesAsked.add(game);
    const updates = downloads.allUpdates;
    untrack(() => {
      updatesOf = { ...updatesOf, [game]: countUpdates(updates) };
      modUpdates.seen(game, updates);
    });
  });

  /** The mods' updates looked for by themselves (#81): lib/workbench/modupdates.svelte.ts */
  const modUpdates: ModUpdateCheck = new ModUpdateCheck({
    call,
    notify,
    get current() {
      return current;
    },
    ask: (request) => (quick = request),
    get games() {
      return games;
    },
    get on() {
      return restored && settings['check-mod-updates'];
    },
    get playing() {
      return runs.some((r) => !r.tool);
    },
    found: (game, updates) => {
      updatesAsked.add(game);
      updatesOf = { ...updatesOf, [game]: countUpdates(updates) };
      if (downloads.game === game && current?.game.id === game) void downloads.load();
    },
    show: (id) => {
      const game = games.find((g) => g.id === id);
      if (game) void attend(game, 'updates');
    },
  });
  $effect(() => modUpdates.start());
  // (another game, the switch turned on, or a game that ended: looked at once, for what is due)
  $effect(() => {
    void [games.map((g) => `${g.id}|${g.nexusDomain}`).join(), settings['check-mod-updates'], runs.length];
    untrack(() => void modUpdates.look());
  });

  // --- ReShade (#80): lib/workbench/reshade.svelte.ts
  const reshade: ReShade = new ReShade({
    call,
    core,
    notify,
    question: (question) => questions.ask(question),
    lock: listLock,
    get operations(): Operations {
      return operations;
    },
    get current() {
      return current;
    },
    ask: (request) => (quick = request),
    get games() {
      return games;
    },
    get running() {
      return isRunning;
    },
    get playing() {
      return runs.some((r) => !r.tool);
    },
    get looks() {
      return restored && settings['check-mod-updates'];
    },
    takeView,
    async show({ game, profile }) {
      if (current?.game.id !== game || current.game.profile !== profile) return;
      const mod = current.entries.find((e) => e.reshade);
      if (mod) await openMod(mod, 'reshade');
    },
  });
  $effect(() => reshade.start());
  $effect(() => {
    void [games.map((g) => g.id).join(), settings['check-mod-updates'], runs.length];
    untrack(() => void reshade.look());
  });
  // (its tab: read as it shows, and again with the list, and once the game has ended)
  const reshadeShown = $derived(viewShowing('mod') && modCard.tab === 'reshade' && !!modCard.mod?.reshade);
  $effect(() => {
    void [current?.entries, isRunning];
    if (reshadeShown) untrack(() => void reshade.read());
  });

  /** A game picked on Home: the Home tab it was picked on becomes the game's, as a browser tab goes to a page; one open
   *  already (without a profile asked for, the one shown last) is switched to, and that Home tab closes. */
  function openFromHome(game: Game, profile?: string) {
    const last = recentProfiles.find((id) => profileOf(id)?.game === game.id && isOpen(id));
    const id = (!profile && last) || profileTabId(game.id, profile ?? game.profile);
    const tab: Tab = { id, label: game.name, icon: 'layers' };
    const home = isHome(activeTab) && groups.active.has(activeTab) ? activeTab : null;
    if (!home) return openTab(tab);
    groups.active.tabs = groups.active.has(id)
      ? tabs.filter((t) => t.id !== home)
      : tabs.map((t) => (t.id === home ? tab : t));
    groups.active.shown = id;
  }

  /** Open in Storage: the window closes on the game. */
  function openFromStorage(game: Game) {
    modal = null;
    openFromHome(game);
  }

  /** Launch on Home: the game stays on Home unless a check finds something: then it is opened behind the card. */
  async function launchFromHome(game: Game) {
    await launchGame(game);
    if (gameCheck?.game.id === game.id) openFromHome(game);
  }

  async function reloadGames() {
    const list = await call<Game[]>('games');
    if (list) games = list;
  }

  /** A game opened from Home with its view read, for what comes next in it. */
  async function showFromHome(game: Game) {
    openFromHome(game);
    const id = activeTab;
    await showView(viewOf(id), id);
  }
  async function attend(game: Game, what: 'updates' | 'notes') {
    await showFromHome(game);
    if (what === 'updates') {
      void showGameSide('downloads');
      if (listLocked) downloads.tellLocked();
      return;
    }
    const noted = current?.entries.find((e) => e.updateNote);
    if (noted) await showInModList(noted.name);
  }

  /** Home's row for the Explorer's menu and keys of a game. */
  const homeRow = (game: Game): { location: LocatedFolder } => ({
    location: {
      place: { kind: 'game', game: game.id },
      name: game.name,
      path: `${game.library}\\${game.name}`,
      missing: false,
      count: null,
      children: [],
    },
  });
  const homeLaunchMenu = ({ game, profiles }: HomeGame): MenuEntry[] => {
    const cannot = running.includes(game.id) || !game.install;
    return [
      {
        label: 'Launch Profile',
        disabled: cannot || !game.supported,
        run: () => {},
        submenu: profiles.map((p) => ({
          label: p.name,
          run: () => void launchFromHome({ ...game, profile: p.name }),
        })),
      },
      {
        label: 'Set as Main Profile',
        run: () => {},
        submenu: profiles.map((p) => ({
          label: p.name,
          checked: p.main,
          run: () => !p.main && void setMainProfile(game.id, p.name),
        })),
      },
      ...vanillaEntries(ofGame, game),
      'separator',
      entryOf(ofGame.checkFiles, game),
      entryOf(ofGame.findFaulty, game),
      browseEntry(game, profiles.find((p) => p.main)?.name ?? game.profile),
    ];
  };
  /** A game's right-click menu on Home: the Storage page's, but for the sizes Home doesn't show; and what the game's
   *  tab offers of the game. */
  const homeMenu = ({ game, profiles }: HomeGame): MenuEntry[] =>
    (places.menu(homeRow(game)) ?? []).flatMap((e) =>
      typeof e === 'object' && e.label === 'Recount Sizes'
        ? [
            browseEntry(game, profiles.find((p) => p.main)?.name ?? game.profile),
            { label: "Choose Game's Color...", run: () => void showFromHome(game).then(chooseColor) },
            gameSettingsEntry(game),
          ]
        : [e],
    );
  const setHomeView = (view: SettingValues['home-view']) => void changeSetting('home-view', view);
  /** Custom starts from the order the games have now. */
  function setHomeOrder(order: SettingValues['home-order']) {
    if (order === 'custom' && !homeOrder.length) homeOrder = homeList?.map((g) => g.game.id) ?? [];
    void changeSetting('home-order', order);
  }

  // Back / forward through the tabs shown (the title bar's arrows).
  const history = new TabHistory();
  const isShown = ({ tab }: Place) => isOpen(tabOf(tab));
  $effect(() => {
    // (another game's tab: its mod is known once its list shows; a tab of no game leaves the card as it is)
    const waits = profileOf(activeTab) ? activeTab !== profileTab : !here || profileFor(activeTab) !== null;
    const open = modCard.opened && partVisible(partOf('mod'));
    const shown = open && viewShowing('mod') && (modCard.output || !!(modCard.mod ?? openDownload));
    const mod = waits ? null : shown ? modCard.place : '';
    history.visit({ tab: shownIn(activeTab), mod, group: groups.active.id }, modCard.passing, open && !shown);
  });
  const canGoBack = $derived(history.can(-1, isShown));
  const canGoForward = $derived(history.can(1, isShown));
  async function step(direction: -1 | 1) {
    if (!(await modCard.area.canLeave())) return;
    const place = history.step(direction, isShown);
    if (!place) return;
    const { tab } = place;
    const mod = place.mod && !modCard.has(place.mod) ? '' : place.mod;
    if (tab.startsWith(GUIDE_ROW)) guide = { file: tab.slice(GUIDE_ROW.length), to: null };
    groups.show(tabOf(tab), groups.find(place.group));
    history.isIn(groups.active.id);
    if (mod === null) return;
    modCard.passing = false;
    if (mod) {
      modCard.put(mod);
      modCard.opened = true;
      await openView('mod');
      const { name } = modCard;
      if (listShown && name !== undefined) void modList?.activate(name);
    } else if (viewShowing('mod')) hideMod();
  }
  /** Previous and Next through the list, for the page that has its place. */
  const modSteps = $derived(sideParts.maximized ? modCard.navigation(modList?.shownMods() ?? []) : undefined);
  const stepMod = (by: -1 | 1) => modSteps?.go(modSteps.current + by);
  /** What the side bar showed before the Mod view opened in it. */
  let sideBefore = { view: 'mods', shown: true };
  /** Before a mod was shown: its part shows what else it has, or goes. */
  function hideMod() {
    const at = partOf('mod');
    if (at === 'sidebar') {
      sideView = sideBefore.view;
      if (!sideBefore.shown) hidePart(at);
      return;
    }
    const other = partViews(at).find((v) => v.id !== containerOf(layout, 'mod'));
    if (other) viewActive[at] = other.id;
    else hidePart(at);
  }

  // --- Get Started (lib/workbench/getstarted.svelte.ts)
  const getStarted = new GetStarted({
    get game() {
      return current?.game ?? null;
    },
    get mods() {
      return mods.length;
    },
    get on() {
      return mods.filter((m) => m.enabled).map((m) => m.name);
    },
    get running() {
      return running;
    },
    get launched() {
      return explained.includes('launch');
    },
    setups: () => call<OtherSetup[]>('other_setups'),
    addGame: () => void addGame(),
    browse: () => command('browse-nexus').run(),
    installFile: () => command('install-mod').run(),
    importMods: (game) => void otherManagers.start(game),
    launch: () => command('launch-game').run(),
  });
  $effect(() => {
    if (activeTab !== profileTab || mods.length) return;
    void [current?.game.id, mods.length];
    untrack(() => void getStarted.look());
  });

  // --- Keyboard shortcuts (#22): the command table's keys with Keybindings.toml's entries over them
  let userKeybindings = $state.raw<UserKeybinding[]>([]);
  let keybindingsProblems = $state.raw<string[]>([]);
  let keybindingsEditor = $state<KeyboardShortcutsEditor>();
  /** Problems already told (each once, as Settings.toml's). */
  const toldProblems = new Set<string>();

  function takeKeybindings(view: { entries: UserKeybinding[]; problems: string[] }) {
    userKeybindings = view.entries;
    keybindingsProblems = view.problems;
  }
  // What doesn't fit in Keybindings.toml (the core's and the commands' and keys' it names): told once each, with the
  // button that opens the file.
  $effect(() => {
    for (const problem of [...keybindingsProblems, ...resolved.problems]) {
      if (toldProblems.has(problem)) continue;
      toldProblems.add(problem);
      notify('warning', problem, '', {
        label: 'Open Keyboard Shortcuts (TOML)',
        run: () => fileTabs.keybindings(),
      });
    }
  });
  onMount(() => {
    call<{ entries: UserKeybinding[]; problems: string[] }>('keybindings').then((v) => v && takeKeybindings(v));
  });
  $effect(() =>
    unlisten(
      listen<{ entries: UserKeybinding[]; problems: string[] }>('keybindings-changed', (e) =>
        takeKeybindings(e.payload),
      ),
    ),
  );

  /** A change from the Keyboard Shortcuts page, written to Keybindings.toml. */
  async function editKeybindings(change: KeybindingEdit) {
    const view = await call<{ entries: UserKeybinding[]; problems: string[] }>('edit_keybindings', { ...change });
    if (view) takeKeybindings(view);
  }

  /** The status bar's message (a chord waiting for its second key), as VS Code's status messages. */
  let statusMessage = $state('');
  let statusTimer = 0;
  const dispatcher = new ShortcutDispatcher((message, ms) => {
    statusMessage = message;
    clearTimeout(statusTimer);
    if (ms) statusTimer = window.setTimeout(() => (statusMessage = ''), ms);
  });

  /** Keyboard Shortcuts, at command `id` when one is asked for (the palette's gear). */
  async function openKeyboardShortcuts(id?: string) {
    modal = 'keybindings';
    if (!id) return;
    await tick();
    keybindingsEditor?.search(`@command:${id}`);
  }

  // A part hidden with the keyboard in it gives it to the open tab (layout.ts setSideBarHidden, setPanelHidden).
  $effect(() => {
    void [sideParts.sidebar, panelVisible, sideParts.secondary, statusBarVisible, activityBarVisible];
    void sideParts.maximized; // (a maximized side bar closed: the editor shows again only after it)
    void tick().then(() => !loading && nothingFocused() && focusContent());
  });

  const clickOnce = oneButton();
  /** Before what has the focus sees the key. */
  function chordKey(e: KeyboardEvent) {
    if (!dispatcher.waiting) return;
    if (dispatcher.dispatch(e, commands, bindings, modal !== null || installing.dialog !== null)) e.stopPropagation();
  }
  function windowKey(e: KeyboardEvent) {
    if (dispatcher.dispatch(e, commands, bindings, modal !== null || installing.dialog !== null)) return;
    if (!e.defaultPrevented && pressOf(e) === 'ctrl+a' && selectAllHere()) e.preventDefault();
  }
  // A menu that opened another tab gave the keyboard back to the tab it was for: what is open now takes it.
  $effect(() => {
    const open = activeTab;
    void tick().then(() => {
      const on = document.activeElement?.closest<HTMLElement>('[data-view-part="editor"] .tab');
      if (!on?.dataset.id || on.dataset.id === open) return;
      on.blur(); // (still being read, what is open takes it as soon as it shows)
      focusContent();
    });
  });

  let notificationsView = $state<Notifications>();
  /** The newest notification whose toast shows with a button. */
  const newestWithAction = () =>
    notifications.all.findLast((n) => notifications.toasts.includes(n.id) && n.actions?.length);

  $effect(textBoxMenus);

  /** The menu of a view's empty space: what the view itself can do (its title's buttons, and what makes a new row). */
  function blankMenu(view: string): MenuEntry[] {
    const of = (...ids: string[]) => ids.map((id) => menuEntry(command(id), bindings));
    if (!here) return [];
    const { game } = here;
    if (view === 'mods') return [...of('new-profile'), 'separator', ...of('refresh')];
    if (view === 'downloads')
      return [
        ...of('install-mod', 'resume-downloads'),
        'separator',
        ...of('open-downloads-folder'),
        'separator',
        ...of('refresh'),
      ];
    if (view === 'tools') return of('add-tool');
    if (view === 'plugins')
      return [
        ...of('undo-mod-list', 'redo-mod-list'),
        'separator',
        ...(plugins.list?.advised ? of('loot-messages') : []),
        ...of('refresh'),
      ];
    if (view === 'saves') return [{ label: 'Refresh', run: () => void loadSaves() }];
    if (view === 'conflicts')
      return [
        ...of('open-conflicts'),
        'separator',
        ...of('import-rules', 'clear-rules'),
        'separator',
        {
          label: 'Show Ignored Conflicts',
          checked: listState['show-ignored-conflicts'],
          run: () => (listState['show-ignored-conflicts'] = !listState['show-ignored-conflicts']),
        },
      ];
    if (view !== 'explorer') return [];
    return [
      {
        label: 'Reveal in File Explorer',
        disabled: !game.install,
        run: () => void call('reveal_location', { place: { kind: 'gameFolder', game: game.id } }),
      },
      {
        label: 'Copy Path',
        disabled: !game.install,
        run: () => game.install && void copyText(game.install),
      },
      'separator',
      ...entries(['refresh-explorer', 'collapse-explorer', 'expand-explorer']),
    ];
  }

  // --- Zoom and full screen (VS Code's: a level is a fifth larger, -8 to 8; window.zoomLevel)
  const MAX_ZOOM = 8;
  let zoomLevel = $state(0);
  $effect(() => {
    getCurrentWebview()
      .setZoom(1.2 ** zoomLevel)
      .catch((e) => log.warn(`zoom: ${e}`));
  });
  let fullScreen = $state(false);
  async function setFullScreen(on: boolean) {
    try {
      await getCurrentWindow().setFullscreen(on);
      fullScreen = on;
    } catch (e) {
      notify('error', `Couldn't change to full screen: ${e}`);
    }
  }

  // --- Commands
  const commands: Command[] = [
    // (a game is Stroma's workspace: VS Code's Open Folder key)
    { id: 'add-game', label: 'Add a Game...', icon: 'add', keys: ['Ctrl+K Ctrl+O'], run: addGame },
    // (a new tab is Home, where a game is picked; VS Code's New Text File key)
    { id: 'new-tab', label: 'New Tab', icon: 'add', keys: ['Ctrl+N'], run: newTab },
    { id: 'open-profile', label: 'Open Profile...', icon: 'layers', run: () => void pickProfile() },
    { id: 'add-library', label: 'Add Library...', icon: 'library', run: addLibrary },
    { id: 'find-libraries', label: 'Find Libraries', icon: 'search', run: () => findLibraries() },
    { id: 'storage', label: 'Open Storage', icon: 'database', inModal: true, run: openStorage },
    { id: 'back-up-all', label: 'Back Up All Games...', icon: 'archive', run: () => void storage.backUpAll() },
    { id: 'import-backup', label: 'Import Backup...', icon: 'archive', run: () => void storage.importBackup() },
    {
      id: 'import-setup',
      label: 'Import from Another Mod Manager...',
      icon: 'cloud-download',
      run: () => void otherManagers.start(),
    },
    {
      id: 'import-report',
      label: 'Show Import Report',
      icon: 'checklist',
      enabled: () => !!games.length,
      run: () => pickImportReport(),
    },
    {
      id: 'mods-to-restore',
      label: 'Show Mods to Restore',
      icon: 'history',
      enabled: () => !!current?.entries.some((e) => e.trouble?.kind === 'to-restore'),
      run: () => current && restores.show(current.game),
    },
    {
      // (VS Code's Run Without Debugging, Ctrl+F5)
      id: 'launch-game',
      label: 'Launch Profile',
      icon: 'play',
      keys: ['Ctrl+F5'],
      ...onTarget(ofGame.launch, () => here?.game),
    },
    {
      // (VS Code's Debug: Start Debugging runs the chosen configuration; F5 left unbound here: a stray press would
      // launch the game)
      id: 'run-tool',
      label: 'Tools: Run Chosen Tool',
      menuLabel: 'Run Chosen Tool',
      icon: 'debug-start',
      enabled: () => !!here && !tools.problem(tools.chosen),
      run: () => void tools.run(tools.chosen),
    },
    {
      // (Debug: Select and Start Debugging)
      id: 'select-and-run-tool',
      label: 'Tools: Select and Run...',
      menuLabel: 'Select and Run...',
      enabled: () => !!here,
      run: () => tools.selectAndRun(),
    },
    {
      // (Debug: Add Configuration...)
      id: 'add-tool',
      label: 'Tools: Add Tool...',
      menuLabel: 'Add Tool...',
      icon: 'add',
      enabled: () => !!here,
      run: () => void tools.add(),
    },
    {
      id: 'play-vanilla',
      label: 'Play Without Mods',
      also: 'Play Vanilla',
      icon: 'play-circle',
      ...onTarget(ofGame.playVanilla, () => here?.game),
    },
    {
      id: 'stop-waiting',
      label: 'Stop Waiting',
      icon: 'debug-stop',
      ...onTarget(ofGame.stopWaiting, () => here?.game),
    },
    {
      id: 'mods-outside',
      label: 'Toggle Loading Mods When Started Outside Stroma',
      also: 'Mods Outside Stroma',
      icon: 'plug',
      enabled: () => !!here && !isRunning && here?.game.outside !== 'unsupported',
      run: () => here && void storage.toggleOutside(here.game),
    },
    ...([true, false] as const).map((on) => {
      const label = on ? 'Set Up in Steam...' : 'Take Out of Steam...';
      const entry = () => {
        const [found] = here ? storage.steamEntry(here.game) : [];
        return typeof found === 'object' && found.label === label && !found.disabled ? found : null;
      };
      return {
        id: on ? 'set-up-in-steam' : 'take-out-of-steam',
        label,
        icon: 'plug',
        enabled: () => !!entry(),
        run: () => entry()?.run?.(),
      };
    }),
    {
      id: 'remove-game',
      label: 'Remove Game from Stroma...',
      icon: 'trash',
      ...onTarget(storage.removal, () => here?.game),
    },
    {
      id: 'check-game-files',
      label: 'Check Game Files',
      icon: 'verified',
      ...onTarget(ofGame.checkFiles, () => here?.game),
    },
    {
      id: 'find-faulty-mod',
      label: 'Find the Faulty Mod...',
      also: 'Bisect Mods',
      icon: 'search',
      ...onTarget(ofGame.findFaulty, () => here?.game),
    },
    {
      id: 'new-profile',
      label: 'New Profile...',
      icon: 'new-file',
      enabled: () => !!here,
      run: () => void newProfile(),
    },
    {
      id: 'set-main-profile',
      label: 'Set as Main Profile',
      icon: 'star',
      ...onTarget(ofProfile.setMain, openTarget),
    },
    {
      id: 'duplicate-profile',
      label: 'Duplicate Profile...',
      ...onTarget(ofProfile.duplicate, openTarget),
    },
    { id: 'lock-list', label: 'Lock This List', icon: 'lock', ...onTarget(ofProfile.lock, openTarget) },
    { id: 'edit-list', label: 'Edit This List', icon: 'unlock', ...onTarget(ofProfile.unlock, openTarget) },
    { id: 'rename-profile', label: 'Rename Profile...', ...onTarget(ofProfile.rename, openTarget) },
    { id: 'delete-profile', label: 'Delete Profile...', ...onTarget(ofProfile.delete, openTarget) },
    {
      id: 'compare-with-original',
      label: 'Compare with Original',
      icon: 'diff',
      ...onTarget(ofProfile.compareWithOriginal, openTarget),
    },
    {
      id: 'compare-profiles',
      label: 'Compare Profiles...',
      also: 'Diff',
      icon: 'diff',
      enabled: () => !!here && here.profiles.length > 1,
      run: pickCompared,
    },
    // (diffEditor.commands.ts and its contribution: the same words and keys)
    {
      id: 'next-change',
      label: 'Compare: Next Change',
      menuLabel: 'Next Change',
      keys: ['Alt+F5'],
      icon: 'arrow-down',
      enabled: () => !!comparison && differences(comparison.lists) > 0,
      run: () => comparePage?.goToChange(1),
    },
    {
      id: 'previous-change',
      label: 'Compare: Previous Change',
      menuLabel: 'Previous Change',
      keys: ['Shift+Alt+F5'],
      icon: 'arrow-up',
      enabled: () => !!comparison && differences(comparison.lists) > 0,
      run: () => comparePage?.goToChange(-1),
    },
    {
      id: 'swap-compared',
      label: 'Compare: Swap Left and Right Side',
      menuLabel: 'Swap Left and Right Side',
      icon: 'arrow-swap',
      enabled: () => !!compared,
      run: swapCompared,
    },
    {
      id: 'collapse-unchanged',
      label: 'Compare: Toggle Collapse Unchanged Mods',
      menuLabel: 'Collapse Unchanged Mods',
      icon: 'fold',
      enabled: () => !!compared,
      checked: () => !compareState.unchanged,
      run: () => {
        compareState.unchanged = !compareState.unchanged;
        compareTabs.open[activeTab] = [];
      },
    },
    {
      id: 'compare-one-list',
      label: 'Compare: Toggle One List', // (Toggle Inline View)
      menuLabel: 'One List',
      icon: 'list-flat',
      enabled: () => !!compared,
      checked: () => compareState['one-list'],
      run: () => (compareState['one-list'] = !compareState['one-list']),
    },
    {
      id: 'open-mod-list',
      label: 'Open Mod List',
      menuLabel: 'Mod List',
      icon: 'layers',
      enabled: () => hasGame,
      run: () => current && openProfile(current.game.id, current.game.profile),
    },
    { id: 'home', label: 'Home', icon: 'home', run: showHome },
    ...HOME_VIEWS.map(([id, label]) => ({
      id: `home-view-${id}`,
      label: `Home: View as ${label}`,
      run: () => setHomeView(id),
    })),
    ...LIST_VIEWS.map(([id, label]) => ({
      id: `mod-list-view-${id}`,
      label: `Mod List: View as ${label}`,
      run: () => void (listState.view = id),
    })),
    { id: 'mod-list-cards', label: 'Mod List: Toggle Groups on Cards', run: () => toggleLook('groups-on-cards') },
    { id: 'mod-list-headers', label: 'Mod List: Toggle Column Headers', run: () => toggleLook('column-headers') },
    {
      id: 'mod-list-hide-off',
      label: 'Mod List: Toggle Hiding Mods That Are Off',
      enabled: () => !!current,
      run: () => list.hideOff(!list.hidesOff),
    },
    { id: 'mod-list-reset-view', label: 'Mod List: Reset View', run: resetListView },
    ...HOME_ORDERS.map(([id, label]) => ({
      id: `home-order-${id}`,
      label: `Home: Order by ${label}`,
      run: () => setHomeOrder(id),
    })),
    { id: 'refresh', label: 'Refresh', run: refreshAll },
    {
      id: 'install-mod',
      label: 'Install Mod from File...', // (VS Code's Extensions: Install from VSIX...)
      enabled: () => !!here,
      run: () => installing.install(),
    },
    {
      id: 'new-mod',
      label: 'Mods: New Mod...',
      menuLabel: 'New Mod...',
      enabled: () => !!here && !isRunning,
      run: () => void showModList().then(() => modActions.newMod(null)),
    },
    {
      id: 'install-reshade',
      label: 'Mods: Install ReShade...',
      menuLabel: 'Install ReShade...',
      enabled: () => !!here && !isRunning && !here.entries.some((e) => e.reshade),
      run: () => void reshade.install(),
    },
    {
      id: 'update-all-mods',
      label: 'Mods: Update All Mods...', // (extensions.contribution.ts:777, Update All Extensions)
      menuLabel: 'Update All Mods...',
      enabled: () => !!here && canUpdateAll(),
      run: () => downloads.offerUpdates(),
    },
    {
      id: 'check-mod-updates',
      label: 'Mods: Check for Mod Updates',
      menuLabel: 'Check for Mod Updates',
      enabled: () => !!here && nexusDomain !== null,
      run: () => {
        void downloads.checkForUpdates();
        void reshade.look(true);
      },
    },
    {
      id: 'clean-up-unused',
      label: 'Mods: Clean Up Unused Mods...',
      menuLabel: 'Clean Up Unused Mods...',
      enabled: () => !!here && !isRunning,
      run: () => void modActions.cleanUpUnused(),
    },
    {
      id: 'rename-to-pages',
      label: 'Mods: Rename Mods to Their Nexus Pages...',
      menuLabel: 'Rename Mods to Their Nexus Pages...',
      enabled: () => !!here,
      run: () => void modActions.renameToPages(),
    },
    {
      id: 'track-installed',
      label: 'Nexus Mods: Track All Installed Mods',
      menuLabel: 'Track All Installed Mods',
      enabled: () => !!here && downloads.tracked !== null,
      run: () => void downloads.trackAllInstalled(),
    },
    {
      id: 'open-mods-folder',
      label: 'Mods: Open Mods Folder',
      menuLabel: 'Open Mods Folder',
      enabled: () => !!here,
      run: () => void call('reveal_mods', { game: here?.game.id, names: [] }),
    },
    {
      id: 'resume-downloads',
      label: 'Downloads: Resume Paused Downloads',
      menuLabel: 'Resume Paused Downloads',
      enabled: () => operations.anyPaused,
      run: operations.resumeAll,
    },
    {
      id: 'open-downloads-folder',
      label: 'Downloads: Open Downloads Folder',
      enabled: () => !!here,
      run: () => void call('open_downloads_folder', { game: here?.game.id }),
    },
    {
      id: 'change-downloads-folder',
      label: 'Downloads: Change Downloads Folder...',
      menuLabel: 'Change Downloads Folder...',
      enabled: () => !!here,
      run: () => downloads.chooseFolder(),
    },
    {
      id: 'reset-downloads-folder',
      label: 'Downloads: Reset Downloads Folder',
      menuLabel: 'Reset Downloads Folder',
      enabled: () => !!here && !!downloads.view?.chosen,
      run: () => downloads.chooseFolder(true),
    },
    {
      id: 'find',
      label: 'Find',
      keys: ['Ctrl+F'],
      inModal: true,
      enabled: () => findHere() !== null, // (each part says what it does: lib/finds.ts)
      run: () => findHere()?.(),
    },
    {
      id: 'find-next',
      label: 'Find Next', // (editor.action.nextMatchFindAction)
      keys: ['F3'],
      inModal: true,
      enabled: () => findNextHere(1) !== null,
      run: () => findNextHere(1)?.(),
    },
    {
      id: 'find-previous',
      label: 'Find Previous',
      keys: ['Shift+F3'],
      inModal: true,
      enabled: () => findNextHere(-1) !== null,
      run: () => findNextHere(-1)?.(),
    },
    {
      id: 'filter-mods',
      label: 'Mods: Filter Mods...',
      menuLabel: 'Filter Mods...',
      enabled: () => !!here && activeTab === profileTab,
      run: () => void modList?.openFilters(),
    },
    {
      id: 'undo-mod-list',
      label: 'Mods: Undo Change to Mod List', // (Ctrl+Z and Ctrl+Y in the list itself: elsewhere they are a text's)
      enabled: () => (documentTab() === profileTab || viewShowing('plugins')) && modActions.canUndo(false),
      run: () => void modActions.undo(),
    },
    {
      id: 'redo-mod-list',
      label: 'Mods: Redo Change to Mod List',
      enabled: () => (documentTab() === profileTab || viewShowing('plugins')) && modActions.canUndo(true),
      run: () => void modActions.undo(true),
    },
    {
      id: 'go-to-mod',
      label: 'Go to Mod or File...', // (VS Code's workbench.action.quickOpen, Go to File...)
      icon: 'go-to-file',
      keys: ['Ctrl+P', 'Ctrl+E'],
      enabled: () => games.length > 0,
      run: () => quickAccess(''),
    },
    {
      id: 'command-palette',
      label: 'Show All Commands', // (VS Code's workbench.action.showCommands; its menus say "Command Palette...")
      menuLabel: 'Command Palette...',
      icon: 'list-selection', // (the watermark's Show All Commands, editorGroupWatermark.ts)
      keys: ['Ctrl+Shift+P', 'F1'],
      run: openPalette,
    },
    {
      id: 'toggle-sidebar',
      label: 'View: Toggle Primary Side Bar Visibility',
      menuLabel: 'Primary Side Bar',
      icon: 'layout-sidebar-left',
      keys: ['Ctrl+B'],
      checked: () => sideParts.sidebar,
      run: () => (sideParts.sidebar = !sideParts.sidebar),
    },
    {
      id: 'toggle-panel',
      label: 'View: Toggle Panel Visibility', // (workbench.action.togglePanel)
      menuLabel: 'Panel',
      icon: 'layout-panel',
      keys: ['Ctrl+J'],
      checked: () => panelVisible,
      run: () => setPanel(!panelVisible),
    },
    {
      id: 'toggle-secondary-side-bar',
      label: 'View: Toggle Secondary Side Bar Visibility', // (workbench.action.toggleAuxiliaryBar)
      menuLabel: 'Secondary Side Bar',
      icon: 'layout-sidebar-right',
      keys: ['Ctrl+Alt+B'],
      checked: () => sideParts.secondary,
      run: toggleSecondary,
    },
    {
      id: 'toggle-menu-bar',
      label: 'View: Toggle Menu Bar', // (workbench.action.toggleMenuBar)
      menuLabel: 'Menu Bar',
      checked: () => titleBar['menu-bar'],
      run: () => (titleBar = { ...titleBar, 'menu-bar': !titleBar['menu-bar'] }),
    },
    {
      id: 'move-sidebar-right',
      label: 'View: Move Primary Side Bar Right', // (workbench.action.moveSideBarRight)
      menuLabel: 'Move Primary Side Bar Right',
      enabled: () => !sidebarRight,
      run: () => (sidebarRight = true),
    },
    {
      id: 'move-sidebar-left',
      label: 'View: Move Primary Side Bar Left', // (workbench.action.moveSideBarLeft)
      menuLabel: 'Move Primary Side Bar Left',
      enabled: () => sidebarRight,
      run: () => (sidebarRight = false),
    },
    {
      id: 'toggle-sidebar-position',
      label: 'View: Toggle Primary Side Bar Position', // (workbench.action.toggleSidebarPosition)
      run: () => (sidebarRight = !sidebarRight),
    },
    ...(['left', 'right', 'center', 'justify'] as const).map((value) => {
      const name = value[0].toUpperCase() + value.slice(1);
      return {
        id: `align-panel-${value}`,
        label: `View: Set Panel Alignment to ${name}`, // (workbench.action.alignPanel<Name>)
        menuLabel: name,
        checked: () => panelAlignment === value,
        run: () => {
          panelAlignment = value;
          if (!canMaximize) panelMaximized = false;
        },
      };
    }),
    ...(['top', 'left', 'right', 'bottom'] as const).map((value) => {
      const name = value[0].toUpperCase() + value.slice(1);
      return {
        id: `move-panel-${value}`,
        // (workbench.action.positionPanel<Name>)
        label: `View: Move Panel ${value === 'top' || value === 'bottom' ? `To ${name}` : name}`,
        menuLabel: name,
        checked: () => panelPosition === value,
        run: () => {
          panelPosition = value;
          if (!canMaximize) panelMaximized = false;
        },
      };
    }),
    {
      id: 'activity-bar-default',
      label: 'View: Move Activity Bar to Side', // (workbench.action.activityBarLocation.default)
      menuLabel: 'Default',
      checked: () => activityBarVisible,
      run: () => (activityBarVisible = true),
    },
    {
      id: 'activity-bar-hide',
      label: 'View: Hide Activity Bar', // (workbench.action.activityBarLocation.hide)
      menuLabel: 'Hidden',
      checked: () => !activityBarVisible,
      run: () => (activityBarVisible = false),
    },
    {
      id: 'customize-layout',
      label: 'Customize Layout...', // (workbench.action.customizeLayout)
      icon: 'layout',
      run: () => customizeLayout(),
    },
    {
      id: 'toggle-statusbar',
      label: 'View: Toggle Status Bar Visibility', // (workbench.action.toggleStatusbarVisibility)
      menuLabel: 'Status Bar',
      checked: () => statusBarVisible,
      run: () => (statusBarVisible = !statusBarVisible),
    },
    // (navigationActions.ts)
    { id: 'next-part', label: 'View: Focus Next Part', keys: ['F6'], run: () => focusPart(1) },
    { id: 'previous-part', label: 'View: Focus Previous Part', keys: ['Shift+F6'], run: () => focusPart(-1) },
    {
      id: 'full-screen',
      label: 'View: Toggle Full Screen', // (workbench.action.toggleFullScreen)
      menuLabel: 'Full Screen',
      keys: ['F11'],
      inModal: true,
      checked: () => fullScreen,
      run: () => void setFullScreen(!fullScreen),
    },
    // (windowActions.ts)
    {
      id: 'zoom-in',
      label: 'View: Zoom In',
      menuLabel: 'Zoom In',
      keys: ['Ctrl+=', 'Ctrl+Shift+=', 'Ctrl+NumPad_Add'],
      inModal: true,
      run: () => (zoomLevel = Math.min(MAX_ZOOM, zoomLevel + 1)),
    },
    {
      id: 'zoom-out',
      label: 'View: Zoom Out',
      menuLabel: 'Zoom Out',
      keys: ['Ctrl+-', 'Ctrl+Shift+-', 'Ctrl+NumPad_Subtract'],
      inModal: true,
      run: () => (zoomLevel = Math.max(-MAX_ZOOM, zoomLevel - 1)),
    },
    {
      id: 'zoom-reset',
      label: 'View: Reset Zoom',
      menuLabel: 'Reset Zoom',
      keys: ['Ctrl+NumPad0'],
      inModal: true,
      run: () => (zoomLevel = 0),
    },
    {
      id: 'close-editor',
      label: 'View: Close Editor', // (workbench.action.closeActiveEditor)
      menuLabel: 'Close Editor',
      keys: ['Ctrl+F4', 'Ctrl+W'],
      enabled: () => tabs.length > 0 || groups.several,
      // (an empty group goes itself: workbench.action.closeGroup's keys there)
      run: () => (tabs.length ? editorTabs?.closeActive() : closeGroups([groups.active])),
    },
    {
      id: 'reopen-closed-editor',
      label: 'View: Reopen Closed Editor', // (workbench.action.reopenClosedEditor)
      menuLabel: 'Reopen Closed Editor',
      keys: ['Ctrl+Shift+T'],
      enabled: () => closedTabs.some(({ tab }) => !isOpen(tab.id) && hasGameStill(tab)),
      run: reopenTab,
    },
    // (editorActions.ts: Open Next / Previous Editor)
    {
      id: 'next-editor',
      label: 'View: Open Next Editor',
      keys: ['Ctrl+PageDown'],
      enabled: () => groups.tabs.length > 1,
      run: () => nextTab(1),
    },
    {
      id: 'previous-editor',
      label: 'View: Open Previous Editor',
      keys: ['Ctrl+PageUp'],
      enabled: () => groups.tabs.length > 1,
      run: () => nextTab(-1),
    },
    {
      id: 'recent-editor',
      label: 'View: Quick Open Previous Recently Used Editor',
      keys: ['Ctrl+Tab'],
      enabled: () => tabs.length > 0,
      run: () => recentTabs(1),
    },
    {
      id: 'least-recent-editor',
      label: 'View: Quick Open Least Recently Used Editor',
      keys: ['Ctrl+Shift+Tab'],
      enabled: () => tabs.length > 0,
      run: () => recentTabs(-1),
    },
    ...Array.from({ length: 9 }, (_, i): Command => ({
      id: `open-editor-${i + 1}`, // (workbench.action.openEditorAtIndex1 to 9)
      label: `View: Open Editor ${i + 1}`,
      keys: [`Alt+${i + 1}`],
      hidden: true,
      enabled: () => tabs.length > i,
      run: () => editorTabs?.openAt(i),
    })),
    {
      id: 'last-editor',
      label: 'View: Open Last Editor in Group', // (workbench.action.lastEditorInGroup)
      keys: ['Alt+0', 'Ctrl+9'],
      enabled: () => tabs.length > 0,
      run: () => editorTabs?.openAt(tabs.length - 1),
    },
    {
      id: 'go-back',
      label: 'Go Back', // (workbench.action.navigateBack)
      keys: ['Alt+Left'],
      enabled: () => canGoBack,
      run: () => void step(-1),
    },
    {
      id: 'go-forward',
      label: 'Go Forward', // (workbench.action.navigateForward)
      keys: ['Alt+Right'],
      enabled: () => canGoForward,
      run: () => void step(1),
    },
    // (auxiliaryBarActions.ts; Restore's Ctrl+F4 / Ctrl+W outweigh Close Editor's while maximized: the last in force)
    {
      id: 'maximize-secondary-side-bar',
      label: 'View: Maximize Secondary Side Bar', // (workbench.action.maximizeAuxiliaryBar)
      enabled: () => !sideParts.maximized,
      run: () => maximizeSecondary(true),
    },
    {
      id: 'restore-secondary-side-bar',
      label: 'View: Restore Secondary Side Bar', // (workbench.action.restoreAuxiliaryBar)
      keys: ['Ctrl+F4', 'Ctrl+W'],
      enabled: () => !!sideParts.maximized,
      run: () => maximizeSecondary(false),
    },
    {
      id: 'toggle-maximized-secondary-side-bar',
      label: 'View: Toggle Maximized Secondary Side Bar', // (workbench.action.toggleMaximizedAuxiliaryBar)
      run: () => maximizeSecondary(!sideParts.maximized),
    },
    {
      id: 'keep-editor',
      label: 'View: Keep Editor', // (workbench.action.keepEditor; the tab menu's "Keep Open")
      keys: ['Ctrl+K Enter'],
      enabled: () => tabs.some((t) => t.id === activeTab && t.preview),
      run: () => groups.active.keep(activeTab),
    },
    {
      id: 'close-all-editors',
      label: 'View: Close All Editors', // (workbench.action.closeAllEditors)
      keys: ['Ctrl+K Ctrl+W'],
      enabled: () => groups.tabs.length > 0 || groups.several,
      run: () => closeGroups(groups.all),
    },
    {
      id: 'show-opened-editors',
      label: 'View: Show Opened Editors in Group', // (workbench.action.showEditorsInActiveGroup)
      menuLabel: 'Show Opened Editors',
      enabled: () => tabs.length > 0,
      run: pickOpened,
    },
    ...groupCommands(groupHost),
    {
      id: 'explorer',
      label: 'View: Show Explorer', // (workbench.view.explorer; the View menu's "Explorer")
      menuLabel: 'Explorer',
      icon: 'files',
      keys: ['Ctrl+Shift+E'],
      run: () => void showExplorer(),
    },
    {
      id: 'mods-view',
      label: 'View: Show Mods', // (the profiles; the mod list itself is the profile's editor tab)
      menuLabel: 'Mods',
      icon: 'layers',
      run: () => void showSide('mods'),
    },
    {
      id: 'downloads-view',
      label: 'View: Show Downloads',
      menuLabel: 'Downloads',
      icon: 'cloud-download',
      run: () => void showSide('downloads'),
    },
    {
      id: 'conflicts-view',
      label: 'View: Show Conflicts', // (workbench.view.search: the view is laid out as the Search view)
      menuLabel: 'Conflicts',
      icon: 'git-compare',
      keys: ['Ctrl+Shift+F'],
      run: () => void showSide('conflicts'),
    },
    {
      id: 'open-conflicts',
      label: 'Conflicts: Open in Editor', // (search.action.openInEditor)
      menuLabel: 'Open in Editor',
      icon: 'go-to-file',
      enabled: () => !!here,
      run: () => openConflicts(),
    },
    {
      id: 'import-rules',
      label: 'Conflicts: Import Rules from Another Profile...',
      menuLabel: 'Import Rules from Another Profile...',
      enabled: () => !!here,
      run: () => void importRules(),
    },
    {
      id: 'clear-rules',
      label: 'Conflicts: Clear Rules...',
      menuLabel: 'Clear Rules...',
      enabled: () => !!here && !!here?.rules?.length,
      run: () => void clearRules(),
    },
    {
      id: 'plugins-view',
      label: 'View: Show Plugins',
      menuLabel: 'Plugins',
      icon: 'list-ordered',
      enabled: () => !!here && plugins.present, // (a game that has some)
      run: () => void showSide('plugins'),
    },
    {
      id: 'loot-messages',
      label: "Show LOOT's Messages",
      icon: 'checklist',
      enabled: () => !!here && !!plugins.list?.advised,
      run: () => showLootMessages(),
    },
    {
      id: 'saves-view',
      label: 'View: Show Saves & Settings',
      menuLabel: 'Saves & Settings',
      icon: 'save',
      run: () => void showSide('saves'),
    },
    {
      id: 'found-files',
      label: 'View: Show Found Files', // (Explorer: Focus on Timeline View)
      icon: 'files',
      enabled: () => !!here?.game.found.length,
      run: () => here && void showFound(here.game),
    },
    {
      id: 'tools',
      label: 'View: Show Tools', // (workbench.view.debug, Run and Debug; the View menu's "Run")
      menuLabel: 'Tools',
      icon: 'debug-alt',
      keys: ['Ctrl+Shift+D'],
      run: () => void showTools(),
    },
    {
      id: 'collections',
      label: 'View: Show Collections', // (workbench.view.extensions: Nexus's collections are its Marketplace)
      menuLabel: 'Collections',
      icon: 'extensions',
      keys: ['Ctrl+Shift+X'],
      run: () => void showCollections(),
    },
    {
      id: 'browse-nexus',
      label: 'Browse Nexus Mods',
      icon: 'globe',
      keys: ['Ctrl+Shift+N'],
      enabled: () => !!here && !!nexusDomain,
      run: () => void browse.open(),
    },
    {
      id: 'refresh-explorer',
      label: 'File: Refresh Explorer', // (workbench.files.action.refreshFilesExplorer)
      menuLabel: 'Refresh Explorer',
      enabled: () => !!here,
      run: () => void gameFolder.load(),
    },
    {
      id: 'collapse-explorer',
      label: 'File: Collapse Folders in Explorer', // (workbench.files.action.collapseExplorerFolders)
      menuLabel: 'Collapse Folders in Explorer',
      enabled: () => !!here,
      run: () => gameFolder.collapseAll(),
    },
    {
      id: 'expand-explorer',
      label: 'File: Expand Folders in Explorer', // (Stroma's own)
      menuLabel: 'Expand Folders in Explorer',
      enabled: () => !!here,
      run: () => void gameFolder.expandAll(),
    },
    { id: 'log-level', label: 'Developer: Set Log Level...', run: pickLogLevel }, // (workbench.action.setLogLevel)
    {
      id: 'output',
      label: 'View: Toggle Output', // (workbench.action.output.toggleOutput; the View menu's "Output")
      menuLabel: 'Output',
      icon: 'output',
      keys: ['Ctrl+Shift+U'],
      run: () => (viewShowing('output') ? hidePart(partOf('output')) : openView('output', true)),
    },
    {
      id: 'mod-view',
      label: 'View: Toggle Mod',
      menuLabel: 'Mod',
      icon: 'extensions',
      enabled: () => !!here,
      checked: () => viewShowing('mod'),
      run: () => {
        if (viewShowing('mod')) return hideMod();
        const mod = modList?.activeMod() ?? modCard.mod;
        modCard.opened = true;
        void (mod ? modCard.show(mod) : openView('mod'));
      },
    },
    {
      id: 'reset-view-locations',
      label: 'View: Reset View Locations', // (workbench.action.resetViewLocations)
      run: resetViewLocations,
    },
    {
      id: 'settings',
      label: 'Preferences: Open Settings', // (VS Code's workbench.action.openSettings)
      keys: ['Ctrl+,'],
      inModal: true,
      run: () => openSettings(),
    },
    {
      id: 'game-settings',
      label: "Preferences: Open Game's Settings", // (VS Code's workbench.action.openWorkspaceSettings)
      also: 'Workspace Profile',
      inModal: true,
      enabled: () => !!here,
      run: () => openSettings(''),
    },
    {
      id: 'keyboard-shortcuts',
      label: 'Preferences: Open Keyboard Shortcuts', // (VS Code's workbench.action.openGlobalKeybindings)
      keys: ['Ctrl+K Ctrl+S'],
      inModal: true,
      run: () => (modal = 'keybindings'),
    },
    {
      id: 'keybindings-file',
      label: 'Preferences: Open Keyboard Shortcuts (TOML)', // (VS Code's "... (JSON)")
      run: () => fileTabs.keybindings(),
    },
    {
      // (the Keyboard Shortcuts page's, while its table has the focus: keybindings.editor.addKeybinding)
      id: 'keybindings-add',
      label: 'Add Keybinding...',
      keys: ['Ctrl+K Ctrl+A'],
      inModal: true,
      enabled: () => modal === 'keybindings' && !!keybindingsEditor?.canAdd(),
      run: () => keybindingsEditor?.addToSelected(),
    },
    // (fileCommands.ts, fileActions.contribution.ts: a file's tab or a mod list's)
    {
      id: 'save',
      label: 'File: Save',
      menuLabel: 'Save',
      keys: ['Ctrl+S'],
      enabled: () => !!tabs.find((t) => t.id === documentTab())?.dirty,
      run: () =>
        void (fileTabs.tabs[activeTab] ? fileTabs.tabs[activeTab].text.save() : modLists.save([documentTab()])),
    },
    {
      id: 'save-all',
      label: 'File: Save All',
      menuLabel: 'Save All',
      keys: ['Ctrl+K S'],
      enabled: () => groups.tabs.some((t) => t.dirty),
      run: async () => {
        const ids = groups.tabs.map((t) => t.id);
        await joined([fileTabs.unsavedTexts(ids), modLists.unsavedTexts(ids)]).save();
      },
    },
    {
      id: 'revert',
      label: 'File: Revert File',
      menuLabel: 'Revert File',
      enabled: () => !!tabs.find((t) => t.id === documentTab())?.dirty,
      run: () =>
        void (fileTabs.tabs[activeTab] ? fileTabs.tabs[activeTab].text.revert() : modLists.revert([documentTab()])),
    },
    {
      id: 'auto-save-mod-lists',
      label: 'File: Toggle Auto Save of Mod Lists', // (workbench.action.toggleAutoSave)
      menuLabel: 'Auto Save Mod Lists',
      checked: () => settings['auto-save-mod-lists'],
      run: () => void changeSetting('auto-save-mod-lists', !settings['auto-save-mod-lists']),
    },
    {
      id: 'settings-file',
      label: 'Preferences: Open User Settings (TOML)', // (VS Code's "... (JSON)", in its own editor)
      run: () => fileTabs.settings(),
    },
    {
      id: 'game-settings-file',
      label: 'Preferences: Open Game Settings (TOML)', // (VS Code's "Open Workspace Settings (JSON)")
      enabled: () => !!here,
      run: () => here && fileTabs.game(here.game),
    },
    {
      id: 'color-theme',
      label: 'Preferences: Color Theme', // (VS Code's workbench.action.selectTheme)
      keys: ['Ctrl+K Ctrl+T'],
      run: pickColorTheme,
    },
    {
      id: 'theme-designer',
      label: 'Preferences: Open Theme Designer',
      menuLabel: 'Theme Designer',
      run: () => openTab(DESIGNER_TAB),
    },
    {
      id: 'create-theme',
      label: 'Preferences: Create Theme',
      run: () => void createTheme(),
    },
    {
      id: 'open-themes-folder',
      label: 'Preferences: Open Themes Folder',
      run: () => void call('open_themes_folder'),
    },
    {
      id: 'release-notes',
      label: 'Help: Show Release Notes', // (update.showCurrentReleaseNotes)
      menuLabel: 'Show Release Notes',
      enabled: () => !!releaseNotes,
      run: () => openTab(RELEASE_NOTES),
    },
    {
      id: 'check-for-updates',
      label: 'Stroma: Check for Updates...', // (update.checkForUpdate, under the product's name)
      enabled: () => appUpdate.enabled && (appUpdate.state.state === 'none' || appUpdate.state.state === 'available'),
      run: () => appUpdate.check(),
    },
    { id: 'get-started', label: 'Help: Get Started', menuLabel: 'Get Started', run: () => welcome.open() }, // (workbench.action.openWalkthrough)
    {
      id: 'scripts-together',
      label: 'Help: How Script Mods Work Together',
      menuLabel: 'How Script Mods Work Together',
      enabled: () => games.some((g) => g.mergesScripts),
      run: () => (scriptsExplained = true),
    },
    { id: 'guide', label: 'Help: Guide', menuLabel: 'Guide', run: () => openGuide() }, // (openDocumentationUrl: VS Code's is a web page)
    { id: 'search-guide', label: 'Help: Search Guide...', menuLabel: 'Search Guide...', run: searchGuide },
    { id: 'report-problem', label: 'Help: Report a Problem...', menuLabel: 'Report a Problem...', run: openReport }, // (workbench.action.openIssueReporter)
    { id: 'about', label: 'About Stroma', run: about },
    { id: 'exit', label: 'Exit', systemKey: 'Alt+F4', run: () => getCurrentWindow().close() },
    {
      // (The browser's own shortcuts for these are off: desktop.rs. Release builds have no developer tools.)
      id: 'developer-tools',
      label: 'Toggle Developer Tools',
      keys: ['F12', 'Ctrl+Shift+I'],
      inModal: true, // (VS Code holds it back there; kept for looking into a modal while building it)
      enabled: () => import.meta.env.DEV,
      run: () => invoke('open_devtools'),
    },
    // The notifications (notificationsCommands.ts: the palette's "Notifications: ..." commands).
    {
      id: 'show-notifications',
      label: 'Notifications: Show Notifications',
      keys: ['Ctrl+K Ctrl+Shift+N'],
      run: () => notifications.show(),
    },
    {
      id: 'hide-notifications',
      label: 'Notifications: Hide Notifications',
      enabled: () => notifications.centreVisible,
      run: () => notifications.hide(),
    },
    {
      id: 'focus-toasts',
      label: 'Notifications: Focus Notification Toast',
      enabled: () => notifications.toasts.length > 0,
      run: () => notificationsView?.focusToasts(),
    },
    {
      // (notification.acceptPrimaryAction)
      id: 'accept-notification',
      label: 'Notifications: Accept Notification Primary Action',
      keys: ['Ctrl+Shift+A'],
      enabled: () => !!newestWithAction(),
      run: () => {
        const n = newestWithAction();
        if (!n) return;
        notifications.clear(n.id);
        n.actions?.[0].run();
      },
    },
    { id: 'clear-notifications', label: 'Notifications: Clear All Notifications', run: () => notifications.clearAll() },
    {
      id: 'toggle-do-not-disturb',
      label: 'Notifications: Toggle Do Not Disturb Mode',
      checked: () => notifications.doNotDisturb,
      run: () => notifications.setDoNotDisturb(!notifications.doNotDisturb),
    },
    {
      // (for checking the toasts against VS Code's: tools/parity/checks/notifications_bg.py)
      id: 'developer-test-notifications',
      label: 'Developer: Show Test Notifications',
      enabled: () => import.meta.env.DEV,
      run: () => {
        notify('info', 'Parity info message.');
        notify('warning', 'Parity warning message.');
        notify('error', 'Parity error message.');
      },
    },
    ...(import.meta.env.DEV
      ? [
          { id: 'downloads', label: 'Downloads', show: 'testDownloads' as const, args: [] },
          { id: 'download', label: 'One Download', show: 'testDownloads' as const, args: [1] },
          { id: 'cut-off', label: 'Downloads, One Cut Off', show: 'testDownloads' as const, args: [4, 2] },
          { id: 'ready', label: 'Files That Wait for Install', show: 'testReady' as const, args: [] },
        ].map(({ id, label, show, args }) => ({
          id: `developer-test-${id}`,
          label: `Developer: Show Test ${label}`,
          run: () => {
            const target = targetOf(current) ?? { game: 'test', profile: 'Default' };
            void import('#lib/workbench/testloads.ts').then((t) => t[show](operations, target, ...args));
          },
        }))
      : []),
    {
      // (shows the title bar's update button without a real update, through the states VS Code's goes through)
      id: 'developer-simulate-update',
      label: 'Developer: Simulate Update',
      enabled: () => import.meta.env.DEV,
      run: () => appUpdate.simulate(),
    },
  ];
  const commandById = new Map(commands.map((c) => [c.id, c]));

  /** The shortcuts in force: the table's keys with Keybindings.toml's entries over them (#22). */
  const resolved = $derived(resolve(new Map(commands.map((c) => [c.id, c.keys ?? []])), userKeybindings));
  const bindings = $derived(resolved.bindings);
  const keyOf = (id: string) => shownKey(bindings, id);

  function command(id: string): Command {
    const found = commandById.get(id);
    if (!found) throw new Error(`no command "${id}"`);
    return found;
  }

  // The title bar's layout toggles (layoutActions.ts: their icons show their side).
  const primaryToggle = $derived({
    label: 'Toggle Primary Side Bar',
    icon: sidebarRight ? 'layout-sidebar-right' : 'layout-sidebar-left',
    on: sideParts.sidebar,
    key: keyOf('toggle-sidebar'),
    run: () => (sideParts.sidebar = !sideParts.sidebar),
  });
  const panelToggle = $derived({
    label: 'Toggle Panel',
    icon: 'layout-panel',
    on: panelVisible,
    key: keyOf('toggle-panel'),
    run: () => setPanel(!panelVisible),
  });
  const secondaryToggle = $derived({
    label: 'Toggle Secondary Side Bar',
    icon: sidebarRight ? 'layout-sidebar-left' : 'layout-sidebar-right',
    on: sideParts.secondary,
    key: keyOf('toggle-secondary-side-bar'),
    run: toggleSecondary,
  });

  /** A menu bar menu from command ids ('-' is a separator line). */
  const entries = (ids: (string | MenuEntry)[]): MenuEntry[] =>
    ids.map((id) => (typeof id !== 'string' ? id : id === '-' ? 'separator' : menuEntry(command(id), bindings)));
  const menu = (label: string, ids: (string | MenuEntry)[]): MenuBarMenu => ({ label, entries: entries(ids) });
  /** A submenu entry from command ids (VS Code's SubmenuItemAction: View > Appearance). */
  const submenu = (label: string, ids: (string | MenuEntry)[]): MenuEntry => ({
    label,
    run: () => {},
    submenu: entries(ids),
  });
  /** VS Code's Preferences, in File and the Manage gear's menu. */
  const preferences = $derived([
    menuEntry(command('settings'), bindings, 'Settings'),
    menuEntry(command('keyboard-shortcuts'), bindings, 'Keyboard Shortcuts'),
    menuEntry(command('color-theme'), bindings, 'Color Theme'),
    menuEntry(command('theme-designer'), bindings),
  ]);
  const menus = $derived([
    menu('File', [
      'new-tab',
      'open-profile',
      '-',
      'add-game',
      '-',
      'add-library',
      'find-libraries',
      menuEntry(command('storage'), bindings, 'Storage'),
      '-',
      'back-up-all',
      'import-backup',
      '-',
      'import-setup',
      'import-report',
      '-',
      'save',
      'save-all',
      '-',
      'auto-save-mod-lists',
      submenu('Preferences', preferences),
      '-',
      'revert',
      '-',
      'exit',
    ]),
    // (VS Code's Edit menu from Find on: its undo and clipboard groups are for text, which Stroma has little of)
    menu('Edit', ['find', '-', 'go-to-mod', 'filter-mods']),
    menu('Mods', [
      'open-mod-list',
      'new-profile',
      'set-main-profile',
      '-',
      'install-mod',
      'new-mod',
      'install-reshade',
      'check-mod-updates',
      'update-all-mods',
      'track-installed',
      'clean-up-unused',
      'rename-to-pages',
      '-',
      'refresh',
    ]),
    // (VS Code's View > Appearance, with what Stroma has of it: its Zen Mode, Centered Layout and editor items
    // are left out)
    menu('View', [
      'command-palette',
      '-',
      submenu('Appearance', [
        'full-screen',
        '-',
        'toggle-menu-bar',
        'toggle-sidebar',
        'toggle-secondary-side-bar',
        'toggle-statusbar',
        'toggle-panel',
        '-',
        sidebarRight ? 'move-sidebar-left' : 'move-sidebar-right',
        submenu('Activity Bar Position', ['activity-bar-default', 'activity-bar-hide']),
        submenu('Panel Position', ['move-panel-top', 'move-panel-left', 'move-panel-right', 'move-panel-bottom']),
        submenu('Align Panel', ['align-panel-center', 'align-panel-justify', 'align-panel-left', 'align-panel-right']),
        '-',
        'zoom-in',
        'zoom-out',
        'zoom-reset',
      ]),
      submenu('Editor Layout', LAYOUT_MENU),
      '-',
      'home',
      'explorer',
      'mods-view',
      'downloads-view',
      'conflicts-view',
      'plugins-view',
      'saves-view',
      'tools',
      'collections',
      'browse-nexus',
      '-',
      {
        label: 'Sort Mod List By',
        run: () => {},
        disabled: !here || activeTab !== profileTab,
        submenu: sortEntries(),
      },
      { label: 'Mod List Columns', run: () => {}, submenu: columnsMenu() },
      {
        label: 'Mod List View',
        run: () => {},
        submenu: [...lookEntries(), 'separator', { label: 'Reset View', run: resetListView }],
      },
      '-',
      'mod-view',
      'output',
    ]),
    // (VS Code's Run menu: Start Debugging, Run Without Debugging, ..., Add Configuration...)
    menu('Run', [
      'run-tool',
      'launch-game',
      'play-vanilla',
      '-',
      'select-and-run-tool',
      '-',
      'add-tool',
      '-',
      'check-game-files',
      'find-faulty-mod',
      ...(here ? storage.outsideEntry(here.game) : []),
    ]),
    menu('Help', [
      'get-started',
      ...(games.some((g) => g.mergesScripts) ? ['scripts-together'] : []),
      '-',
      'guide',
      'search-guide',
      '-',
      'release-notes',
      'report-problem',
      '-',
      ...(appUpdate.entry ? [appUpdate.entry, '-'] : []),
      'about',
    ]),
  ]);

  // --- The status bar
  const mods = $derived(current?.entries.filter((e) => !e.isSeparator) ?? []);
  const enabled = $derived(mods.filter((m) => m.enabled).length);
  const gameLabel = $derived(
    current ? `${current.game.name}${current.game.buildId ? ` (build ${current.game.buildId})` : ''}` : 'No game',
  );
</script>

<!-- A group of tabs and what its open one shows (#165); `shown`: the profile's list that comes with it. -->
{#snippet editorGroup(group: EditorGroup)}
  {const tab = $derived(group.shown)}
  {const shown = $derived(group.list)}
  {const isActive = $derived(group === groups.active)}
  {const view = $derived(shown.view)}
  <!-- (what the window reads of one game at a time: sizes, downloads on their way, marks) -->
  {const isCurrent = $derived(!!view && view.game.id === current?.game.id)}
  {const runs = $derived(!!view && running.includes(view.game.id))}
  {const compared = $derived(pairOf(tab))}
  {const comparison = $derived(compared && valueOf(compareTabs.read[tab] ?? READING))}
  <!-- (no tab open: no title row at all, tabs and actions both, as VS Code's empty group: editorgroupview.css:256; of several
     it keeps its actions, where VS Code puts a toolbar of its own) -->
  {#if group.tabs.length || groups.several}<Guard what="The tabs">
      <EditorTabs
        bind:this={tabStrips[group.id]}
        bind:tabs={group.tabs}
        bind:active={group.shown}
        bind:used={group.used}
        {keyOf}
        dropPart="editor"
        group={group.id}
        {tabActions}
        onnew={newTab}
        splitMenu={(of) => splitEntries(groupHost, group, of, keyOf('split-editor'))}
        canClose={(ids) => mayClose(ids, [group])}
        onclosed={keepClosed}
        onempty={() => {
          groups.emptied(group);
          groupHost.focus();
        }}
      >
        {#snippet actions()}
          {#if !isActive}
            <!-- (only "More Actions...", as VS Code's groups that aren't the active one) -->
          {:else if view && tab === shown.id}
            <!-- (where VS Code puts Run, on the profile's tab only (VS Code shows it for the editors it can run), its
               chevron choosing what it runs (the Tools view's choice: the game or a tool); disabled while the
               game runs, as Run is while debugging) -->
            {const cannot = $derived(tools.problem(tools.chosen))}
            <div class="split-button">
              <button
                class="icon-button"
                aria-label={tools.runLabel(tools.chosen)}
                disabled={!!cannot}
                {@attach hover({ text: cannot ?? tools.runLabel(tools.chosen) })}
                onclick={() => void tools.run(tools.chosen)}
              >
                <span class="codicon codicon-play"></span>
              </button>
              <button
                class={['icon-button chevron', { active: tools.choicesOpen }]}
                aria-label="Run or Launch..."
                aria-haspopup="true"
                aria-expanded={tools.choicesOpen}
                {@attach hover({ text: 'Run or Launch...' })}
                onclick={(e) => {
                  const r = e.currentTarget.getBoundingClientRect();
                  tools.choicesOpen = true;
                  contextMenu.show(tools.choices(), r.left, r.bottom, e.detail === 0);
                }}
              >
                <span class="codicon codicon-chevron-down"></span>
              </button>
            </div>
            <FoldButton groups={!!shown.folds.length} folded={shown.allFolded} onfold={(fold) => shown.foldAll(fold)} />
          {:else if compared}
            {#each COMPARE_ACTIONS.map(command) as action (action.id)}
              {const label = $derived(action.menuLabel ?? action.label)}
              {const key = $derived(keyOf(action.id))}
              {const on = $derived(action.checked?.())}
              <button
                class={['icon-button', { checked: on }]}
                aria-label={label}
                aria-pressed={on}
                disabled={!(action.enabled?.() ?? true)}
                {@attach hover({ text: key ? `${label} (${key})` : label })}
                onclick={() => action.run()}
              >
                <span class="codicon codicon-{action.icon}"></span>
              </button>
            {/each}
          {/if}
          <GroupActions
            {group}
            {groups}
            {keyOf}
            menuOpen={contextMenu.open?.from === `group-${group.id}`}
            onsplit={(side) => (groups.split(side), groupHost.focus())}
            onclose={() => void closeGroups([group])}
            onmenu={(button, keyboard) => {
              groups.activate(group);
              contextMenu.toggle(`group-${group.id}`, button, keyboard, () => groupMenu(command, bindings));
            }}
          />
        {/snippet}
      </EditorTabs>
    </Guard>{/if}
  <Guard what="This tab" of={tab}>
    {#if view && tab === shown.id}
      <Breadcrumbs
        items={[
          { label: view.game.name, picker: 'game' },
          { label: view.game.profile, picker: 'profiles' },
          { label: 'Mod List', icon: 'layers' },
        ]}
        onpicker={() => {
          places.pickerFolded = {};
          return places.load();
        }}
      >
        <!-- (VS Code's pickers list an item's folder: the game's folders, the profile's fellow profiles) -->
        {#snippet picker(of: string, close: () => void)}
          <LocationTree
            locations={places.pickerLocations(of)}
            bind:folded={places.pickerFolded}
            start={of === 'profiles' && view
              ? { kind: 'profile', game: view.game.id, name: view.game.profile }
              : 'first'}
            openGame={view?.game.id ?? ''}
            title={places.title}
            menu={places.menu}
            onopen={(row) => {
              if (!row.foldable) {
                close();
                focusContent();
              }
              void places.open(row);
            }}
            onpick={(row) => {
              close();
              focusContent();
              if (row.location.place.kind === 'profile') places.pick(row);
              else void places.open(row);
            }}
            onkey={places.key}
          />
        {/snippet}
        {#snippet actions()}
          {const hidden = $derived(modListsShown[group.id]?.hiddenCount() ?? 0)}
          {#if hidden}
            <button
              class="hidden-mods"
              aria-label="{plural(hidden, 'mod')} that {hidden === 1 ? 'is' : 'are'} off hidden. Show"
              {@attach hover({
                text: `${plural(hidden, 'mod')} ${hidden === 1 ? 'is' : 'are'} off, and hidden. Click to show ${hidden === 1 ? 'it' : 'them'}`,
              })}
              onclick={() => shown.hideOff(false)}
            >
              {hidden} hidden
            </button>
          {/if}
          <button
            class="icon-button list-view-button"
            aria-label="View"
            aria-haspopup="menu"
            {@attach hover({ text: 'View' })}
            aria-expanded={contextMenu.open?.from === 'list-view'}
            {@attach menuButton((button, keyboard) => contextMenu.toggle('list-view', button, keyboard, listViewMenu))}
          >
            <span class="codicon codicon-{listView === 'grid' ? 'layout' : 'list-flat'}"></span>
          </button>
        {/snippet}
      </Breadcrumbs>
      <ModList
        bind:this={modListsShown[group.id]}
        entries={view.entries}
        there={shown.there}
        onopenthere={(mod) => gameMods.open(mod)}
        onrevealthere={(mods) => gameMods.reveal(mods.map((m) => m.name))}
        onmovein={(mods, at) =>
          void gameMods.moveIn(
            mods.map((m) => m.name),
            at,
          )}
        thereMenu={(mods, all) => gameMods.menu(mods, all)}
        ontoggle={(name, on) => edit('set_mod_enabled', { names: [name], enabled: on })}
        {pageNames}
        ontogglefiles={modActions.toggleFiles}
        filesMenu={(group) => modActions.filesMenu(group)}
        onupdatefiles={modActions.updateFiles}
        place={`mods|${shown.id}${inGroup(group.id)}`}
        onnudge={(entries, by) => void modActions.nudge(entries, by)}
        onmove={(entries, above) => void modActions.move(entries, above)}
        onundo={(redo) => void modActions.undo(redo)}
        locked={runs ? `${view.game.name} is running` : shown.locked ? 'The mod list is locked' : undefined}
        mayedit={() => listLock.mayChange(targetOf(view))}
        game={view.game.id}
        arriving={isCurrent ? downloads.arriving : []}
        onparts={(name, choice) => edit('choose_parts', { name, choice })}
        onconfigure={(e) => installing.configureParts(e)}
        menu={(at, selected) => modActions.menu(at, selected)}
        onrename={(entry, name) => modActions.rename(entry, name)}
        onnotes={(entry, notes) => void saveNotes(entry.name, notes)}
        onnewmod={modActions.makeMod}
        onnewseparator={(label, above) => void edit('add_separator', { label, above: above && entryRef(above) })}
        ondelete={(list) => void modActions.delete(list)}
        onreveal={(mods) => modActions.reveal(mods)}
        onturn={(mods) => modActions.turn(mods)}
        onconflicts={(e) => void showConflicts(e.name)}
        onrules={(e) => openConflicts('all', e.name)}
        onupdate={(e) => modUpdate(e.name)[0]?.run()}
        onopen={(mod, tab) => void (mod ? openMod(mod, tab) : openOutput(tab))}
        onlarge={(mod) => void openLarge(mod)}
        onactive={(mod) => void (mod ? modCard.follow(mod) : modCard.showOutput(true))}
        output={view.output}
        {outputMenu}
        ondeleteoutput={() => !runs && void modCard.area.deleteOutput([])}
        flags={shown.flags}
        conflicts={shown.conflicts}
        looked={shown.id === list.id ? lookedAt?.marks : undefined}
        onfocus={stopLooking}
        columns={listColumns}
        widths={listState.widths}
        oncolumns={(columns) => (listState.columns = columns)}
        onwidths={(widths) => (listState.widths = widths)}
        columnsMenu={() => [
          { label: 'Sort By', run: () => {}, submenu: sortEntries() },
          'separator',
          ...columnsMenu(),
          'separator',
          ...lookEntries(),
        ]}
        view={listView}
        pictureOf={(mod) => pictureOf(view.game.id, mod)}
        cards={listState['groups-on-cards']}
        headers={listState['column-headers'] && listView !== 'grid'}
        sort={shown.sort}
        onsort={(sort) => shown.sortBy(sort)}
        collapsed={shown.folded}
        oncollapsed={(folded) => shown.fold(folded)}
        hideoff={shown.hidesOff}
        onhideoff={(hides) => shown.hideOff(hides)}
        sizes={isCurrent ? modSizes : {}}
        available={isCurrent ? downloads.availableMods : []}
        availableMenu={(mod) => downloads.menu(downloads.trackedRow(mod)!)}
        getLabel={downloads.getLabel}
        doing={downloads.doing}
        onget={(mod) => mod.nexusId != null && void downloads.getMod(mod.nexusId)}
        under={getStarted.ready && isActive && !runs ? readyToPlay : undefined}
      >
        {#snippet empty()}
          {#if view}
            {const game = $derived(view.game)}
            <EmptyList
              guide={getStarted}
              launched={explained.includes('launch')}
              folder={`${game.library}\\${game.name}`}
              oncollections={nexusDomain ? () => void showCollections() : undefined}
              onfolder={() => command('open-mods-folder').run()}
              onplace={runs ? undefined : () => void storage.changePlace(game.id)}
            />
          {/if}
        {/snippet}
      </ModList>
      {#if cameOver && cameOver.game === view?.game.id}
        <Banner
          below
          message={cameOver.from === 'Vortex'
            ? 'There is no Deploy here: the game gets your mods when it starts.'
            : 'What Mod Organizer 2 calls Overwrite is Game Output here, and your executables are in Tools.'}
          actions={[
            ...(cameOver.from === 'Vortex'
              ? []
              : [{ label: 'Show Me', run: () => (cameOverExplained(), void showTools()) }]),
            { label: 'Got It', run: cameOverExplained },
          ]}
        />
      {:else if losesFirst && isActive}
        {const loser = $derived(losesFirst)}
        <Banner
          below
          message="Two of your mods change the same file. The lower one in the list wins."
          actions={[
            {
              label: 'Show Conflicts',
              run: () => {
                orderExplained();
                void showConflicts(loser);
              },
            },
            { label: 'Got It', run: orderExplained },
          ]}
        />
      {/if}
    {:else if showsHome(group)}
      <Home
        games={homeList}
        {candidates}
        known={knownGames}
        view={settings['home-view']}
        order={settings['home-order']}
        {running}
        {starting}
        updates={updatesOf}
        shortcuts={['command-palette', 'toggle-sidebar'].map(command)}
        {keyOf}
        onview={setHomeView}
        onorder={setHomeOrder}
        onreorder={(ids) => {
          homeOrder = ids;
          setHomeOrder('custom');
        }}
        onopen={({ game }, profile) => openFromHome(game, profile)}
        onlaunch={({ game }) => void launchFromHome(game)}
        onprofile={({ game }, profile) => void setMainProfile(game.id, profile)}
        onnewprofile={({ game }) => void showFromHome(game).then(newProfile)}
        onattention={({ game }, what) => void attend(game, what)}
        onoutside={({ game }) => void storage.toggleOutside(game)}
        onadd={(c) => void (c ? addFound(c.appId) : addGame())}
        menu={homeMenu}
        launchMenu={homeLaunchMenu}
        onkey={(e, { game }) => places.key(e, homeRow(game))}
      />
    {:else if !loading && browse.tabs[tab]}
      {const game = $derived(browse.tabs[tab])}
      <NexusBrowser
        {browse}
        {game}
        menu={(card) => cardMenu(game, card)}
        ask={(request) => (quick = request)}
        onupdateall={view?.game.id === game && canUpdateAll() ? command('update-all-mods').run : undefined}
        onshown={(cards) =>
          void downloads.readFiles(...cards.filter((c) => !c.installed.length && !c.gone).map((c) => c.modId))}
      />
    {:else if !loading && conflictTabs.tabs[tab]}
      {const game = $derived(conflictTabs.tabs[tab])}
      {#if view?.game.id === game}
        <ConflictsPage
          read={shown.conflictsRead}
          conflicts={shown.conflicts}
          everything={shown.allConflicts}
          rules={view.rules ?? []}
          entries={view.entries}
          profile={view.game.profile}
          bind:search={() => conflictTabs.searches[game] ?? '', (typed) => (conflictTabs.searches[game] = typed)}
          bind:show={() => conflictTabs.shows[game] ?? 'all', (show) => (conflictTabs.shows[game] = show)}
          bind:ignored={listState['show-ignored-conflicts']}
          someIgnored={shown.someIgnored}
          menu={conflictPageMenu}
          more={() => [menuEntry(command('import-rules'), bindings), menuEntry(command('clear-rules'), bindings)]}
          onopen={(row) => openConflictRow(row)}
          onactive={(row) => void look(row, 'tab')}
          onkey={conflictPageKey}
          place={`conflictpage|${shown.id}${inGroup(group.id)}`}
        />
      {:else}
        <LoadState of={listReads[profileFor(tab) ?? profileTab] ?? READING} what="the conflicts" />
      {/if}
    {:else if !loading && compared}
      <LoadState of={compareTabs.read[tab] ?? READING} what="the two profiles" />
      {#if comparison}
        {#key tab}
          <ComparePage
            bind:this={comparePages[group.id]}
            {...comparison}
            oneList={compareState['one-list']}
            unchanged={compareState.unchanged}
            bind:open={() => compareTabs.open[tab] ?? [], (open) => (compareTabs.open[tab] = open)}
            menu={compareMenu}
            onopen={(line) => void showCompared(line, line.right ? 'right' : 'left')}
            onside={(side) => compared && openProfile(compared.game, compared[side])}
            ontake={(lines) => void takeCompared(lines)}
            onundo={undoCompared}
            place={`compare|${tab}${inGroup(group.id)}`}
          />
        {/key}
      {/if}
    {:else if !loading && loot.tabs[tab]}
      {const ofTab = $derived(view?.game.id === loot.tabs[tab] ? view : null)}
      {const beside = $derived(isCurrent ? null : valueOf(loot.beside[loot.tabs[tab]] ?? READING))}
      {const list = $derived(isCurrent ? plugins.list : beside?.list)}
      {const advice = $derived(isCurrent ? loot.advice : beside?.advice)}
      {const read = $derived(isCurrent ? loot.read : (loot.beside[loot.tabs[tab]] ?? READING))}
      {#if !ofTab || (isCurrent && !list)}
        <LoadState of={plugins.read.state === 'there' ? READING : plugins.read} what="the plugins" />
      {:else if advice}
        <LootMessages
          {advice}
          profile={ofTab.game.profile}
          ownerOf={(name) => {
            const owner = list?.plugins.find((p) => p.name === name)?.owner;
            return owner && ofTab.entries.some((e) => !e.isSeparator && e.name.toLowerCase() === owner.toLowerCase())
              ? owner
              : null;
          }}
          checking={isCurrent && loot.checking}
          bind:to={() => (isActive ? loot.to : null), (to) => isActive && (loot.to = to)}
          onopen={openLootLink}
          onlink={openLink}
        />
      {:else if read.state === 'there' || (list && !list.advised)}
        <p class="view-message">LOOT has no messages for this game.</p>
      {:else}
        <LoadState of={read} what="LOOT's messages" />
      {/if}
    {:else if !loading && importReports.tabs[tab]}
      {const game = $derived(games.find((g) => g.id === importReports.tabs[tab]))}
      {const report = $derived(importReports.reports[importReports.tabs[tab]] ?? READING)}
      {const value = $derived(valueOf(report))}
      {#if game && value}
        <ImportReport
          report={value}
          check={archiveChecks.of[game.id] ?? null}
          comparing={archiveChecks.runs(game.id)}
          moved={importReports.canGoBack[game.id] ?? []}
          game={game.name}
          supported={game.supported}
          has={(name) => view?.game.id === game.id && !!modOf(name)}
          hasProfile={(name) => view?.game.id === game.id && view.profiles.some((p) => p.name === name)}
          onopen={(to) => openReportLink(game, value, to)}
        />
      {:else if report.state === 'there'}
        <p class="view-message">The report of the last import isn't there any more.</p>
      {:else}
        <LoadState of={report} what="the import report" />
      {/if}
    {:else if !loading && restores.tabs[tab]}
      {const game = $derived(games.find((g) => g.id === restores.tabs[tab]))}
      {const read = $derived(restores.checks[restores.tabs[tab]] ?? READING)}
      {const check = $derived(valueOf(read))}
      {#if game && check}
        <RestorePage
          {check}
          premium={!!nexus.account?.account?.premium}
          running={restores.runs(game.id)}
          troubles={restores.troubles[game.id]}
          game={game.name}
          onopen={(to) => openRestoreLink(game, check, to)}
          onlink={openLink}
        />
      {:else}
        <LoadState of={read} what="the mods that wait for their files" />
      {/if}
    {:else if !loading && collections.tabs[tab]}
      {const open = $derived(collections.tabs[tab])}
      {const record = $derived(collections.record(open.game, open.card.slug))}
      {const old = $derived(collections.old(open))}
      {#if !open.card.revision && open.details === undefined}
        <LoadState of={open.read ?? READING} what="the collection" />
      {:else}
        <CollectionPage
          card={open.card}
          details={open.details}
          adult={nexus.adult}
          read={open.read}
          standing={(m) => collections.memberState(m, open.game)}
          getLabel={downloads.getLabel}
          doing={downloads.doing}
          canInstall={view?.game.id === open.game}
          oninstall={() => open.details && collections.install(open.game, open.details)}
          onget={(m) => void collections.getMember(open.game, open.card.slug, m)}
          installed={record?.revision ?? null}
          progress={record?.installing ?? null}
          oncontinue={() => void collections.continue(open.game, open.card.slug)}
          onfinish={() => void collections.finish(open.game, open.card.slug)}
          changes={old && open.details && record?.revision != null && record.revision < open.details.revision
            ? collectionChanges(old, open.details.members)
            : null}
          onupdate={() => open.details && collections.update(open.game, open.details)}
          showEntries={(mod) => showEntries(mod)}
          onopen={(m) => browse.page(m.modId, m.name)}
          nexusDomain={games.find((g) => g.id === open.game)?.nexusDomain ?? null}
          onlink={(url) => void cardNexus.open(url)}
        />
      {/if}
    {:else if profileOf(tab)}
      <LoadState of={listReads[tab] ?? READING} what="the mod list" />
    {:else if !loading && tab === RELEASE_NOTES.id && releaseNotes}
      <ReleaseNotes version={appVersion} source={releaseNotes} onlink={openLink} />
    {:else if !loading && tab === GUIDE_TAB.id}
      <GuidePage file={guide.file} bind:to={guide.to} onopen={openGuide} onlink={openLink} />
    {:else if !loading && tab === REPORT_TAB.id}
      <ProblemReportPage
        report={problemReport}
        {games}
        onpack={(open) => void packReport(open)}
        onform={openBugForm}
        onreveal={() => void call('reveal_problem_report')}
        onlink={openLink}
      />
    {:else if !loading && tab === DESIGNER_TAB.id}
      <ThemeDesignerPage
        bind:this={designerPage}
        {designer}
        known={ownThemes.known}
        builtIn={colorTheme}
        onpick={(row) => void changeTheme(row)}
        onfolder={() => void call('open_themes_folder')}
      />
    {/if}
  </Guard>
  <!-- (open while their tabs are, shown while active) -->
  {#each group.tabs.flatMap( ({ id }) => (fileTabs.tabs[id] ? { id, file: fileTabs.tabs[id] } : []) ) as { id, file } (file.key)}
    <Guard what="This file" shown={tab === id}>
      <FileEditor
        text={file.text}
        active={tab === id}
        quiet={quietTab === id || !isActive}
        readOnly={file.readOnly}
        note={file.note}
        onlink={openLink}
      />
    </Guard>
  {/each}
{/snippet}

<svelte:window
  onclickcapture={clickOnce}
  onkeydowncapture={chordKey}
  onkeydown={windowKey}
  bind:innerWidth={windowWidth}
/>

<!-- A mod's page on Nexus Mods, in the Mod view. -->
{#snippet cardNexusPage()}{@render nexusPage(cardNexus)}{/snippet}
{#snippet readyToPlay()}
  <ReadyToPlay guide={getStarted} />
{/snippet}
{#snippet nexusPage(of: NexusTabArea)}
  {#if of.download && of.pageId !== null}
    {const d = $derived(of.download)}
    {const id = $derived(of.pageId)}
    <NexusTab
      download={d}
      page={downloads.pages[id]}
      pageUrl="https://www.nexusmods.com/{nexusDomain}/mods/{id}"
      description={downloads.descriptionOf(id)}
      files={downloads.filesOf(id)}
      updates={downloads.rowUpdates[d.key]}
      followed={of.trail.length > 0}
      tops={of.tops}
      bind:subTab={of.subTab}
      getLabel={downloads.getLabel}
      doing={downloads.doing}
      archiveMenu={downloads.archiveMenu}
      onback={of.back}
      onlink={of.follow}
      onbrowser={openLink}
      oninstall={(a) => installing.install([downloads.archive(a.file)])}
      waiting={downloads.waiting(d).length}
      oninstallmod={() => void downloads.installWaiting(d)}
      onget={(file) => void (file ? downloads.getFile(id, file.fileId) : downloads.getMod(id))}
      onupdate={(u) => downloads.update(u)}
      onpossible={(u) => downloads.askAbout([u])}
      requirements={modActions.profileModOf(d)?.requirements}
      onrequirement={(r, action) => {
        const mod = modActions.profileModOf(d);
        if (mod) modActions.runRequirement(mod.name, r, action);
      }}
    />
  {/if}
{/snippet}

<Notifications
  bind:this={notificationsView}
  model={notifications}
  position={settings['notifications-position']}
  statusBar={statusBarVisible}
  onposition={(position) => changeSetting('notifications-position', position)}
  onmod={showMod}
/>
{#if contextMenu.open}
  <Menu
    entries={contextMenu.open.entries}
    x={contextMenu.open.x}
    y={contextMenu.open.y}
    atPointer={!contextMenu.open.keyboard}
    selectFirst={contextMenu.open.keyboard}
    onclose={() => contextMenu.close()}
    oncancel={() => {
      contextMenu.close();
      // (Escape goes on to an open window, as in VS Code)
      modal = null;
    }}
  />
{/if}
{#if lockedBy && !gameCheck}
  {const id = $derived(lockedBy.game)}
  <!-- (before the check's card: following it at a launch, it finds the window covered and comes without a fade) -->
  <GameRunning
    name={games.find((g) => g.id === id)?.name ?? 'The game'}
    run={lockedBy}
    onunlock={() => (unlocked = [...unlocked, id])}
    onnever={() => changeSetting('lock-while-running', false)}
    onstopwaiting={() => stopWaiting(id)}
  />
{/if}
{#if faultSearch.game && !gameCheck && !lockedBy && !running.includes(faultSearch.game.id)}
  <FaultSearchCard
    search={faultSearch}
    oncheckfiles={() => {
      const { game } = faultSearch;
      faultSearch.close();
      if (game) void checkGameFiles(game);
    }}
  />
{/if}
{#if gameCheck}
  <GameCheck
    check={gameCheck}
    oncancel={() => void call('cancel_task', { id: gameCheck?.prepared == null ? 'vanilla-check' : 'prepare-mods' })}
    oncleanup={(paths, how) => void cleanUpGameFiles(paths, how)}
    onvortex={() => void takeOutVortexInCheck()}
    onfull={() => gameCheck && void checkGameFiles(gameCheck.game, true)}
    oncheckagain={() => gameCheck && void checkGameFiles(gameCheck.game)}
    onshowfound={() => {
      if (gameCheck) void showFound(gameCheck.game);
      gameCheck = null;
    }}
    onlaunch={() => gameCheck && goOn({ unfit: !!gameCheck.unfit && !isPutRight(gameCheck.unfit.files) })}
    onfix={fixMisfit}
    getLabel={downloads.getLabel}
    doing={downloads.doing}
    onshowmod={(name) => {
      const game = gameCheck?.game;
      gameCheck = null;
      if (!game) return;
      if (here?.game.id === game.id && here.game.profile === game.profile) void showMod(name);
      else void showMods({ game: game.id, profile: game.profile }, [name]);
    }}
    onanyway={() => {
      if (gameCheck?.plain) void playVanilla(gameCheck.game, true);
      else goOn({ anyway: true });
    }}
    onvanilla={() => gameCheck && void playVanilla(gameCheck.game)}
    onclose={() => (gameCheck = null)}
  />
{/if}
{#if welcome.shown}
  <FirstStart
    {welcome}
    downloadsFor={links.waitingFor}
    copying={welcome.bringing ? operations.find(importTask(welcome.bringing.game)) : undefined}
  />
{/if}
{#if scriptsExplained}
  {const merging = $derived(here?.game.mergesScripts ? here.game : undefined)}
  <ScriptsTogether
    game={(merging ?? games.find((g) => g.mergesScripts))?.name}
    example={merging ? scriptOfSeveral : null}
    onconflicts={merging ? () => void showGameSide('conflicts') : undefined}
    onclose={() => (scriptsExplained = false)}
  />
{/if}
<QuickInput bind:this={quickInput} bind:request={quick} bind:place={palettePlace} />
{#if nexus.shown && nexus.account?.account}
  <Dialog
    title="Nexus Mods Account"
    width={520}
    buttons={[{ label: 'OK', run: () => (nexus.shown = false) }]}
    cancel={null}
    oncancel={() => (nexus.shown = false)}
  >
    {#snippet icon()}<span class="codicon codicon-account"></span>{/snippet}
    <AccountTiers account={nexus.account.account} onlink={openLink} />
  </Dialog>
{/if}
{#if outsideAsk?.game.throughSteam}
  {const asked = $derived(outsideAsk.game)}
  <Dialog
    title={`Play ${asked.name}'s mods when it's started from Steam?`}
    width={520}
    buttons={[
      { label: 'Set Up in Steam', run: () => answerOutside('steam') },
      {
        label: 'Do It by Hand',
        secondary: true,
        run: () => (answerOutside(true), void storage.steamByHand(asked)),
      },
    ]}
    oncancel={() => answerOutside(null)}
  >
    {#snippet icon()}<span class="codicon codicon-plug"></span>{/snippet}
    <div class="dialog-message-detail">
      Steam then starts it through Stroma, with its main profile. This needs one line in its Launch Options in Steam,
      once.<br /><br />
      <strong>Set Up in Steam</strong> does it for you: Steam restarts, and what you have in there stays. Close your
      games first.
      {#if outsideAsk.options}
        Its Launch Options are then:<br />
        <code>{outsideAsk.options.then}</code>
      {/if}
      <br /><br />
      <strong>Do It by Hand</strong> copies the line and opens Steam: paste it into Launch Options under General. Is
      something in there already? Put it after the line.<br /><br />
      You can turn this off here at any time and leave the line in.
    </div>
  </Dialog>
{:else if outsideAsk}
  {const name = $derived(outsideAsk?.game.name ?? '')}
  <Dialog
    title={`Load ${name}'s mods when it's started outside Stroma?`}
    width={520}
    buttons={[{ label: 'Turn On', run: () => answerOutside(true) }]}
    oncancel={() => answerOutside(null)}
    checkbox="Don't ask again"
    bind:checked={outsideNoAsk}
  >
    {#snippet icon()}<span class="codicon codicon-warning"></span>{/snippet}
    <div class="dialog-message-detail">
      Started from Steam, a shortcut or a launcher, {name} then plays its main profile's mods, as from Stroma: a small DLL
      of Stroma's stays in its folder.<br /><br />Online modes can ban modded games. Before playing online, turn this
      off (the plug on its picture, or its right-click menu) or use Play Without Mods.
    </div>
  </Dialog>
{/if}
{#if nexus.waiting}
  <SignInFirst
    reason={nexus.waiting.reason}
    account={nexus.account}
    bind:keyAsk={nexus.keyAsk}
    onsignin={() => void nexus.signIn()}
    onkeysubmit={() => void nexus.useKey()}
    onlink={openLink}
    onclose={() => nexus.notNow()}
  />
{:else if nexus.keyAsk}
  <Dialog
    title="Sign in with Nexus Mods"
    width={480}
    buttons={[
      { label: 'Sign In', run: () => void nexus.useKey(), disabled: nexus.keyAsk.busy || !nexus.keyAsk.key.trim() },
    ]}
    oncancel={() => (nexus.keyAsk = null)}
  >
    {#snippet icon()}<span class="codicon codicon-account"></span>{/snippet}
    <div class="dialog-message-detail">
      <ApiKeyForm
        bind:key={nexus.keyAsk.key}
        error={nexus.keyAsk.error}
        busy={nexus.keyAsk.busy}
        onsubmit={() => void nexus.useKey()}
        onopenpage={() => openLink(API_ACCESS_PAGE)}
      />
    </div>
  </Dialog>
{/if}
{#if downloads.asked}
  <PossibleUpdate {...downloads.asked} />
{/if}
{#if ruleAsk}
  <RuleDialog
    start={ruleAsk.start}
    instead={ruleAsk.instead}
    rules={current?.rules ?? []}
    rivals={(mod) => rivalsOf(mod, allConflicts, OUTPUT)}
    read={ruleFiles}
    onremove={() => void answerRule('remove')}
    onanswer={(rule) => void answerRule(rule)}
  />
{/if}
{#if installing.sorting}
  {const { game, pending, asked, answer } = $derived(installing.sorting)}
  <SortFiles {game} {pending} {asked} onanswer={answer} />
{/if}
{#if installing.fomod}
  {const { pending, question, answer } = $derived(installing.fomod)}
  <FomodDialog
    title={pending.title}
    author={pending.author}
    version={pending.version}
    {question}
    evaluate={(answers) => call<FomodState>('fomod_state', { id: pending.id, answers })}
    picture={(path) => call<string | null>('fomod_image', { id: pending.id, path })}
    onanswer={answer}
  />
{/if}
{#if restores.asks.now}
  {const ask = $derived(restores.asks.now)}
  <RestoreCard {ask} onanswer={(answer) => void restores.asks.answer(ask, answer)} onlink={openLink} />
{/if}
{#if installing.dialog}
  <InstallDialog
    title={installing.dialog.title}
    author={installing.dialog.author}
    version={installing.dialog.version}
    description={installing.dialog.description}
    parts={installing.dialog.parts}
    verb={installing.dialog.verb}
    nexus={installing.dialog.nexus}
    adult={nexus.adult}
    onlink={openLink}
    onanswer={installing.dialog.answer}
  />
{/if}
{#if modal === 'settings'}
  <Modal
    title="Settings"
    icon="settings"
    actions={[{ icon: 'go-to-file', label: 'Open Settings (TOML)', run: () => fileTabs.settings() }]}
    bind:place={modalPlace}
    onclose={() => (modal = null)}
  >
    <SettingsEditor
      list={ownThemes.listed(settingList)}
      values={{ ...settings, 'color-theme': ownThemes.picked(settings) as ColorTheme }}
      set={settingsSet}
      defaults={settingDefaults}
      onchange={(key, value) =>
        key === 'color-theme' ? changeTheme(String(value)) : changeSetting(key, value as never)}
      game={openGameSettings}
      elsewhere={settingsElsewhere}
      at={settingsAt}
    />
  </Modal>
{:else if modal === 'storage'}
  <Modal title="Storage" icon="database" bind:place={modalPlace} onclose={() => (modal = null)}>
    <StorageEditor
      read={storage.read}
      libraries={storage.libraries}
      {running}
      sizes={storage.sizes}
      onaddgame={addGame}
      addMenu={() => [
        { label: 'Add Library...', run: () => void addLibrary().then(() => storage.load()) },
        { label: 'Find Libraries', run: () => void findLibraries().then(() => storage.load()) },
        'separator',
        { label: 'Import Backup...', run: () => void storage.importBackup() },
      ]}
      libraryMenu={storage.libraryMenu}
      gameMenu={storage.gameMenu}
      onremove={storage.remove}
      onbackup={(games) => storage.backUp(games)}
      onmove={storage.move}
      refuses={storage.refuses}
      backups={storage.backups}
      backupMenu={storage.backupMenu}
      onrevealbackups={storage.revealBackups}
      onforgetbackups={(picked) => void storage.forgetBackups(picked)}
      onopen={({ id }) => {
        const game = games.find((g) => g.id === id);
        if (game) openFromStorage(game);
      }}
    />
  </Modal>
{:else if modal === 'keybindings'}
  <Modal
    title="Keyboard Shortcuts"
    icon="keyboard"
    actions={[{ icon: 'go-to-file', label: 'Open Keyboard Shortcuts (TOML)', run: () => fileTabs.keybindings() }]}
    bind:place={modalPlace}
    onclose={() => (modal = null)}
  >
    <KeyboardShortcutsEditor
      bind:this={keybindingsEditor}
      labels={new Map(commands.map((c) => [c.id, c.label]))}
      {bindings}
      user={userKeybindings}
      addKey={keyOf('keybindings-add')}
      onedit={editKeybindings}
    />
  </Modal>
{/if}

<!-- (VS Code's workbench is an application to screen readers: their keys go to it) -->
<div class="app" role="application" {@attach takesDrops(takesFiles)}>
  <TitleBar
    {fullScreen}
    {canGoBack}
    {canGoForward}
    label={commandCenterLabel}
    onback={() => void step(-1)}
    onforward={() => void step(1)}
    onsearch={() => quickAccess('', true)}
    {menus}
    update={settings['update-title-bar'] ? appUpdate.title : { state: 'none' }}
    onupdate={() => appUpdate.press()}
    bell={settings['notifications-position'] === 'top-right' ? () => notifications.toggle() : undefined}
    bind:shown={titleBar}
    layout={[
      { label: 'Customize Layout...', icon: 'layout', run: customizeLayout },
      // (in the order of their parts, left to right: VS Code swaps the side bars' when the side bar moves right)
      ...(sidebarRight ? [secondaryToggle, panelToggle, primaryToggle] : [primaryToggle, panelToggle, secondaryToggle]),
    ]}
  />
  {#if appUpdate.reminder}
    <Banner
      message={appUpdate.reminder}
      actions={appUpdate.reminderActions}
      onclose={() => (appUpdate.reminder = null)}
    />
  {/if}
  <!-- (the side bar right of the editor: the row mirrored, as VS Code's grid) -->
  <div
    class="body"
    style:grid-template-areas={grid.areas}
    style:grid-template-columns={grid.columns}
    style:grid-template-rows={grid.rows}
    bind:clientHeight={bodyHeight}
  >
    {#if activityBarVisible}<ActivityBar
        items={activityItems}
        right={sidebarRight}
        active={sideShown}
        onactive={(id) => void showSide(id)}
        bind:sidebarVisible={sideParts.sidebar}
        manage={[
          menuEntry(command('command-palette'), bindings),
          'separator',
          ...preferences,
          menuEntry(command('storage'), bindings, 'Storage'), // (VS Code's Profiles)
          'separator',
          menuEntry(command('guide'), bindings, 'Guide'),
          menuEntry(command('release-notes'), bindings, 'Release Notes'),
          ...(appUpdate.entry ? (['separator', appUpdate.entry] as MenuEntry[]) : []),
        ]}
        badge={appUpdate.badge}
        accountsBadge={nexus.badge}
        accounts={nexus.menu}
        avatar={nexus.account?.account?.avatar ?? null}
      />{/if}
    {#if sideParts.sidebar}
      <SideBar
        bind:this={sideBar}
        blankMenu={() => blankMenu(sideShown)}
        view={!here
          ? 'container'
          : sideShown === 'downloads'
            ? 'downloads'
            : isBuiltIn(sideShown) && !TREES.includes(sideShown)
              ? 'mods'
              : 'container'}
        container={sideShown}
        panes={sideShown === 'mods' || sideShown === 'downloads'
          ? shownViews(sideShown)
          : isBuiltIn(sideShown) && !TREES.includes(sideShown)
            ? ['Profiles', ...shownViews(sideShown)]
            : undefined}
        label={containerLabel(sideShown)}
        paneLabel={(v) => VIEW_LABELS[v] ?? v}
        paneBody={viewBody}
        paneActions={viewActions}
        downloads={downloads.view}
        downloadsRead={downloads.read}
        pages={downloads.pages}
        loadingPages={downloads.pageReads > 0}
        bind:selectedDownload={downloads.selected}
        bind:query={downloadsQuery}
        oninstalldownload={(d) => void downloads.installWaiting(d)}
        downloadWork={downloads.doing}
        downloadWaiting={downloads.waiting}
        trackedMods={downloads.trackedIds}
        downloadMenu={(d, picked = [d]) => [
          ...(picked.length > 1
            ? []
            : [{ label: 'Open', keybinding: 'Enter', run: () => void showDownload(d) }, 'separator' as const]),
          ...downloads.menu(d, picked),
        ]}
        downloadKey={downloads.key}
        game={current?.game.id}
        {downloadsSort}
        downloadsEmpty={entries(['browse-nexus', 'install-mod', 'change-downloads-folder'])}
        downloadsMore={[
          {
            label: 'Sort By',
            run: () => {},
            submenu: DOWNLOAD_SORTS.map(({ id, label }) => ({
              label,
              checked: downloadsSort === id,
              run: () => (downloadsSort = id),
            })),
          },
          'separator',
          menuEntry(command('change-downloads-folder'), bindings),
          menuEntry(command('reset-downloads-folder'), bindings),
          'separator',
          menuEntry(command('install-mod'), bindings),
          menuEntry(command('track-installed'), bindings),
        ]}
        onopendownloads={() => void call('open_downloads_folder', { game: current?.game.id })}
        onbrowse={() => void browse.open()}
        onopendownload={(d) => void showDownload(d)}
        onlookdownload={(d) => void showDownload(d, true)}
        updates={downloads.rowUpdates}
        onupdate={(d) => downloads.updateRow(d)}
        draggedDownloads={(d) => downloads.dragged(d)}
        profiles={current?.profiles ?? []}
        activeProfile={current?.game.profile ?? ''}
        modCount={current?.entries.filter((e) => !e.isSeparator).length ?? 0}
        width={sidebarWidth - (sidebarRight || !activityBarVisible ? GUTTER : 0)}
        right={sidebarRight}
        alone={!activityBarVisible}
        hideKey={keyOf('toggle-sidebar')}
        layoutMenu={[
          submenu('Activity Bar Position', ['activity-bar-default', 'activity-bar-hide']),
          menuEntry(command(sidebarRight ? 'move-sidebar-left' : 'move-sidebar-right'), bindings),
        ]}
        onswitch={switchProfile}
        onnewprofile={(name, from) => void profileChange('create_profile', { name, copyOf: from })}
        onrenameprofile={(old, name) => void profileChange('rename_profile', { old, new: name }, old, name)}
        ondeleteprofile={deleteProfile}
        onaddgame={addGame}
        onrefresh={sideShown === 'downloads' ? () => downloads.load(true) : refresh}
        more={!here
          ? []
          : sideShown === 'saves'
            ? profileOwnEntries(current?.game.profile ?? '')
            : sideShown === 'mods'
              ? [
                  menuEntry(command('install-mod'), bindings),
                  menuEntry(command('clean-up-unused'), bindings),
                  ...profileOwnEntries(current?.game.profile ?? '', true),
                ]
              : []}
        profileEntries={(name) => {
          if (!current) return [];
          const target = profileTarget(current, name);
          return [
            menuEntry(command('new-profile'), bindings),
            entryOf(ofProfile.duplicate, target),
            entryOf(ofProfile.setMain, target),
            lockEntry(ofProfile, target),
            'separator',
            ...compareProfileEntries(ofProfile, target),
            'separator',
            entryOf(ofProfile.rename, target, 'F2'),
            entryOf(ofProfile.delete, target, 'Del'),
            ...(profileOwnEntries(name).length ? ['separator' as const, ...profileOwnEntries(name)] : []),
          ];
        }}
        bind:sections
        bind:hiddenSections
        onhide={() => (sideParts.sidebar = false)}
      >
        {#snippet titleActions()}{@render containerActions(sideShown)}{/snippet}
        {@render containerBody(sideShown, 'sidebar')}
      </SideBar>
    {/if}
    <!-- (kept while the side bar is hidden: dragging it out opens the side bar again, as in VS Code) -->
    <Sash
      part={sidebarRight ? 'right' : 'left'}
      bind:size={sidebarWidth}
      collapsed={!sideParts.sidebar}
      oncollapse={(hidden) => (sideParts.sidebar = !hidden)}
      min={SIDEBAR_MIN}
      max={Math.max(SIDEBAR_MIN, windowWidth - EDITOR_ROOM)}
      defaultSize={SIDEBAR_DEFAULT}
      label="side bar"
      bind:node={sashNodes.s1}
      start={crossing('s1', 'start')}
      end={crossing('s1', 'end')}
    />
    <main
      data-part="editor"
      class={['editor', { hidden: (panelVisible && panelMaximized) || sideParts.maximized }]}
      bind:clientWidth={editorWidth}
      bind:clientHeight={editorHeight}
    >
      <div class={['drop-overlay', { dropping: !!drag.reaction?.sheet }]}><span>{sheet}</span></div>
      <!-- (in the order they were made: one that is moved in the page loses its scroll place) -->
      {#each groups.all.toSorted((a, b) => a.id - b.id) as group (group.id)}
        {const at = $derived(groupPlaces?.groups.get(group.id))}
        <div
          class={[
            'editor-group',
            {
              'line-left': at && at.x > 0,
              'line-top': at && at.y > 0,
              hidden: groups.maximized && groups.maximized !== group,
            },
          ]}
          role="group"
          aria-label={groups.several ? `Editor Group ${groups.all.indexOf(group) + 1}` : undefined}
          data-group={group.id}
          tabindex="-1"
          data-active={group === groups.active ? '' : undefined}
          style={at && `left:${at.x}px;top:${at.y}px;width:${at.width}px;height:${at.height}px`}
          onpointerdowncapture={() => groups.activate(group)}
          onfocusin={() => groups.activate(group)}
        >
          {@render editorGroup(group)}
        </div>
      {/each}
      {#each groupPlaces?.lines ?? [] as line (line.key)}
        <div
          class={['group-sash', { across: line.across }]}
          style="left:{line.rect.x}px;top:{line.rect.y}px;{line.across
            ? `height:${line.rect.height}px`
            : `width:${line.rect.width}px`}"
        >
          <Sash
            part={line.across ? 'left' : 'above'}
            bind:size={() => line.at, (to) => dragLine(line, to)}
            min={line.min}
            max={line.max}
            label="editor groups"
            grip={false}
            bind:node={groupSashes[line.key]}
            start={groupSashes[line.start]}
            end={groupSashes[line.end]}
            onend={() => linesFrom.clear()}
            onreset={() =>
              (groups.layout = resized(
                groups.layout,
                line.path,
                line.sizes.map(() => 1 / line.sizes.length),
              ))}
          />
        </div>
      {/each}
    </main>
    {#if panelVisible}
      {#if !panelMaximized && panelAcross}
        <Sash
          part={panelPosition === 'top' ? 'above' : 'below'}
          bind:size={panelHeight}
          oncollapse={(hidden) => hidden && setPanel(false)}
          min={PANEL_MIN}
          max={Math.max(PANEL_MIN, bodyHeight - EDITOR_MIN_HEIGHT)}
          defaultSize={PANEL_DEFAULT}
          label="panel"
          bind:node={sashNodes.hs}
          start={crossing('hs', 'start')}
          end={crossing('hs', 'end')}
        />
      {:else if !panelMaximized}
        <Sash
          part={panelPosition === 'left' ? 'left' : 'right'}
          bind:size={panelWidth}
          oncollapse={(hidden) => hidden && setPanel(false)}
          min={PANEL_MIN_WIDTH}
          max={Math.max(PANEL_MIN_WIDTH, windowWidth - EDITOR_ROOM - (sideParts.sidebar ? sidebarWidth : 0))}
          defaultSize={PANEL_MIN_WIDTH}
          label="panel"
        />
      {/if}
      <div
        class="panel-place"
        style:height={panelMaximized || !panelAcross ? null : `${panelHeight}px`}
        style:width={panelMaximized || panelAcross ? null : `${panelWidth - GUTTER}px`}
        style:margin-left={grid.panelGap === 'left' ? `${GUTTER}px` : null}
        style:margin-right={grid.panelGap === 'right' ? `${GUTTER}px` : null}
      >
        <Panel
          part="panel"
          blankMenu={() => blankMenu(shownView('panel'))}
          views={partViews('panel')}
          bind:active={viewActive.panel}
          maximized={panelMaximized}
          onmaximize={canMaximize ? () => (panelMaximized = !panelMaximized) : undefined}
          onclose={() => setPanel(false)}
          closeKey={keyOf('toggle-panel')}
          menu={[
            submenu('Panel Position', ['move-panel-top', 'move-panel-left', 'move-panel-right', 'move-panel-bottom']),
            submenu('Align Panel', [
              'align-panel-center',
              'align-panel-justify',
              'align-panel-left',
              'align-panel-right',
            ]),
            { label: 'Hide Panel', keybinding: keyOf('toggle-panel'), run: () => setPanel(false) },
          ]}
        >
          {#snippet actions()}{@render containerActions(shownView('panel'))}{/snippet}
          {@render containerBody(shownView('panel'), 'panel')}
        </Panel>
      </div>
    {/if}
    {#if sideParts.secondary}
      {#if !sideParts.maximized}<Sash
          part={sidebarRight ? 'left' : 'right'}
          bind:size={() => secondaryShown, (to) => (secondaryWidth = to === secondaryRoom ? SECONDARY_DEFAULT : to)}
          oncollapse={(hidden) => hidden && (sideParts.secondary = false)}
          min={SIDEBAR_MIN}
          max={Math.max(SIDEBAR_MIN, windowWidth - EDITOR_ROOM - (sideParts.sidebar ? sidebarWidth : 0))}
          defaultSize={secondaryRoom}
          label="secondary side bar"
          bind:node={sashNodes.s2}
          start={crossing('s2', 'start')}
          end={crossing('s2', 'end')}
        />{/if}
      <div class="secondary-place" style:width={sideParts.maximized ? null : `${secondaryShown - GUTTER}px`}>
        <Panel
          name="Secondary Side Bar"
          part="secondary"
          blankMenu={() => blankMenu(shownView('secondary'))}
          views={partViews('secondary')}
          bind:active={viewActive.secondary}
          onclose={() => (sideParts.secondary = false)}
          closeKey={keyOf('toggle-secondary-side-bar')}
          maximized={!!sideParts.maximized}
          onmaximize={() => maximizeSecondary(!sideParts.maximized)}
        >
          {#snippet actions()}{@render containerActions(shownView('secondary'))}{/snippet}
          {@render containerBody(shownView('secondary'), 'secondary')}
        </Panel>
      </div>
    {/if}
  </div>
  <!-- (the menus of views that can be in any part) -->
  {#if cardGear && modCard.mod}
    <Menu
      entries={manageMenu(modCard.mod)}
      x={cardGear.x}
      y={cardGear.y}
      alignRight
      selectFirst={cardGear.keyboard}
      onclose={() => (cardGear = null)}
    />
  {/if}
  {#if pageMenu && openDownload}
    <Menu
      entries={downloads.menu(openDownload)}
      x={pageMenu.x}
      y={pageMenu.y}
      alignRight
      selectFirst={pageMenu.keyboard}
      onclose={() => (pageMenu = null)}
    />
  {/if}
  <!-- A container's content and, while it holds one view, that view's actions (its title's: VS Code's single view
       has no header; several have theirs in their panes' headers). -->
  {#snippet containerActions(c: string)}
    {#if c === 'explorer' && here}
      <button
        class="icon-button"
        aria-label="Refresh Explorer"
        {@attach hover({ text: 'Refresh Explorer' })}
        onclick={() => void (gameFolder.load(), found.load())}
      >
        <span class="codicon codicon-refresh"></span>
      </button>
      <FoldButton
        groups={gameFolder.hasFolders}
        folded={gameFolder.allFolded}
        what="Folders in Explorer"
        onfold={(fold) => (fold ? gameFolder.collapseAll() : void gameFolder.expandAll())}
      />
    {/if}
    {#if c === 'saves' && here}
      <button
        class="icon-button"
        aria-label="Refresh"
        {@attach hover({ text: 'Refresh' })}
        onclick={() => void loadSaves()}
      >
        <span class="codicon codicon-refresh"></span>
      </button>
      <FoldButton
        groups={!!savesTree?.hasGroups()}
        folded={!!savesTree?.allFolded()}
        onfold={(fold) => savesTree?.foldAll(fold)}
      />
    {/if}
    {#if c === 'conflicts' && here}
      <button
        class="icon-button"
        aria-label="Open in Editor"
        {@attach hover({ text: 'Open in Editor: Every Two Mods, and the Rules' })}
        onclick={() => openConflicts()}
      >
        <span class="codicon codicon-go-to-file"></span>
      </button>
    {/if}
    {#if c === 'conflicts' && here && (someIgnored || listState['show-ignored-conflicts'])}
      <button
        class={['icon-button', { checked: listState['show-ignored-conflicts'] }]}
        aria-label="Show Ignored Conflicts"
        aria-pressed={listState['show-ignored-conflicts']}
        {@attach hover({ text: 'Show Ignored Conflicts' })}
        onclick={() => (listState['show-ignored-conflicts'] = !listState['show-ignored-conflicts'])}
      >
        <span class="codicon codicon-eye"></span>
      </button>
    {/if}
    {#if c === 'conflicts' && here && conflicts.length}
      <FoldButton
        groups={!!conflictsTree}
        folded={!!conflictsTree?.allFolded()}
        onfold={(fold) => conflictsTree?.foldAll(fold)}
      />
    {/if}
    {#if c === 'tools' && here}
      <ToolStart
        label={tools.name(tools.chosen)}
        runLabel={tools.runLabel(tools.chosen)}
        cannot={tools.problem(tools.chosen)}
        choices={tools.choices}
        onrun={() => void tools.run(tools.chosen)}
      />
      <button class="icon-button" aria-label="Add Tool..." {@attach hover({ text: 'Add Tool...' })} onclick={tools.add}>
        <span class="codicon codicon-add"></span>
      </button>
    {/if}
    {#if shownViews(c).length === 1}{@render viewActions(shownViews(c)[0])}{/if}
  {/snippet}
  {#snippet containerBody(c: string, at: Location)}
    <Guard what="This view" of={c}>
      {#if !here && isBuiltIn(c)}{@render noGame(NO_GAME[c] ?? 'what it has', true)}
      {:else if c === 'explorer'}<div class="explorer-folder" bind:this={explorerPanes}>
          <GameFolderTree
            bind:this={gameFolderTree}
            folder={gameFolder}
            place={`explorer|${profileTab}`}
            onopen={gameFolder.open}
            onactive={gameFolder.follow}
          />
        </div>
        {#if current?.game.found.length}
          {#if sections[FOUND]}<div class="explorer-sash" {@attach sash(foundSash())}></div>{/if}
          <SideSection
            title="Found Files"
            fill
            min={PANE_MIN}
            grow={foundShare}
            open={sections[FOUND] ?? false}
            ontoggle={(open) => (sections = { ...sections, [FOUND]: open })}
            badge={found.folders.reduce((n, f) => n + f.files.length, 0) || undefined}
          >
            <FoundTree bind:this={foundTree} {found} game={current.game} place={`found|${current.game.id}`} />
          </SideSection>
        {/if}
      {/if}
      {#if here && c === 'conflicts'}<ConflictsTree
          bind:this={conflictsTree}
          read={conflictsRead}
          {conflicts}
          ignored={someIgnored}
          menu={conflictMenu}
          place={`conflicts|${profileTab}`}
          onkey={conflictKey}
          onopen={(row) => {
            const mod = modOf(row.mod);
            void (mod ? openMod(mod, 'conflicts') : showMod(row.mod));
          }}
          onactive={(row) => void look(row, 'view')}
        />{/if}
      {#if here && c === 'plugins' && current}<PluginsView
          bind:this={plugins.view}
          game={current.game.name}
          read={plugins.read}
          list={plugins.list}
          locked={isRunning ? `${current.game.name} is running` : undefined}
          menu={plugins.menu}
          ontoggle={plugins.toggle}
          onmove={plugins.move}
          onopen={plugins.open}
          onactive={(row) => followMod(row.plugin?.owner ?? undefined)}
          onkey={plugins.key}
          place={`plugins|${profileTab}`}
          loot={plugins.list?.advised ? loot.read : null}
          said={loot.byPlugin}
          onmessages={() => showLootMessages()}
          bind:search={plugins.search}
        />{/if}
      {#if here && c === 'saves'}
        {#if current}<SavesTree
            bind:this={savesTree}
            read={saves}
            needs={saveNeeds}
            made={savesMade}
            menu={savesMenu}
            place={`saves|${profileTab}`}
            onkey={savesKey}
            onopen={(row) => openSave(ownHost, row)}
          />{/if}
      {/if}
      {#if here && c === 'collections'}
        {#if current}{const game = $derived(current.game.id)}<CollectionsView
            bind:this={collections.view}
            {game}
            adult={nexus.adult}
            bind:query={() => collections.searches[game] ?? '', (typed) => (collections.searches[game] = typed)}
            bind:folded={sections}
            bind:hidden={hiddenSections}
            browse={(search, offset) =>
              invoke<CollectionsFound | null>('collections', { game, search, offset, adult: nexus.adult.shown })}
            onopen={(card) => void collections.open(game, card)}
            menu={(card) => collections.menu(game, card.slug, () => void collections.open(game, card))}
            installed={collections.installed}
            onopeninstalled={(c) => void collections.openSlug(game, c.slug)}
            onupdate={(c) => void collections.reviewUpdate(c)}
            installedMenu={(c) =>
              collections.menu(game, c.slug, () => void collections.openSlug(game, c.slug), [
                {
                  label: newerRevision(c) ? `Update to Revision ${c.latest}` : 'Update',
                  disabled: !newerRevision(c),
                  run: () => void collections.reviewUpdate(c),
                },
              ])}
          />{/if}
      {/if}
      {#if here && c === 'tools'}
        {#if current}<ToolsView
            bind:this={tools.view}
            emptyActions={entries(['add-tool'])}
            game={current.game.name}
            read={tools.read}
            gameExe={tools.list.gameExe}
            tools={tools.list.tools}
            missing={tools.list.missing}
            made={tools.list.made}
            madeEntry={(tool) => tools.madeEntry(tool)}
            outdated={new Map(
              list.outdated.map((o) => [makerOf(tools.list, o.mod), `What it made: ${outdatedText(o)}`]),
            )}
            bind:chosen={tools.chosen}
            canRun={tools.problem}
            onrun={(i) => void tools.run(i)}
            onchange={(list) => void tools.save(list)}
            onprogram={(i) => void tools.changeProgram(i)}
            onarguments={(i) => tools.edit(i, 'arguments')}
            onstartin={(i) => tools.edit(i, 'startIn')}
            onoutput={tools.chooseOutput}
            showEntries={(name) => showEntries(name, { named: true })}
            onreveal={(i) => void call('reveal_tool', { game: current?.game.id, index: i < 0 ? null : i })}
          />{/if}
      {/if}
      <!-- (a container with a tree of its own: under it only the views moved into it) -->
      {#if (!TREES.includes(c) && (here || !isBuiltIn(c))) || shownViews(c).length}<ViewPanes
          container={c}
          views={shownViews(c)}
          location={at}
          horizontal={at === 'panel' && panelAcross}
          label={(v) => VIEW_LABELS[v] ?? v}
          body={viewBody}
          paneActions={viewActions}
          bind:sections
        />{/if}
    </Guard>
  {/snippet}
  <!-- The views, whichever part holds them: their title actions and their content. -->
  {#snippet viewActions(id: string)}
    {#if id === 'output'}<OutputActions
        {output}
        games={loggedGames}
        bind:filterBox={outputFilter}
        filterInHeader={!outputNarrow}
        defaultLevel={settings['log-level']}
        onsetdefault={(level) => changeSetting('log-level', level)}
        onreport={openReport}
      />
    {:else if here && id === 'mod' && (modCard.mod ?? openDownload)}
      {#if modSteps}<Steps {...modSteps} />{/if}
      <button
        class="icon-button"
        aria-label="Go Back"
        disabled={!canGoBack}
        {@attach hover({ text: `Go Back (${keyOf('go-back')})` })}
        onclick={() => void step(-1)}
      >
        <span class="codicon codicon-arrow-left"></span>
      </button>
      {#if openDownload}<button
          class="icon-button"
          aria-label="Open on Nexus Mods"
          {@attach hover({
            text:
              openDownload.modId === null || !nexusDomain
                ? "Stroma doesn't know this download's page on Nexus Mods"
                : 'Open on Nexus Mods',
          })}
          disabled={openDownload.modId === null || !nexusDomain}
          onclick={() => openDownload && downloads.openPage(openDownload.modId)}
        >
          <span class="codicon codicon-link-external"></span>
        </button>
      {:else if !listShown || sideParts.maximized}
        <button
          class="icon-button"
          aria-label="Go to Mod List"
          {@attach hover({ text: 'Go to Mod List' })}
          onclick={() => modCard.name !== undefined && void showInModList(modCard.name)}
        >
          <span class="codicon codicon-go-to-file"></span>
        </button>
      {/if}
    {/if}
  {/snippet}
  {#snippet viewBody(id: string)}
    {#if id === 'output'}<OutputView
        bind:this={outputView}
        bind:narrow={outputNarrow}
        bind:filterBox={outputFilter}
        {output}
        onfind={() => outputFilter?.focus()}
      />
    {:else if !here}{@render noGame(NO_GAME[id] ?? 'what it has')}
    {:else if id === 'mod' && openDownload}
      <!-- svelte-ignore a11y_no_static_element_interactions -->
      <div class="mod-view" onkeydown={modViewKey}>
        <ModPage
          download={openDownload}
          page={openPage}
          version={versionTold(openDownload, downloads.waiting(openDownload), openPage?.version)}
          pageUrl={openDownload.modId !== null && nexusDomain
            ? `https://www.nexusmods.com/${nexusDomain}/mods/${openDownload.modId}`
            : null}
          nexus={openDownload.modId !== null && nexusDomain ? cardNexusPage : undefined}
          waiting={downloads.waiting(openDownload).length}
          oninstall={(a) => installing.install([downloads.archive(a.file)])}
          oninstallmod={() => openDownload && void downloads.installWaiting(openDownload)}
          onget={() => openDownload?.modId != null && void downloads.getMod(openDownload.modId)}
          onmanage={(at) => (pageMenu = at)}
          onlink={openLink}
          getLabel={downloads.getLabel}
          doing={downloads.doing}
          archiveMenu={downloads.archiveMenu}
        />
      </div>
    {:else if id === 'mod'}
      {@render modView()}
    {/if}
  {/snippet}
  <!-- A view of a game's on a tab without one (VS Code's "You have not yet opened a folder", its button under it). -->
  {#snippet noGame(what: string, takes = false)}
    <div class="no-game">
      <p>Open a game to see {what}.</p>
      {#if current}
        <button class="monaco-button primary" onclick={backToGame} {@attach takes && takesFocus()}>
          Open {current.game.name}
        </button>
      {/if}
    </div>
  {/snippet}
  {#snippet modView()}
    {const mod = $derived(modCard.mod)}
    {const target = $derived(targetOf(current))}
    {#if modCard.output && current}
      {@render outputPage()}
    {:else if mod && target && current}
      {#key `${target.profile}|${modCard.place}`}
        {@render modViewOf(mod, target, current)}
      {/key}
    {:else}
      <p class="view-message">Select a mod in the mod list to see it here.</p>
    {/if}
  {/snippet}
  {#snippet outputPage()}
    {const { area } = modCard}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="mod-view" onkeydown={modViewKey}>
      <ModWindow
        bind:this={area.view}
        mod={null}
        pageUrl={null}
        files={area.files}
        conflicts={conflicts.find((m) => m.name === OUTPUT)}
        {conflictsRead}
        running={isRunning}
        bind:tab={area.open.tab}
        actions={outputActions()}
        onlink={openLink}
        onhide={() => {}}
        onnotes={async () => true}
        fileMenu={area.fileMenu}
        fileKey={area.fileKey}
        canMove={area.canMove}
        onmovefiles={area.moveInto}
        onaddfiles={area.addFiles}
        blankMenu={area.blankMenu}
        naming={area.naming}
        bind:typed={area.typed}
        nameWrong={area.nameWrong}
        onnamed={area.endNaming}
        isCut={area.isCut}
        {conflictMenu}
        onreveal={(rows) => revealInWindow(area, rows)}
        ontext={area.openText}
      />
    </div>
  {/snippet}
  {#snippet modViewOf(mod: Entry, target: Target, view: GameView)}
    {const { area } = modCard}
    {const name = untrack(() => mod.name)}
    {const of = untrack(() => target)}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="mod-view" onkeydown={modViewKey}>
      <ModWindow
        bind:this={area.view}
        {mod}
        page={mod.nexusId == null ? undefined : downloads.pages[mod.nexusId]}
        pageUrl={mod.nexusId != null && nexusDomain
          ? `https://www.nexusmods.com/${nexusDomain}/mods/${mod.nexusId}`
          : null}
        files={area.files}
        conflicts={conflicts.find((m) => m.name === mod.name)}
        {conflictsRead}
        running={isRunning}
        bind:tab={modCard.tab}
        actions={modButtons(mod)}
        manage={(at) => (cardGear = at)}
        onlink={openLink}
        onhide={(file) => area.hideFiles([file], !file.hidden)}
        onnotes={(notes) => saveNotes(name, notes, of)}
        fileMenu={area.fileMenu}
        fileKey={area.fileKey}
        canMove={area.canMove}
        onmovefiles={area.moveInto}
        onaddfiles={area.addFiles}
        blankMenu={area.blankMenu}
        naming={area.naming}
        bind:typed={area.typed}
        nameWrong={area.nameWrong}
        onnamed={area.endNaming}
        isCut={area.isCut}
        {conflictMenu}
        onreveal={(rows) => revealInWindow(area, rows)}
        nexus={cardNexus.download && nexusDomain ? cardNexusPage : undefined}
        reshade={mod.reshade ? cardReShade : undefined}
        ontext={area.openText}
        place={cardPlace}
        pairs={cardConflicts}
        taken={modNames(mod)}
        onrename={(to) => modActions.rename(mod, to)}
      />
    </div>
    {#snippet cardReShade()}
      <ReShadeTab
        {reshade}
        oncheck={() => misfitsHost.checkFiles(view.game.id)}
        running={isRunning}
        profile={target.profile}
        onmod={(name) => {
          const other = modOf(name);
          if (other) void openMod(other);
        }}
      />
    {/snippet}
    {#snippet cardPlace()}
      <!-- (beside the list, that shows its place) -->
      {#if !listShown || sideParts.maximized}
        <ModPlace
          entries={view.entries}
          name={mod.name}
          standing={cardStanding}
          locked={isRunning ? `${view.game.name} is running` : undefined}
          onmove={(by) => void modActions.nudge([mod], by).then(() => sayPlace(mod.name))}
          onshow={(other) => void modCard.show(other)}
          menu={(other) => [
            ...(other.name === mod.name ? [] : [{ label: 'Show Mod', run: () => void modCard.show(other) }]),
            { label: 'Go to Mod List', run: () => void showInModList(other.name) },
          ]}
        />
      {/if}
    {/snippet}
    {#snippet cardConflicts()}
      <CardConflicts
        pairs={conflictPairs}
        name={mod.name}
        looked={lookedAt?.match}
        buttons={(pair) => pairButtons(pair, mod.name)}
        onactive={(row) => void look(row, 'page')}
        menu={conflictPageMenu}
        onopen={(row) => openConflictRow(row, mod.name)}
        onkey={conflictPageKey}
      />
    {/snippet}
  {/snippet}
  <DragLabel />
  <GroupDrop />
  {#if viewDrag.overlay && viewDrag.overlay.of !== 'editor'}
    <!-- VS Code's drop overlay over a container's content (viewPaneContainer.ts ViewPaneDropOverlay): where the
         dragged views would go; after its first place it glides from pane to pane (paneview.css:147-160). -->
    <div
      class={['view-drop-overlay', { panel: viewDrag.overlay.of === 'panel' }]}
      style:left="{viewDrag.overlay.x}px"
      style:top="{viewDrag.overlay.y}px"
      style:width="{viewDrag.overlay.w}px"
      style:height="{viewDrag.overlay.h}px"
      {@attach settled}
    ></div>
  {/if}
  {#if viewDrag.image}
    <!-- A dragged view's tab under the pointer (the browser's drag image of the tab, in VS Code). -->
    <div
      class="view-drag-image"
      style:left="{viewDrag.image.x}px"
      style:top="{viewDrag.image.y}px"
      {@attach holds(viewDrag.image.node)}
    ></div>
  {/if}
  {#if statusBarVisible}<StatusBar
      profile={here?.game.profile ?? null}
      game={gameLabel}
      outside={here?.game.outside === 'on' ? outsideTip(here.game) : null}
      trying={here && importReports.trying(here.game.id) ? triedTip(importReports.trying(here.game.id)!.manager) : null}
      ontrying={() => {
        const moved = here && importReports.trying(here.game.id);
        if (moved) otherManagers.pickEnd(here!.game, moved);
      }}
      {enabled}
      total={mods.length}
      updates={(here && !listLocked && updatesOf[here.game.id]) || 0}
      onupdates={() => void showSide('downloads')}
      ongame={showHome}
      onoutside={() => void outsideOff()}
      onprofile={command('open-profile').run}
      onenabled={command('open-mod-list').run}
      message={statusMessage}
      progress={operations.hidden ?? progress.text}
      onprogress={() => notifications.show()}
      bell={{
        icon: notifications.bellIcon,
        tip: notifications.bellTip,
        side: BELL_SIDE[settings['notifications-position']],
        run: () => notifications.toggle(),
      }}
      api={nexus.apiItem}
      gameColor={settings['status-bar-game-color']}
      ongamecolor={() => void changeSetting('status-bar-game-color', !settings['status-bar-game-color'])}
      onchoosecolor={here ? chooseColor : undefined}
      bind:hidden={hiddenStatusItems}
      onhide={() => (statusBarVisible = false)}
    />{/if}
</div>

<style>
  /* The shell shows between the parts, each a card on it (floatingPanels.css:24-29): 4 px at the sides and above the
     status bar, none under the title bar. The activity bar and the side bar are cards of their own. */
  .app {
    height: 100vh;
    display: flex;
    flex-direction: column;
    background: var(--shell);
  }
  /* The parts in a grid (its areas, columns and rows set inline: `grid` above). */
  .body {
    flex: 1;
    display: grid;
    min-height: 0;
    padding: 0 var(--gutter) var(--gutter);
  }
  .body > :global(nav.activity) {
    grid-area: act;
  }
  .body > :global(aside.sidebar) {
    grid-area: side;
  }
  .body > :global([aria-label='Resize side bar']) {
    grid-area: s1;
  }
  .body > :global([aria-label='Resize panel']) {
    grid-area: hs;
  }
  .body > :global([aria-label='Resize secondary side bar']) {
    grid-area: s2;
  }
  .editor.hidden,
  .editor-group.hidden {
    display: none;
  }
  .panel-place {
    grid-area: pan;
    display: flex;
    min-height: 0;
  }
  /* The secondary side bar: a panel card in the side bar's colour (auxiliaryBarPart.css: sideBar.background;
     measured live, 1.146). */
  .view-drop-overlay {
    position: fixed;
    z-index: 10000;
    pointer-events: none;
    background: var(--side-bar-drop);
  }
  .view-drop-overlay.panel {
    background: var(--panel-section-drop);
  }
  .view-drop-overlay:global(.moving) {
    transition:
      top 70ms ease-out,
      left 70ms ease-out,
      width 70ms ease-out,
      height 70ms ease-out;
  }
  .view-drag-image {
    position: fixed;
    z-index: 1000;
    opacity: 0.6;
    pointer-events: none;
  }
  .mod-view {
    height: 100%;
  }
  .no-game {
    padding: 8px 20px;
    line-height: 1.4;
  }
  .no-game p {
    margin: 0 0 13px;
  }
  .no-game .monaco-button {
    width: 100%;
    max-width: 300px;
  }
  .secondary-place {
    grid-area: aux;
    --panel-bg: var(--surface);
    flex: none;
    display: flex;
    min-width: 0;
  }
  /* The editor card (modernUI/editorBorder.css): a real 1 px border, 8 px corners. */
  /* Files dragged over the window (editordroptarget.css: over the whole group, editorGroup.dropBackground, fading in
     over 150 ms; High Contrast: a 2 px dashed outline in activeContrastBorder). Above the editor's content. */
  .drop-overlay {
    position: absolute;
    inset: 0;
    z-index: 50;
    pointer-events: none;
    display: grid;
    place-items: center;
    opacity: 0;
    background: var(--editor-drop);
    transition: opacity 150ms ease-out;
  }
  .drop-overlay.dropping {
    opacity: 1;
  }
  /* (editordroptarget.css .drop-into-prompt) */
  .drop-overlay span {
    padding: 6px 12px;
    border-radius: 4px;
    font-size: 13px;
    color: var(--fg);
    background: var(--widget-bg);
  }
  :global(:root[data-theme$='-hc']) .drop-overlay {
    outline: 2px dashed var(--contrast-active-border);
    outline-offset: -2px;
  }
  @media (prefers-reduced-motion: reduce) {
    .drop-overlay {
      transition: none;
    }
  }
  .editor {
    grid-area: ed;
    position: relative;
    min-height: 0;
    min-width: 0;
    display: flex;
    flex-direction: column;
    background: var(--editor-bg);
    border: 1px solid var(--surface-border);
    border-radius: var(--radius-l);
    overflow: hidden;
  }
  /* A group of tabs, in the order of the page over the whole room until there are several. A line of 1 px at its near edges
     parts it from the ones before it (splitview.css .separator-border, editorGroup.border; measured live, 1.150). */
  .editor-group {
    position: absolute;
    outline: none;
    inset: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .editor-group.line-left::before,
  .editor-group.line-top::after {
    content: '';
    position: absolute;
    z-index: 5;
    top: 0;
    left: 0;
    background: var(--group-border);
    pointer-events: none;
  }
  .editor-group.line-left::before {
    width: 1px;
    height: 100%;
  }
  .editor-group.line-top::after {
    width: 100%;
    height: 1px;
  }
  .group-sash {
    --corner-at: calc(var(--gutter) * -1);
    position: absolute;
    z-index: 35;
    display: flex;
    flex-direction: column;
    height: 4px;
    margin-top: -2px;
  }
  .group-sash.across {
    flex-direction: row;
    width: 4px;
    margin: 0 0 0 -2px;
  }
  /* The Explorer: the game's folder, and Found Files under it with their sash (as ViewPanes'). */
  .explorer-folder {
    flex: 1 1 0;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .explorer-sash {
    position: relative;
    z-index: 5;
    flex: none;
    height: 4px;
    margin: -2px 0;
    touch-action: none;
    cursor: ns-resize;
  }
  .explorer-sash:global(.hover) {
    background: var(--focus);
  }
  /* (the mod list's count of hidden mods, beside its View button) */
  .hidden-mods {
    padding: 0 6px;
    margin-right: 2px;
    border-radius: 4px;
    font-size: 12px;
    line-height: 20px;
    color: var(--fg-description);
    cursor: pointer;
  }
  .hidden-mods:hover {
    background: var(--toolbar-hover);
    color: inherit;
  }
</style>
