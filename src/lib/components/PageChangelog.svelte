<script lang="ts">
  /*
   * The changelog of a mod's page on Nexus Mods (the side bar's ModPage, the mod window's NexusTab): the files' own
   * changelogs, one entry per version, newest first; versions newer than the installed file open under "New since
   * <version>", the rest fold under "Earlier Versions" (not installed: the newest opens). The text can be copied.
   */
  import ChangelogLines from './ChangelogLines.svelte';
  import LoadState from './LoadState.svelte';
  import { valueOf, type Loaded } from '#lib/loaded.ts';
  import { linesOf, newerThan, withChangelog } from '#lib/changelog.ts';
  import { shortDate } from '#lib/format.ts';
  import { hover } from '#lib/hover.ts';
  import type { Download, DownloadUpdate, ModFile } from '#lib/types.ts';

  let {
    download,
    files: read,
    update,
    pageUrl,
    onlink,
  }: {
    download: Download;
    /** Its page's files, newest first. */
    files: Loaded<ModFile[]>;
    /** Its installed file's update, when checked. */
    update?: DownloadUpdate;
    pageUrl: string | null;
    onlink: (url: string) => void;
  } = $props();

  const files = $derived(valueOf(read));

  /** Entries folded or opened against their default, by version. */
  let flipped = $state<Record<string, boolean>>({});
  $effect(() => {
    void download.key;
    flipped = {};
  });
  const installedVersion = $derived(download.installed[0]?.version ?? null);
  const changelog = $derived.by(() => {
    const entries = withChangelog(files ?? []);
    const newer = newerThan(files ?? [], update?.installedFile);
    return { entries, newer, earlier: entries.filter((f) => !newer.includes(f)) };
  });
  const opened = (f: ModFile) =>
    !!flipped[f.version ?? ''] !==
    (changelog.newer.includes(f) || (!changelog.newer.length && f === changelog.entries[0]));
</script>

{#if download.modId === null}
  <p class="placeholder">This download isn't on Nexus Mods, so there is no changelog.</p>
{:else if read.state !== 'there'}
  <LoadState of={read} what="the changelog" />
{:else if !changelog.entries.length}
  <p class="placeholder">
    The author hasn't written changelogs for this mod's files.
    {#if pageUrl}<button class="link" onclick={() => pageUrl && onlink(`${pageUrl}?tab=logs`)}>
        Open the mod's Logs on Nexus Mods
      </button>{/if}
  </p>
{:else}
  {#each [{ id: 'newer', title: changelog.newer.length ? `New since ${installedVersion ?? 'yours'} (${changelog.newer.length})` : '', list: changelog.newer }, { id: 'earlier', title: changelog.newer.length ? 'Earlier Versions' : '', list: changelog.earlier }] as group (group.id)}
    {#if group.list.length}
      {#if group.title}<h2 class="group">{group.title}</h2>{/if}
      {#each group.list as f (f.fileId)}
        <div class="entry">
          <button
            class="entry-header"
            aria-expanded={opened(f)}
            onclick={() => (flipped = { ...flipped, [f.version ?? '']: !flipped[f.version ?? ''] })}
          >
            <span class="codicon codicon-chevron-{opened(f) ? 'down' : 'right'}"></span>
            <span class="entry-version">{f.version ?? f.name}</span>
            {#if f.fileId === update?.installedFile}<span class="badge">installed</span>{/if}
            {#if download.archives.some((a) => a.fileId === f.fileId)}
              <span class="codicon codicon-archive" {@attach hover({ text: 'Downloaded' })}></span>
            {/if}
            <span class="entry-date">{shortDate(f.date)}</span>
          </button>
          {#if opened(f)}
            <div class="entry-body"><ChangelogLines lines={linesOf(f)} /></div>
          {/if}
        </div>
      {/each}
    {/if}
  {/each}
{/if}

<style>
  .placeholder {
    margin: 4px 8px;
    color: var(--fg-description);
  }
  /* The changelog: a group title as the additional details' title, entries that fold as tree rows (a 22 px header
     with the chevron), their text selectable. */
  .group {
    margin: 12px 0 8px;
    font-size: 120%;
    font-weight: normal;
  }
  .group:first-child {
    margin-top: 0;
  }
  .entry-header {
    width: 100%;
    height: 22px;
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 0 4px;
    border-radius: var(--radius-s);
    text-align: left;
  }
  .entry-header:hover {
    background: var(--list-hover);
  }
  .entry-header .codicon {
    color: var(--fg-icon);
  }
  .entry-version {
    font-weight: 600;
  }
  .badge {
    padding: 0 6px;
    border-radius: 9999px;
    font-size: 11px;
    line-height: 16px;
    background: var(--badge-bg);
    color: var(--badge-fg);
  }
  .entry-date {
    margin-left: auto;
    color: var(--fg-description);
  }
  .entry-body {
    padding: 4px 8px 8px 24px;
  }
</style>
