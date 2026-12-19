<script lang="ts">
  /*
   * One section's downloads in the Downloads view (an ExtensionList, as VS Code's Extensions list): the mod page's
   * picture, name, summary and author, the version at the right, and the row's action: Install (the prominent text
   * button; a mod not downloaded yet, a tracked one: `getLabel`) or, once installed, the Manage gear with its menu (also
   * the row's right-click menu, as VS Code's).
   */
  import { hover } from '$lib/hover';
  import ExtensionList from './ExtensionList.svelte';
  import type { Download, DownloadUpdate, NexusPage } from '$lib/types';

  let {
    label,
    rows,
    pages,
    loadingPages = false,
    selected = $bindable(null),
    oninstall,
    onmanage,
    onopen,
    updates = {},
    onupdate,
    getLabel = 'Install',
    onget,
  }: {
    /** The section's name, for screen readers. */
    label: string;
    rows: Download[];
    /** The Nexus pages read so far, by page id. */
    pages: Record<number, NexusPage>;
    /** Nexus pages are being read: a row waiting for its page shows a skeleton until it comes. */
    loadingPages?: boolean;
    /** The selected download's key. */
    selected?: string | null;
    /** Install was clicked. */
    oninstall: (download: Download) => void;
    /** The Manage gear was clicked (its menu opens under it, right-aligned). */
    onmanage: (download: Download, at: { x: number; y: number; keyboard: boolean }) => void;
    /** A row was clicked or Enter pressed on it: its page opens. */
    onopen?: (download: Download) => void;
    /** The installed downloads' updates, by key. */
    updates?: Record<string, DownloadUpdate>;
    /** "Update to ..." was clicked. */
    onupdate?: (download: Download) => void;
    /** A mod not downloaded yet: its button's text, and what it does. */
    getLabel?: string;
    onget?: (download: Download) => void;
  } = $props();

  const pageOf = (d: Download) => (d.modId === null ? undefined : pages[d.modId]);
  /** The row's page is on its way: its picture and text are skeleton bars until it comes. */
  const waiting = (d: Download) => loadingPages && d.modId !== null && !pages[d.modId];
  const look = (d: Download) => {
    const page = pageOf(d);
    const author = page?.author ?? (d.modId === null ? 'Not on Nexus Mods' : 'Nexus Mods');
    return {
      name: page?.name ?? d.name,
      version: d.installed[0]?.version ?? d.archives[0]?.version ?? '',
      summary: page?.summary ?? d.archives[0]?.title ?? '',
      publisher: d.archives.length > 1 ? `${author} · ${d.archives.length} files` : author,
      picture: page?.thumbnailUrl,
    };
  };
</script>

<ExtensionList {label} {rows} key={(d) => d.key} {look} {waiting} bind:selected {onopen}>
  {#snippet actions(d: Download)}
    {#if updates[d.key]?.updates === 'ignore'}
      <span
        class="ignored codicon codicon-sync-ignored"
        aria-label="Updates ignored"
        use:hover={{ text: 'Updates ignored' }}
      ></span>
    {:else if updates[d.key]?.update.kind === 'available'}
      <button class="install" tabindex="-1" onclick={() => onupdate?.(d)}>
        Update to {updates[d.key]?.file?.version ?? 'the newest file'}
      </button>
    {/if}
    {#if d.installed.length}
      <button
        class="icon-button manage"
        tabindex="-1"
        aria-label="Manage"
        use:hover={{ text: 'Manage' }}
        onclick={(e) => {
          const r = e.currentTarget.getBoundingClientRect();
          onmanage(d, { x: r.right, y: r.bottom, keyboard: e.detail === 0 });
        }}
      >
        <span class="codicon codicon-gear"></span>
      </button>
    {:else if d.archives.length}
      <button class="install" tabindex="-1" onclick={() => oninstall(d)}>Install</button>
    {:else if d.modId !== null}
      <button class="install" tabindex="-1" onclick={() => onget?.(d)}>{getLabel}</button>
    {/if}
  {/snippet}
</ExtensionList>

<style>
  /* (an ignored mod's updates: the icon VS Code marks ignored things with, dimmed as the footer's text) */
  .ignored {
    margin: 2px 4px 0 6px;
    color: var(--fg-description);
  }
  /* Install (extensionActions.css: .extension-action.label, prominent): 11 px on the button colours, 6 px after
     what is before it, 2 px down. */
  .install {
    margin: 2px 0 0 6px;
    padding: 0 5px;
    line-height: 16px;
    font-size: 11px;
    border: 1px solid var(--button-border, transparent);
    border-radius: var(--radius-s);
    background: var(--button-bg);
    color: var(--button-fg);
    white-space: nowrap;
  }
  .install:hover {
    background: var(--button-hover);
  }
  .manage {
    margin: 2px 0 0 6px;
    color: var(--fg-icon);
  }
</style>
