<script lang="ts">
  import { OWN_ICONS, ownWord } from '#lib/workbench/own.ts';
  import { isWaiting } from '#lib/updates.ts';
  import type { Subject, Work } from '#lib/workbench/operations.svelte.ts';
  /*
   * The side bar's Mods view (workbench/browser/parts/sidebar/*, Modern UI's floatingPanels.css): a card with its
   * title and buttons, and the view's sections (SideSection.svelte). Profiles lists the game's profiles: click one to
   * make it active; its rename and delete buttons show on hover, as VS Code's tree row actions. A profile's
   * name is typed in place (RenameBox), a new one's in a row after the profile it copies, as the Explorer's. Context menus as VS
   * Code's: the title's (the sections, ticked; Hide Primary Side Bar), a section header's (Hide '<section>'; the
   * sections) and a profile's (as the explorer's row: New Profile..., Rename... F2, Delete). The last section shown
   * can't be hidden. The title's "..." (Views and More Actions...) holds what VS Code's Extensions view keeps there:
   * Install Mod from File... (its Install from VSIX...).
   *
   * The Downloads view (#10) is VS Code's Extensions view in the same card: a search box under the title (its
   * header: 41 px, the box 26 px, 4 px 8 px in), then sections whose headers count their rows, each a DownloadList.
   * A row's right-click menu is its Manage menu.
   *
   * It shows one view container (src/lib/views.ts): Mods' or Downloads' sections, with any view dropped among them
   * (`panes`: their order, sections and views; a view's pane fills the room it gets, as ViewPanes' do), or a container
   * of moved views (`view` 'container': its title `label`, `titleActions`, and ViewPanes as `children`). The
   * sections' room takes dropped views (`data-drop-container`, lib/viewdrag.svelte.ts).
   */
  import LoadState from './LoadState.svelte';
  import Welcome from './Welcome.svelte';
  import { type Loaded } from '#lib/loaded.ts';
  import { tick, untrack } from 'svelte';
  import { scrollbar } from '#lib/scrollbar.ts';
  import { byName, nameProblem, sizeOf } from '#lib/format.ts';
  import { hover } from '#lib/hover.ts';
  import { contextmenu, isBlank } from '#lib/contextmenu.svelte.ts';
  import { reveal } from '#lib/dom.ts';
  import { finds } from '#lib/finds.ts';
  import { focusFrame, keepsFocus } from '#lib/focus.ts';
  import { pressOf } from '#lib/keybindings.ts';
  import { ListState } from '#lib/list.svelte.ts';
  import { toolbar } from '#lib/keys.ts';
  import type { Snippet } from 'svelte';
  import type {
    Download,
    DownloadsSort,
    DownloadUpdate,
    DownloadsView,
    MenuEntry,
    NexusPage,
    Profile,
  } from '#lib/types.ts';
  import type { PageFile } from '#lib/pagefiles.ts';
  import { isMovable, sectionsOf } from '#lib/views.ts';
  import type { Dragged } from '#lib/drag.svelte.ts';
  import { viewDrag } from '#lib/viewdrag.svelte.ts';
  import { keepsScroll } from '#lib/place.ts';
  import SearchBox from './SearchBox.svelte';
  import DownloadList from './DownloadList.svelte';
  import { menuButton } from '#lib/menubutton.ts';
  import Menu from './Menu.svelte';
  import RenameBox from './RenameBox.svelte';
  import SideSection from './SideSection.svelte';

  let {
    view = 'mods',
    profiles,
    activeProfile,
    modCount,
    width,
    onswitch,
    onnewprofile,
    onrenameprofile,
    ondeleteprofile,
    profileEntries = () => [],
    onaddgame,
    onrefresh,
    more,
    sections = $bindable({}),
    hiddenSections = $bindable([]),
    query = $bindable(''),
    onhide,
    hideKey,
    layoutMenu = [],
    right = false,
    alone = false,
    downloads = null,
    downloadsRead,
    pages = {},
    loadingPages = false,
    selectedDownload = $bindable(null),
    oninstalldownload,
    downloadMenu,
    downloadWork,
    downloadWaiting,
    trackedMods,
    downloadKey = () => false,
    game = '',
    downloadsMore = [],
    downloadsEmpty = [],
    downloadsSort = 'name',
    onopendownloads,
    onbrowse,
    onopendownload,
    onlookdownload,
    draggedDownloads,
    updates = {},
    onupdate,
    container = view,
    panes,
    label,
    paneLabel = (v) => v,
    paneBody,
    paneActions,
    titleActions,
    blankMenu,
    children,
  }: {
    /** The view it shows: a built-in one, or a container of moved views. */
    view?: 'mods' | 'downloads' | 'container';
    /** The open game's profiles (none while no game is set up). */
    profiles: Profile[];
    activeProfile: string;
    /** The game's mods, for each profile's count of those it has on ("2 of 4 mods on"). */
    modCount: number;
    /** Its width in px (the sash beside it sets it). */
    width: number;
    /** A profile was clicked: make it active and show its mod list. */
    /** A profile picked: a click previews its tab, a double-click keeps it open (`preview` false). */
    onswitch: (profile: string, preview: boolean) => void;
    /** A new profile `name`, a copy of `from`. */
    onnewprofile: (name: string, from?: string) => void;
    /** A profile renamed. */
    onrenameprofile: (old: string, name: string) => void;
    ondeleteprofile: (profile: string) => void;
    /** A profile's right-click menu. */
    profileEntries?: (profile: string) => MenuEntry[];
    onaddgame: () => void;
    onrefresh: () => void;
    /** The "..." menu's entries. */
    more: MenuEntry[];
    /** Its sections' open states by title (remembered: State.toml); a section not in it has its own default. */
    sections?: Record<string, boolean>;
    /** Sections hidden from the context menus, by title (State.toml). */
    hiddenSections?: string[];
    /** The Downloads view's search: rows whose name, author or file names have it. */
    query?: string;
    /** Hide Primary Side Bar. */
    onhide: () => void;
    /** Hide Primary Side Bar's shortcut in force, for its menu entry. */
    hideKey?: string;
    /** The title's menu entries about the layout (Activity Bar Position, Move Primary Side Bar ...), before Hide. */
    layoutMenu?: MenuEntry[];
    /** Right of the editor: joined to the activity bar on its right. */
    right?: boolean;
    /** No activity bar beside it: a card of its own. */
    alone?: boolean;
    /** The Downloads view's contents (none until read). */
    downloads?: DownloadsView | null;
    /** How the reading of them stands. */
    downloadsRead?: Loaded<unknown>;
    /** The Nexus pages read so far, by page id. */
    pages?: Record<number, NexusPage>;
    /** Nexus pages are being read (the Downloads list's rows waiting for theirs show skeletons). */
    loadingPages?: boolean;
    /** The selected download's key. */
    selectedDownload?: string | null;
    /** A download's Install. */
    oninstalldownload?: (download: Download) => void;
    /** A download's Manage menu (its gear's and its right-click menu). */
    /** What runs on a download now, for its button. */
    downloadWork?: (mod: Subject) => Work | undefined;
    /** A mod's downloaded files that wait for Install. */
    downloadWaiting?: (download: Download) => PageFile[];
    /** The mods the account tracks, by page id. */
    trackedMods?: ReadonlySet<number>;
    downloadMenu?: (download: Download, picked?: Download[]) => MenuEntry[];
    /** A key of the Downloads lists on their rows; whether it was used. */
    downloadKey?: (e: KeyboardEvent, download: Download, picked: Download[]) => boolean;
    /** The game shown (the lists' places are kept by it). */
    game?: string;
    /** The Downloads view's "..." menu. */
    downloadsMore?: MenuEntry[];
    /** What the Downloads view offers while it is empty. */
    downloadsEmpty?: MenuEntry[];
    /** What the Downloads view is sorted by. */
    downloadsSort?: DownloadsSort;
    /** Open Downloads Folder. */
    onopendownloads?: () => void;
    /** Browse Nexus Mods: the game's Nexus Mods tab (#87). */
    onbrowse?: () => void;
    /** A download's page was asked for (a double click, or Enter). */
    onopendownload?: (download: Download) => void;
    /** The user went to a download. */
    onlookdownload?: (download: Download) => void;
    /** What downloads are when they are dragged into the mod list. */
    draggedDownloads?: (downloads: Download[]) => { dragged: Dragged; label: string } | null;
    /** The installed downloads' updates, by download key. */
    updates?: Record<string, DownloadUpdate[]>;
    /** A download's "Update to ...". */
    onupdate?: (download: Download) => void;
    /** The container's id, for drops. */
    container?: string;
    /** The built-in view's sections and the views dropped among them, in order (default: its sections). */
    panes?: string[];
    /** The title (a container of moved views). */
    label?: string;
    /** A dropped view's name, its content and its actions. */
    paneLabel?: (view: string) => string;
    paneBody?: Snippet<[string]>;
    paneActions?: Snippet<[string]>;
    /** A container of moved views: its title's actions (its one view's), and its content. */
    titleActions?: Snippet;
    /** The menu of its empty space: what the view can do itself. */
    blankMenu?: () => MenuEntry[];
    children?: Snippet;
  } = $props();

  const SECTIONS = $derived(view === 'container' ? [] : sectionsOf(view));
  const order = $derived(panes ?? SECTIONS);
  /** The built-in view's name. */
  const title = $derived(view === 'container' ? (label ?? '') : view === 'downloads' ? 'Downloads' : 'Mods');

  /** The open menu: "..." under its button, or a download's Manage under its gear (right edges, as the Output view's
   *  "...": measured). */
  let openMenu = $state<{ of: 'more' | string; x: number; y: number; keyboard: boolean } | null>(null);
  function openMore(button: HTMLElement, keyboard: boolean) {
    if (openMenu?.of === 'more') {
      openMenu = null;
      return;
    }
    const r = button.getBoundingClientRect();
    openMenu = { of: 'more', x: r.right, y: r.bottom, keyboard };
  }
  /** The title's "..." menu; a view with nothing for it has no button. */
  const moreEntries = $derived(view === 'downloads' ? downloadsMore : more);
  const menuEntries = $derived.by((): MenuEntry[] => {
    if (!openMenu) return [];
    if (openMenu.of === 'more') return moreEntries;
    const download = rowOf(openMenu.of);
    return download && downloadMenu ? downloadMenu(download) : [];
  });

  const sectionRows = $derived.by(() => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    const pageOf = (d: Download) => (d.modId === null ? undefined : pages[d.modId]);
    const named = (downloads?.downloads ?? [])
      .filter((d) => {
        if (!words.length) return true;
        const text = [pageOf(d)?.name ?? d.name, pageOf(d)?.author ?? '', ...d.archives.map((a) => a.file)]
          .join(' ')
          .toLowerCase();
        return words.every((w) => text.includes(w));
      })
      .map((d) => ({ d, name: pageOf(d)?.name ?? d.name }));
    // (a tracked mod without a file goes after those with one)
    const weight = (d: Download) =>
      downloadsSort === 'newest' ? (d.archives[0]?.modified ?? 0) : downloadsSort === 'size' ? sizeOf(d) : 0;
    // (those with an update first, however they are sorted: extensionsViews.ts does so with outdated extensions)
    const first = (d: Download) => Number((updates[d.key] ?? []).some(isWaiting));
    const rows = named
      .sort((a, b) => first(b.d) - first(a.d) || weight(b.d) - weight(a.d) || byName(a.name, b.name))
      .map((n) => n.d);
    return {
      'Not Installed': rows.filter((d) => !d.installed.length),
      Installed: rows.filter((d) => d.installed.length),
    } as Record<string, Download[]>;
  });
  const shown = (title: string) => !hiddenSections.includes(title);
  /** A row of the Downloads view by its key. */
  const rowOf = (key: string) => downloads?.downloads.find((d) => d.key === key);

  /** Shows or hides a section; the last one shown stays. */
  function toggleSection(title: string) {
    if (shown(title) && SECTIONS.filter(shown).length === 1) return;
    hiddenSections = shown(title) ? [...hiddenSections, title] : hiddenSections.filter((h) => h !== title);
  }
  const sectionEntries = (): MenuEntry[] =>
    SECTIONS.map((title) => ({
      label: title,
      checked: shown(title),
      disabled: shown(title) && SECTIONS.filter(shown).length === 1,
      run: () => toggleSection(title),
    }));

  function menu(target: Element, keyboard: boolean): MenuEntry[] | null {
    const profile =
      keyboard && target === profileList
        ? list.focused
        : target.closest<HTMLElement>('[data-profile]')?.dataset.profile;
    if (profile != null) {
      list.focus(profile);
      return profileEntries(profile);
    }
    const pane = target.closest('.pane-header')?.closest('.pane') as HTMLElement | null;
    const section = pane && !isMovable(pane.dataset.dropPane ?? '') ? pane.dataset.section : undefined;
    if (section && SECTIONS.includes(section))
      return [
        {
          label: `Hide '${section}'`,
          disabled: SECTIONS.filter(shown).length === 1,
          run: () => toggleSection(section),
        },
        'separator',
        ...sectionEntries(),
      ];
    if (target.closest('.sidebar > .title'))
      return [
        ...(SECTIONS.length ? [...sectionEntries(), 'separator' as const] : []),
        ...layoutMenu,
        { label: 'Hide Primary Side Bar', keybinding: hideKey, run: onhide },
      ];
    if (isBlank(target)) return blankMenu?.() ?? null;
    return null;
  }

  /** A section's open state from `sections` (or `fallback`), kept there when it changes. */
  const section = (title: string, fallback: boolean) => ({
    title,
    open: sections[title] ?? fallback,
    ontoggle: (open: boolean) => (sections = { ...sections, [title]: open }),
  });

  // --- A profile's name typed in place: renaming `of`, or (`copy`) a new one: a copy of `from`, or empty (no `from`),
  //     its row under `of`
  let naming = $state<{ of: string; copy: boolean; from?: string } | null>(null);
  let typedName = $state('');
  const nameWrong = $derived(
    nameProblem(
      'profile',
      typedName,
      profiles.map((p) => p.name).filter((name) => naming?.copy || name !== naming?.of),
    ),
  );
  /** What a profile's row says of its mod list's lock (#147). */
  const [LOCKED, EDITED] = ['Locked mod list', 'edited'];
  let profileList = $state<HTMLElement>();
  /** The profile to focus once its row is there (the one named last). */
  let named: string | null = null;
  $effect(() => {
    const name = profiles.find((p) => p.name === named)?.name; // (profiles read first: the effect follows them)
    if (name === undefined) return;
    named = null;
    untrack(() => focusProfile(name));
  });
  let searchBox = $state<SearchBox>();
  let panesBox = $state<HTMLElement>();
  // (another search starts at its top: extensionsViews.ts setModel)
  let searched = untrack(() => query);
  $effect(() => {
    if (query === searched) return;
    searched = query;
    if (panesBox) panesBox.scrollTop = 0;
  });
  let downloadLists = $state<Record<string, DownloadList | undefined>>({});
  /** Down in the search box: the first section with rows. */
  function focusResults() {
    const id = order.find((o) => shown(o) && (sections[o] ?? true) && sectionRows[o]?.length);
    if (id) downloadLists[id]?.focus();
  }
  let viewBox = $state<HTMLElement>();
  /** The Profiles list: the open profile's row is the selected one, whatever is active. */
  const list = new ListState({
    keys: () => profiles.map((p) => p.name),
    labels: () => profiles.map((p) => p.name),
    onopen: (name) => onswitch(name, true),
    reveal: (index) => reveal(profileList, `[data-profile="${CSS.escape(profiles[index].name)}"]`),
    place: () => `profiles|${game}`,
  });
  // (it follows the open tab, as the Explorer the open file; the focus stays where it is)
  $effect(() => {
    const name = activeProfile;
    if (profileList) untrack(() => list.focus(name, 'alone'));
  });
  function focusProfile(name: string) {
    profileList?.focus({ preventScroll: true });
    list.focus(name);
  }

  /** The focus into the view: its search box (as VS Code's Extensions view), or the profile's row; a container's own
   *  content takes it from the view as it shows. */
  export function focus() {
    if (view === 'container') focusFrame(viewBox);
    else if (view === 'downloads') searchBox?.focus();
    else focusProfile(activeProfile);
  }

  export function renameProfile(name: string) {
    showProfiles();
    typedName = name;
    naming = { of: name, copy: false };
  }
  /** The Profiles section shown and open (a name is typed in its rows). */
  function showProfiles() {
    if (!shown('Profiles')) toggleSection('Profiles');
    sections = { ...sections, Profiles: true };
  }
  /** New Profile... (an empty one: every mod off), or Duplicate... (a copy of `from`): its row, the section shown first. */
  export function newProfile(from?: string) {
    showProfiles();
    typedName = '';
    naming = { of: from ?? activeProfile, copy: true, from };
  }
  async function endNaming(keep: boolean) {
    const at = naming;
    const name = typedName.trim();
    const good = keep && !nameWrong;
    naming = null;
    if (!at) return;
    if (good && (at.copy || name !== at.of)) {
      named = name;
      if (at.copy) onnewprofile(name, at.from);
      else onrenameprofile(at.of, name);
    } else {
      await tick();
      focusProfile(at.of);
    }
  }

  /** The Profiles list's keys: the Explorer's F2 and Delete, Space (opens, as Enter), then every list's. */
  function listKeydown(e: KeyboardEvent) {
    if (e.target !== profileList) return;
    const press = pressOf(e);
    const name = list.focused;
    if (name === null || (press !== 'f2' && press !== 'delete' && press !== 'space')) return void list.keydown(e);
    e.preventDefault();
    if (press === 'f2') renameProfile(name);
    else if (press === 'space') onswitch(name, true);
    else if (profiles.length > 1) ondeleteprofile(name);
  }
