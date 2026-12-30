<script lang="ts">
  /*
   * One section's downloads in the Downloads view (an ExtensionList, as VS Code's Extensions list): the mod page's
   * picture, name, summary and author, the version at the right, and the row's action: Install (the prominent text
   * button; "Install..." asks which of several files) and, once installed, the Manage gear with its menu (also the row's right-click menu, as VS Code's).
   */
  import { bytes, shortDate, sizeOf } from '#lib/format.ts';
  import { filesTold, versionTold, type PageFile } from '#lib/pagefiles.ts';
  import type { Dragged } from '#lib/drag.svelte.ts';
  import { hover } from '#lib/hover.ts';
  import { isWaiting, newVersion, updateLabel } from '#lib/updates.ts';
  import ExtensionList from './ExtensionList.svelte';
  import WorkButton from './WorkButton.svelte';
  import type { Subject, Work } from '#lib/workbench/operations.svelte.ts';
  import type { Download, DownloadsSort, DownloadUpdate, NexusPage, MenuEntry } from '#lib/types.ts';

  let {
    label,
    rows,
    pages,
    loadingPages = false,
    sort = 'name',
    selected = $bindable(null),
    place,
    menu,
    onkey,
    oninstall,
    onmanage,
    onactive,
    onopen,
    doing,
    waiting: filesWaiting,
    tracked,
    updates = {},
    onupdate,
    dragged,
  }: {
    /** The section's name, for screen readers. */
    label: string;
    rows: Download[];
    /** The Nexus pages read so far, by page id. */
    pages: Record<number, NexusPage>;
    /** Nexus pages are being read: a row waiting for its page shows a skeleton until it comes. */
    loadingPages?: boolean;
    /** What the rows are sorted by: a date or a size shows in the row. */
    sort?: DownloadsSort;
    /** The key of the download whose page shows. */
    selected?: string | null;
    /** The name the list's place is kept under (lib/place.ts). */
    place: string;
    /** A row's right-click menu, for the rows selected with it. */
    menu: (download: Download, picked: Download[]) => MenuEntry[] | null;
    onkey: (e: KeyboardEvent, download: Download, picked: Download[]) => boolean;
    /** Install was clicked. */
    oninstall: (download: Download) => void;
    /** The Manage gear was clicked (its menu opens under it, right-aligned). */
    onmanage: (download: Download, at: { x: number; y: number; keyboard: boolean }) => void;
    /** A row was clicked or Enter pressed on it: its page opens. */
    onopen?: (download: Download) => void;
    /** The user went to a row. */
    onactive?: (download: Download) => void;
    /** What runs on a mod or a file of it now, for its button. */
    doing: (mod: Subject) => Work | undefined;
    /** A mod's downloaded files that wait for Install (lib/pagefiles.ts). */
    waiting: (download: Download) => PageFile[];
    /** The mods the account tracks, by page id. */
    tracked?: ReadonlySet<number>;
    /** The installed downloads' updates, by key. */
    updates?: Record<string, DownloadUpdate[]>;
    /** "Update to ..." was clicked. */
    onupdate?: (download: Download) => void;
    /** What rows are when they are dragged out of the list. */
    dragged?: (downloads: Download[]) => { dragged: Dragged; label: string } | null;
  } = $props();

  let list = $state<{ focus(): void }>();
  /** Takes the focus: at its active row, else at the first. */
  export const focus = () => list?.focus();

  const pageOf = (d: Download) => (d.modId === null ? undefined : pages[d.modId]);
  /** The row's page is on its way: its picture and text are skeleton bars until it comes. */
  const waiting = (d: Download) => loadingPages && d.modId !== null && !pages[d.modId];
  const workOn = (d: Download) => doing({ modId: d.modId, files: d.archives.map((a) => a.file) });
  const look = (d: Download) => {
    const page = pageOf(d);
    const author = page?.author ?? (d.modId === null ? 'Not on Nexus Mods' : 'Nexus Mods');
    return {
      name: page?.name ?? d.name,
      version: versionTold(d, filesWaiting(d), page?.version),
      summary: page?.summary ?? d.archives[0]?.title ?? '',
      publisher: [
        filesTold(d, filesWaiting(d)),
        author,
        d.archives.length && sort === 'newest' && shortDate(d.archives[0].modified),
        d.archives.length && sort === 'size' && bytes(sizeOf(d)),
      ]
        .filter(Boolean)
        .join(' · '),
      picture: page?.thumbnailUrl,
      tracked: d.modId !== null && tracked?.has(d.modId),
    };
  };
</script>

<ExtensionList
  bind:this={list}
  {label}
  {rows}
  key={(d) => d.key}
  {look}
  {waiting}
  bind:selected
  multiple
  {place}
  {menu}
  {onkey}
  {onactive}
  {onopen}
  {dragged}
>
  {#snippet actions(d: Download, active: boolean)}
    {const files = $derived(filesWaiting(d))}
    {const comes = $derived((updates[d.key] ?? []).filter(isWaiting))}
    {#if !comes.length && updates[d.key]?.some((u) => u.updates === 'ignore')}
      <span
        class="ignored codicon codicon-sync-ignored"
        aria-label="Updates ignored"
        {@attach hover({ text: 'Updates ignored' })}
      ></span>
    {:else if comes.length}
      <WorkButton
        work={workOn(d)}
        class="extension-action install"
        tabindex={active ? 0 : -1}
        onclick={() => onupdate?.(d)}
      >
        {comes.length > 1 ? `Update ${comes.length} Files` : updateLabel(newVersion(comes[0]))}
      </WorkButton>
    {/if}
    <!-- (with an update waiting, that comes first: Install... is in its menu) -->
    {#if files.length && !comes.length}
      <WorkButton
        work={workOn(d)}
        class={['extension-action install', { secondary: d.installed.length }]}
        tabindex={active ? 0 : -1}
        onclick={() => oninstall(d)}
      >
        {files.length > 1 ? 'Install...' : 'Install'}
      </WorkButton>
    {/if}
    {#if d.installed.length}
      <button
        class="icon-button manage"
        tabindex={active ? 0 : -1}
        aria-label="Manage"
        {@attach hover({ text: 'Manage' })}
        onclick={(e) => {
          const r = e.currentTarget.getBoundingClientRect();
          onmanage(d, { x: r.right, y: r.bottom, keyboard: e.detail === 0 });
        }}
      >
        <span class="codicon codicon-gear"></span>
      </button>
    {/if}
  {/snippet}
</ExtensionList>

<style>
  /* (an ignored mod's updates: the icon VS Code marks ignored things with, dimmed as the footer's text) */
  .ignored {
    margin: 2px 4px 0 6px;
    color: var(--fg-description);
  }
  /* (Install: app.css `.extension-action`, 6 px after what is before it, 2 px down) */
  :global(.extension-action.install) {
    margin: 2px 0 0 6px;
  }
  .manage {
    margin: 2px 0 0 6px;
    color: var(--fg-icon);
  }
</style>
