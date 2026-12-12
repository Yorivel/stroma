<script lang="ts">
  /*
   * The side bar's Mods view (workbench/browser/parts/sidebar/*, Modern UI's floatingPanels.css): a card with its
   * title and buttons, and the view's sections (SideSection.svelte). Profiles lists the game's profiles: click one to
   * make it active; its rename and delete buttons show on hover, as VS Code's tree row actions. Context menus as VS
   * Code's: the title's (the sections, ticked; Hide Primary Side Bar), a section header's (Hide '<section>'; the
   * sections) and a profile's (as the explorer's row: New Profile..., Rename... F2, Delete). The last section shown
   * can't be hidden. The title's "..." (Views and More Actions...) holds what VS Code's Extensions view keeps there:
   * Install Mod from File... (its Install from VSIX...).
   */
  import { scrollbar } from '$lib/scrollbar';
  import { hover } from '$lib/hover';
  import { contextmenu } from '$lib/contextmenu.svelte';
  import { rove, toolbar } from '$lib/keys';
  import type { MenuEntry, Profile } from '$lib/types';
  import Menu from './Menu.svelte';
  import SideSection from './SideSection.svelte';

  let {
    profiles,
    activeProfile,
    width,
    onswitch,
    onnewprofile,
    onrenameprofile,
    ondeleteprofile,
    onaddgame,
    onrefresh,
    more,
    sections = $bindable({}),
    hiddenSections = $bindable([]),
    onhide,
    hideKey,
    layoutMenu = [],
    right = false,
    alone = false,
  }: {
    /** The open game's profiles (none while no game is set up). */
    profiles: Profile[];
    activeProfile: string;
    /** Its width in px (the sash beside it sets it). */
    width: number;
    /** A profile was clicked: make it active and show its mod list. */
    onswitch: (profile: string) => void;
    onnewprofile: () => void;
    onrenameprofile: (profile: string) => void;
    ondeleteprofile: (profile: string) => void;
    onaddgame: () => void;
    onrefresh: () => void;
    /** The "..." menu's entries. */
    more: MenuEntry[];
    /** Its sections' open states by title (remembered: State.toml); a section not in it has its own default. */
    sections?: Record<string, boolean>;
    /** Sections hidden from the context menus, by title (State.toml). */
    hiddenSections?: string[];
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
  } = $props();

  const SECTIONS = ['Profiles', 'Output', 'Saves'];

  /** The "..." menu, open under its button (its right edge, as the Output view's "...": measured). */
  let moreMenu = $state<{ x: number; y: number; keyboard: boolean } | null>(null);
  function openMore(e: MouseEvent) {
    if (moreMenu) {
      moreMenu = null;
      return;
    }
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    moreMenu = { x: r.right, y: r.bottom, keyboard: e.detail === 0 };
  }
  const shown = (title: string) => !hiddenSections.includes(title);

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

  function menu(target: Element): MenuEntry[] | null {
    const profile = (target.closest('.row') as HTMLElement | null)?.dataset.profile;
    if (profile !== undefined)
      return [
        { label: 'New Profile...', run: onnewprofile },
        'separator',
        { label: 'Rename...', keybinding: 'F2', run: () => onrenameprofile(profile) },
        { label: 'Delete', keybinding: 'Del', disabled: profiles.length <= 1, run: () => ondeleteprofile(profile) },
      ];
    const section = (target.closest('.pane-header')?.closest('.pane') as HTMLElement | null)?.dataset.section;
    if (section)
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
        ...sectionEntries(),
        'separator',
        ...layoutMenu,
        { label: 'Hide Primary Side Bar', keybinding: hideKey, run: onhide },
      ];
    return null;
  }

  /** A section's open state from `sections` (or `fallback`), kept there when it changes. */
  const section = (title: string, fallback: boolean) => ({
    title,
    open: sections[title] ?? fallback,
    ontoggle: (open: boolean) => (sections = { ...sections, [title]: open }),
  });

  /** The Profiles list's keys, as VS Code's lists and trees: one Tab stop (the active profile), Up / Down / Home / End
   *  move, F2 renames and Delete deletes the focused one (the explorer's keys); the row buttons stay the pointer's. */
  function listKeydown(e: KeyboardEvent, name: string) {
    if (e.key === 'F2' || (e.key === 'Delete' && profiles.length > 1)) {
      e.preventDefault();
      (e.key === 'F2' ? onrenameprofile : ondeleteprofile)(name);
    } else
      rove(e, e.currentTarget instanceof Element ? e.currentTarget.closest('.list') : null, '.pick', {
        orientation: 'vertical',
        wrap: false,
        start: 'first',
      });
  }
</script>