</script>

<aside
  data-part="sidebar"
  class={['sidebar', { right, alone }]}
  aria-label={title}
  style:width="{width}px"
  {@attach contextmenu(menu)}
  {@attach view === 'downloads' && finds(() => searchBox?.focus())}
>
  <div class="title">
    <h2>{title}</h2>
    <div class="title-actions" {@attach toolbar({ label: `${title} actions` })}>
      {#if view === 'container'}
        {@render titleActions?.()}
      {:else}
        {#if view === 'mods'}
          <button
            class="icon-button"
            aria-label="Add a game"
            {@attach hover({ text: 'Add a Game...' })}
            onclick={onaddgame}
          >
            <span class="codicon codicon-add"></span>
          </button>
        {/if}
        <button class="icon-button" aria-label="Refresh" {@attach hover({ text: 'Refresh' })} onclick={onrefresh}>
          <span class="codicon codicon-refresh"></span>
        </button>
        {#if view === 'downloads'}
          <button
            class="icon-button"
            aria-label="Browse Nexus Mods"
            {@attach hover({ text: 'Browse Nexus Mods' })}
            onclick={onbrowse}
          >
            <span class="codicon codicon-globe"></span>
          </button>
          <button
            class="icon-button"
            aria-label="Open Downloads Folder"
            {@attach hover({ text: 'Open Downloads Folder' })}
            onclick={onopendownloads}
          >
            <span class="codicon codicon-folder-opened"></span>
          </button>
        {/if}
      {/if}
      {#if moreEntries.length}
        <button
          class={['icon-button', { active: openMenu?.of === 'more' }]}
          aria-label="Views and More Actions..."
          aria-haspopup="menu"
          {@attach hover({ text: 'Views and More Actions...' })}
          {@attach menuButton(openMore)}
        >
          <span class="codicon codicon-ellipsis"></span>
        </button>
      {/if}
    </div>
  </div>

  {#if view === 'container'}
    <div class="panes" data-view-frame tabindex="-1" bind:this={viewBox}>{@render children?.()}</div>
  {:else}
    {#if view === 'downloads'}
      <div class="view-search">
        <SearchBox label="Search Downloads" bind:value={query} bind:this={searchBox} ondown={focusResults} />
      </div>
    {/if}
    <div
      class="panes"
      bind:this={panesBox}
      data-drop-container={container}
      data-orientation="vertical"
      data-location="sidebar"
      {@attach scrollbar({ smooth: 125 })}
      {@attach keepsScroll(`${view}|${game}`)}
    >
      {#if view === 'downloads' && downloadsRead}<LoadState of={downloadsRead} what="the downloads" />{/if}
      {#if view === 'downloads' && downloads && !downloads.downloads.length}
        <Welcome actions={downloadsEmpty}>There are no downloads in {downloads.folder}.</Welcome>
      {/if}
      {#each order as id (id)}
        {#if isMovable(id)}
          <SideSection
            pane={id}
            fill
            {...section(`view:${id}`, true)}
            title={paneLabel(id)}
            min={148}
            onpress={(e, header) => viewDrag.press(e, { kind: 'view', id }, header, 'activity')}
          >
            {#snippet actions()}{@render paneActions?.(id)}{/snippet}
            {@render paneBody?.(id)}
          </SideSection>
        {:else if view === 'downloads'}
          <!-- (the archives in the downloads folder: updates, tracked mods and the download history are the Nexus Mods
               tab's, #87) -->
          {#if shown(id)}
            <SideSection
              {...section(id, true)}
              pane={id}
              badge={downloads ? (sectionRows[id]?.length ?? 0) : undefined}
            >
              <DownloadList
                bind:this={downloadLists[id]}
                place={`downloads|${game}|${id}`}
                menu={(d, picked) => downloadMenu?.(d, picked) ?? null}
                doing={(mod) => downloadWork?.(mod)}
                waiting={(d) => downloadWaiting?.(d) ?? []}
                tracked={trackedMods}
                onkey={downloadKey}
                label={id}
                rows={sectionRows[id] ?? []}
                {pages}
                {loadingPages}
                sort={downloadsSort}
                {updates}
                onupdate={(d) => onupdate?.(d)}
                dragged={draggedDownloads}
                bind:selected={selectedDownload}
                oninstall={(d) => oninstalldownload?.(d)}
                onmanage={(d, at) => (openMenu = { of: d.key, ...at })}
                onopen={onopendownload}
                onactive={onlookdownload}
              />
            </SideSection>
          {/if}
        {:else if id === 'Profiles' && shown('Profiles')}
          {@render profilesSection()}
        {/if}
      {/each}
    </div>
  {/if}
</aside>
{#snippet profilesSection()}
  <SideSection {...section('Profiles', true)} pane="Profiles">
    {#snippet actions()}
      <button
        class="icon-button small"
        aria-label="New profile"
        {@attach hover({ text: 'New Profile' })}
        onclick={() => newProfile()}
      >
        <span class="codicon codicon-add"></span>
      </button>
    {/snippet}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div
      class={['list list-rows', { 'element-focused': list.focused !== null }]}
      role="listbox"
      aria-label="Profiles"
      aria-activedescendant={list.focused === null ? undefined : `profile-${list.focused}`}
      tabindex="0"
      bind:this={profileList}
      onkeydown={listKeydown}
      {@attach keepsFocus()}
    >
      {#each profiles as p (p.name)}
        <!-- A row with inline buttons on hover, as VS Code's trees have. -->
        <div
          id="profile-{p.name}"
          class={['row list-row', { selected: p.name === activeProfile, focused: p.name === list.focused }]}
          role="option"
          aria-label={[
            p.name,
            p.main && 'main',
            p.enabledCount !== null && `${p.enabledCount} of ${modCount} mods on`,
            p.locked && LOCKED,
            p.edited && EDITED,
            ...p.own.filter((o) => o.on).map((o) => `own ${ownWord(o.kind)}`),
          ]
            .filter(Boolean)
            .join(', ')}
          aria-selected={p.name === activeProfile}
          data-profile={p.name}
        >
          {#if naming?.of === p.name && !naming.copy}
            {@render nameBox('Type the new name.')}
          {:else}
            <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions (the list takes the
                 keys) -->
            <div
              class="pick"
              onpointerdown={(e) =>
                viewDrag.press(e, { kind: 'new', id: '', open: () => onswitch(p.name, false) }, p.name, 'editor')}
              onclick={() => {
                list.focus(p.name);
                onswitch(p.name, true);
              }}
              ondblclick={() => onswitch(p.name, false)}
            >
              <span class="name" {@attach hover({ text: p.name, whenCut: true })}>{p.name}</span>
              <!-- (VS Code's lock on a read-only file) -->
              {#if p.locked}<span
                  class="codicon codicon-lock-small own"
                  role="img"
                  aria-label={LOCKED}
                  {@attach hover({ text: p.edited ? `${LOCKED}, ${EDITED}` : LOCKED })}
                ></span>
              {:else if p.edited}<span
                  class="own"
                  {@attach hover({ text: 'Was locked, and may not be as it was made' })}
                >
                  {EDITED}
                </span>{/if}
              {#if p.basedOn}<span
                  class="codicon codicon-extensions own"
                  role="img"
                  aria-label="Based on {p.basedOn.collections.join(', ')}"
                  {@attach hover({
                    text: `Based on ${p.basedOn.collections.map((c) => `'${c}'`).join(', ')}: a copy, without its updates`,
                  })}
                ></span>{/if}
              <!-- (its own saves, settings and Game Output: an icon each) -->
              {#each p.own.filter((o) => o.on) as o (o.kind)}
                <span
                  class="codicon codicon-{OWN_ICONS[o.kind]} own"
                  role="img"
                  aria-label="Own {ownWord(o.kind)}"
                  {@attach hover({ text: `Own ${ownWord(o.kind)}: this profile plays with its own` })}
                ></span>
              {/each}
              <!-- (the one the game is played with, as VS Code's Profiles editor marks its own in use: a tick and a
                   word; the one shown is the row selected) -->
              {#if p.main}<span
                  class="main-mark"
                  {@attach hover({ text: 'Played by Launch on Home and when the game is started outside Stroma' })}
                >
                  <span class="codicon codicon-check"></span>Main
                </span>{/if}
            </div>
            <span class="inline">
              <button
                class="icon-button small"
                tabindex={p.name === list.focused ? 0 : -1}
                aria-label="Rename {p.name}"
                {@attach hover({ text: 'Rename...' })}
                onclick={() => renameProfile(p.name)}
              >
                <span class="codicon codicon-edit"></span>
              </button>
              <button
                class="icon-button small"
                tabindex={p.name === list.focused ? 0 : -1}
                aria-label="Delete {p.name}"
                {@attach hover({ text: profiles.length > 1 ? 'Delete' : "The only profile can't be deleted" })}
                disabled={profiles.length <= 1}
                onclick={() => ondeleteprofile(p.name)}
              >
                <span class="codicon codicon-trash"></span>
              </button>
            </span>
            {#if p.enabledCount !== null}
              <span
                class="count"
                {@attach hover({ text: `${p.enabledCount} of ${modCount} ${modCount === 1 ? 'mod' : 'mods'} on` })}
                aria-label="{p.enabledCount} of {modCount} mods on"
              >
                {p.enabledCount}
              </span>
            {/if}
          {/if}
        </div>
        {#if naming?.of === p.name && naming.copy}
          <div class="row" role="presentation">{@render nameBox('Type the profile name.', `A copy of ${p.name}`)}</div>
        {/if}
      {/each}
    </div>
  </SideSection>
{/snippet}
{#snippet nameBox(label: string, placeholder?: string)}
  <div class="name-place">
    <RenameBox bind:value={typedName} {label} {placeholder} problem={nameWrong} onend={endNaming} />
  </div>
{/snippet}
{#if openMenu}
  <Menu
    entries={menuEntries}
    x={openMenu.x}
    y={openMenu.y}
    alignRight
    selectFirst={openMenu.keyboard}
    onclose={() => (openMenu = null)}
  />
{/if}

<style>
  /* The card (floatingPanels.css:41-69): 1 px border, its left side transparent where it meets the activity bar,
     rounded on the right. */
  .sidebar {
    position: relative;
    display: flex;
    flex-direction: column;
    flex-shrink: 0;
    background: var(--surface);
    border: 1px solid var(--surface-border);
    border-left-color: transparent;
    border-radius: 0 var(--radius-l) var(--radius-l) 0;
    overflow: hidden;
  }
  /* (joined to the activity bar on its right; or alone, a card of its own) */
  .sidebar.right {
    border-left-color: var(--surface-border);
    border-right-color: transparent;
    border-radius: var(--radius-l) 0 0 var(--radius-l);
  }
  .sidebar.alone {
    border-color: var(--surface-border);
    border-radius: var(--radius-l);
  }
  /* The title (padding.css:51-104, fontRamp.css:63-66, sidebarpart.css:11-16): 32 px, its buttons always shown. */
  .title {
    height: 32px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    padding: 0 4px;
  }
  h2 {
    flex: 2;
    margin: 0;
    padding-left: 8px;
    line-height: 32px;
    font-size: 12px;
    font-weight: 600;
    text-transform: capitalize;
    color: var(--fg-side-title);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .title-actions {
    display: flex;
    gap: 4px;
    padding-left: 4px;
    color: var(--fg-icon);
  }
  .panes {
    outline: none;
    position: relative;
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden auto;
  }
  /* List rows (list.css, roundedCorners.css:48-50, padding.css:42-47): 22 px, 4 px in from each side, 4 px corners;
     their colours are every list's (app.css .list-row). */
  .row {
    height: 22px;
    display: flex;
    align-items: center;
    margin: 0 4px;
    padding: 0 4px 0 18px;
    border-radius: var(--radius-s);
  }
  .name-place {
    flex: 1;
    align-self: stretch;
    display: flex;
    margin: 0 -4px 0 -1px; /* (its text where the name is; to the row's end) */
  }
  .pick {
    flex: 1;
    min-width: 0;
    height: 100%;
    display: flex;
    align-items: center;
    text-align: left;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    margin-right: 5px;
  }
  /* (userDataProfilesEditor.css .profile-list-item-description: .9em at .7 opacity, 2 px in, the tick 16 px; not
     `.active`, which is also the open menu button's state) */
  .main-mark {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    margin: 0 5px 0 2px;
    font-size: 0.9em;
    opacity: 0.7;
    white-space: nowrap;
  }
  /* A profile's own saves / settings: icons at the main mark's dimness */
  .own {
    flex-shrink: 0;
    margin-right: 4px;
    opacity: 0.7;
  }
  /* Inline buttons: shown while the row is hovered or has focus (VS Code's tree row actions). */
  .inline {
    display: none;
    gap: 4px;
    margin-right: 4px;
    color: var(--fg-icon);
  }
  .row:hover .inline,
  .row:focus-within .inline,
  .list:focus-within .row.focused .inline {
    display: flex;
  }
  .count {
    color: var(--fg-deemphasized);
  }
</style>