<aside class="sidebar" class:right class:alone aria-label="Mods" style:width="{width}px" use:contextmenu={menu}>
  <div class="title">
    <h2>Mods</h2>
    <div class="title-actions" use:toolbar={{ label: 'Mods actions' }}>
      <button class="icon-button" aria-label="Add a game" use:hover={{ text: 'Add a Game...' }} onclick={onaddgame}>
        <span class="codicon codicon-add"></span>
      </button>
      <button class="icon-button" aria-label="Refresh" use:hover={{ text: 'Refresh' }} onclick={onrefresh}>
        <span class="codicon codicon-refresh"></span>
      </button>
      <button
        class="icon-button"
        class:active={!!moreMenu}
        aria-label="Views and More Actions..."
        aria-haspopup="menu"
        use:hover={{ text: 'Views and More Actions...' }}
        onclick={openMore}
      >
        <span class="codicon codicon-ellipsis"></span>
      </button>
    </div>
  </div>

  <div class="panes" use:scrollbar={{ smooth: 125 }}>
    {#if shown('Profiles')}<SideSection {...section('Profiles', true)}>
        {#snippet actions()}
          <button
            class="icon-button small"
            aria-label="New profile"
            use:hover={{ text: 'New Profile (a copy of the current one)' }}
            onclick={onnewprofile}
          >
            <span class="codicon codicon-add"></span>
          </button>
        {/snippet}
        <div class="list" role="list" aria-label="Profiles">
          {#each profiles as p (p.name)}
            <!-- A row with inline buttons on hover, as VS Code's trees have. -->
            <div
              class="row"
              class:selected={p.name === activeProfile}
              role="listitem"
              data-profile={p.name}
              aria-current={p.name === activeProfile ? 'true' : undefined}
            >
              <button
                class="pick"
                tabindex={p.name === activeProfile ? 0 : -1}
                onclick={() => onswitch(p.name)}
                onkeydown={(e) => listKeydown(e, p.name)}
              >
                <span class="name">{p.name}</span>
              </button>
              <span class="inline">
                <button
                  class="icon-button small"
                  tabindex="-1"
                  aria-label="Rename {p.name}"
                  use:hover={{ text: 'Rename...' }}
                  onclick={() => onrenameprofile(p.name)}
                >
                  <span class="codicon codicon-edit"></span>
                </button>
                <button
                  class="icon-button small"
                  tabindex="-1"
                  aria-label="Delete {p.name}"
                  use:hover={{ text: profiles.length > 1 ? 'Delete' : "The only profile can't be deleted" }}
                  disabled={profiles.length <= 1}
                  onclick={() => ondeleteprofile(p.name)}
                >
                  <span class="codicon codicon-trash"></span>
                </button>
              </span>
              {#if p.enabledCount !== null}
                <span class="count">{p.enabledCount}</span>
              {/if}
            </div>
          {/each}
        </div>
      </SideSection>{/if}

    <div class="spacer"></div>
    {#if shown('Output')}<SideSection {...section('Output', false)} />{/if}
    {#if shown('Saves')}<SideSection {...section('Saves', false)} />{/if}
  </div>
</aside>
{#if moreMenu}
  <Menu
    entries={more}
    x={moreMenu.x}
    y={moreMenu.y}
    alignRight
    selectFirst={moreMenu.keyboard}
    onclose={() => (moreMenu = null)}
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
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden auto;
  }
  /* List rows (list.css, roundedCorners.css:48-50, padding.css:42-47, listWidget.ts): 22 px, 4 px in from each side,
     4 px corners; the selection is blue while the list has focus and grey otherwise. */
  .row {
    height: 22px;
    display: flex;
    align-items: center;
    margin: 0 4px;
    padding: 0 4px 0 18px;
    border-radius: var(--radius-s);
  }
  .row:hover:not(.selected) {
    background: var(--list-hover);
  }
  .row.selected {
    background: var(--list-selected-inactive);
  }
  .list:focus-within .row.selected {
    background: var(--list-selected);
    color: var(--list-selected-fg);
  }
  /* High Contrast (no fills there): VS Code's outlines in contrastActiveBorder, inset 1 px - selected dotted, active
     solid, hovered dashed (measured live 2026-11-21, Dark High Contrast). */
  :global(:root[data-theme$='-hc']) .row:hover:not(.selected) {
    outline: 1px dashed var(--contrast-active-border);
    outline-offset: -1px;
  }
  :global(:root[data-theme$='-hc']) .row.selected {
    outline: 1px dotted var(--contrast-active-border);
    outline-offset: -1px;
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
  }
  /* Inline buttons: shown while the row is hovered or has focus (VS Code's tree row actions). */
  .inline {
    display: none;
    gap: 4px;
    margin-right: 4px;
    color: var(--fg-icon);
  }
  .row:hover .inline,
  .row:focus-within .inline {
    display: flex;
  }
  .count {
    color: var(--fg-deemphasized);
  }
  .spacer {
    flex: 1;
  }
</style>
