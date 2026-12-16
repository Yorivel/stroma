<script lang="ts">
  /*
   * A download's or tracked mod's page in the Secondary Side Bar (#10), as VS Code's extension page in a narrow editor
   * (contrib/extensions/browser/extensionEditor.ts, media/extensionEditor.css; measured live at 400 px, 2026-12-12):
   * a header 20 px in (12 px under it), the name in 26 px semi-bold, a 14 px subtitle whose entries a rule
   * separates (author, endorsements, the Nexus page), the summary 10 px under it, the actions 10 px under that (the
   * 11 px label buttons, 22 px, and the Manage gear), then the tabs (11 px capitals on a 36 px bar with the section
   * line under it, the open one underlined). Nexus's pictures are banners, not icons: the picture runs across the
   * top (the approved design) where VS Code puts a 128 px icon beside the name. Details lists the downloaded files,
   * then the others on Nexus Mods, as the page's additional details (a 120 % title, 90 % entries). Changelog: the Nexus
   * files' own changelogs, one entry per version, newest first; versions newer than the installed file open under "New since <version>", the
   * rest fold under "Earlier Versions" (not installed: the newest opens). Every entry folds; the text can be copied.
   */
  import { scrollbar } from '$lib/scrollbar';
  import { bytes, currentFiles } from '$lib/format';
  import { hover } from '$lib/hover';
  import type { Download, DownloadArchive, DownloadUpdate, ModFile, NexusPage } from '$lib/types';

  let {
    download,
    page,
    nexusDomain,
    oninstall,
    onmanage,
    onlink,
    update,
    files = null,
    tab = $bindable('details'),
    onupdate,
    getLabel,
    onget,
  }: {
    download: Download;
    page?: NexusPage;
    /** The game's name on Nexus Mods (its pages' addresses). */
    nexusDomain: string | null;
    /** Install (or install again) one of its archives. */
    oninstall: (archive: DownloadArchive) => void;
    /** The Manage gear was clicked (its menu opens under it, right-aligned). */
    onmanage: (at: { x: number; y: number; keyboard: boolean }) => void;
    /** A link to open in the browser. */
    onlink: (url: string) => void;
    /** Its installed file's update, when checked. */
    update?: DownloadUpdate;
    /** Its page's files, newest first (none while they are read). */
    files?: ModFile[] | null;
    /** The open tab (kept as other downloads are opened). */
    tab?: 'details' | 'changelog';
    /** "Update to ...". */
    onupdate: () => void;
    /** Not downloaded yet: the buttons' text, and getting one of the page's files (none: its main one). */
    getLabel: string;
    onget: (file?: ModFile) => void;
  } = $props();

  /** Entries folded or opened against their default, by version. */
  let flipped = $state<Record<string, boolean>>({});
  $effect(() => {
    void download.key;
    flipped = {};
  });
  const decode = (text: string) => new DOMParser().parseFromString(text, 'text/html').documentElement.textContent ?? '';
  const changelog = $derived.by(() => {
    const seen = new Set<string>();
    const entries = (files ?? [])
      .filter((f) => f.changelogText.some((l) => l.trim()))
      .filter((f) => !seen.has(f.version ?? '') && seen.add(f.version ?? ''));
    const since = (files ?? []).find((f) => f.fileId === update?.installedFile)?.date;
    const newer = since === undefined ? [] : entries.filter((f) => f.date > since);
    return { entries, newer, earlier: entries.filter((f) => !newer.includes(f)) };
  });
  const opened = (f: ModFile) =>
    !!flipped[f.version ?? ''] !==
    (changelog.newer.includes(f) || (!changelog.newer.length && f === changelog.entries[0]));
  /** A changelog line as a list item, a heading (short, no closing punctuation) or a paragraph. */
  function lines(f: ModFile) {
    return f.changelogText
      .map((l) => decode(l).trim())
      .filter((l) => l && !/^[=\-_*]{4,}$/.test(l))
      .map((l) =>
        /^[-*•]\s/.test(l)
          ? { kind: 'li', text: l.replace(/^[-*•]\s+/, '') }
          : l.length < 32 && !/[.:!]$/.test(l)
            ? { kind: 'h3', text: l }
            : { kind: 'p', text: l },
      );
  }

  /** Nexus's file categories, as its pages name them. */
  const KINDS: Record<string, string> = {
    MAIN: 'Main file',
    UPDATE: 'Update file',
    OPTIONAL: 'Optional file',
    MISCELLANEOUS: 'Miscellaneous file',
  };

  let pictureFailed = $state(false);
  $effect(() => {
    void download.key;
    pictureFailed = false;
  });

  const name = $derived(page?.name ?? download.name);
  const newest = $derived(download.archives[0]);
  const pageUrl = $derived(
    download.modId !== null && nexusDomain ? `https://www.nexusmods.com/${nexusDomain}/mods/${download.modId}` : null,
  );
  /** The page's files not downloaded yet (a download whose Nexus file isn't known goes by its name and version). */
  const offered = $derived(
    currentFiles(files ?? []).filter(
      (f) =>
        !download.archives.some((a) =>
          a.fileId === null ? a.title === f.name && a.version === f.version : a.fileId === f.fileId,
        ),
    ),
  );
  const installedVersion = $derived(download.installed[0]?.version ?? null);

  const date = (seconds: number) => new Date(seconds * 1000).toLocaleDateString();
</script>

<div class="mod-page" use:scrollbar={{ smooth: 125 }}>
  <header>
    {#if page?.pictureUrl && !pictureFailed}
      <img class="picture" src={page.pictureUrl} alt="" onerror={() => (pictureFailed = true)} />
    {/if}
    <h1 class="name">{name}</h1>
    <div class="subtitle">
      <span class="subtitle-entry"
        >{page?.author ?? (download.modId === null ? 'Not on Nexus Mods' : 'Nexus Mods')}</span
      >
      {#if page?.endorsements != null}
        <span class="subtitle-entry" use:hover={{ text: 'Endorsements' }}>
          <span class="codicon codicon-thumbsup"></span>{page.endorsements.toLocaleString()}
        </span>
      {/if}
      {#if pageUrl}
        <button class="subtitle-entry link" onclick={() => pageUrl && onlink(pageUrl)}>
          Nexus Mods {download.modId}
        </button>
      {/if}
    </div>
    {#if page?.summary}<div class="description">{page.summary}</div>{/if}
    <div class="actions">
      {#if newest}
        <button class="label" class:prominent={!download.installed.length} onclick={() => oninstall(newest)}>
          {download.installed.length ? 'Reinstall' : 'Install'}
        </button>
      {:else if !download.installed.length && download.modId !== null}
        <button class="label prominent" onclick={() => onget()}>{getLabel}</button>
      {/if}
      {#if update?.update.kind === 'available'}
        <button class="label prominent" onclick={onupdate}>
          Update to {update.file?.version ?? 'the newest file'}
        </button>
      {/if}
      {#if installedVersion}<span class="status">Installed: {installedVersion}</span>{/if}
      <button
        class="icon-button manage"
        aria-label="Manage"
        use:hover={{ text: 'Manage' }}
        onclick={(e) => {
          const r = e.currentTarget.getBoundingClientRect();
          onmanage({ x: r.right, y: r.bottom, keyboard: e.detail === 0 });
        }}
      >
        <span class="codicon codicon-gear"></span>
      </button>
    </div>
    {#if update?.update.kind === 'available'}
      <div class="status-line">
        Update available{#if changelog.newer.length}: <button class="link" onclick={() => (tab = 'changelog')}
            >What's new</button
          >{/if}
      </div>
    {:else if update?.update.kind === 'retired'}
      <div class="status-line">
        The author retired this file.{#if pageUrl}
          <button class="link" onclick={() => pageUrl && onlink(`${pageUrl}?tab=files`)}>See the files</button>{/if}
      </div>
    {/if}
  </header>
  <div class="navbar" role="tablist" aria-label="Mod page">
    {#each [['details', 'Details'], ['changelog', 'Changelog']] as [id, label] (id)}
      <button
        class="tab"
        class:checked={tab === id}
        role="tab"
        aria-selected={tab === id}
        onclick={() => (tab = id as 'details' | 'changelog')}>{label}</button
      >
    {/each}
  </div>
  <div class="content">
    {#if tab === 'changelog'}
      {#if download.modId === null}
        <p class="placeholder">This download isn't on Nexus Mods, so there is no changelog.</p>
      {:else if files === null}
        <p class="placeholder">Reading the changelog...</p>
      {:else if !changelog.entries.length}
        <p class="placeholder">
          The author hasn't written changelogs for this mod's files.
          {#if pageUrl}<button class="link" onclick={() => pageUrl && onlink(`${pageUrl}?tab=logs`)}
              >Open the mod's Logs on Nexus Mods</button
            >{/if}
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
                    <span class="codicon codicon-archive" use:hover={{ text: 'Downloaded' }}></span>
                  {/if}
                  <span class="entry-date">{date(f.date)}</span>
                </button>
                {#if opened(f)}
                  <div class="entry-body">
                    {#each lines(f) as line, i (i)}
                      {#if line.kind === 'li'}<li>{line.text}</li>
                      {:else if line.kind === 'h3'}<h3>{line.text}</h3>
                      {:else}<p>{line.text}</p>{/if}
                    {/each}
                  </div>
                {/if}
              </div>
            {/each}
          {/if}
        {/each}
      {/if}
    {:else}
      {#if download.archives.length}
        <section class="additional">
          <h2>Downloaded Files</h2>
          {#each download.archives as archive (archive.file)}
            {@render file(
              archive.title,
              archive.version,
              `${bytes(archive.size)} · ${date(archive.modified)}${archive.installed.length ? ' · installed' : ''}`,
              archive.installed.length ? 'Reinstall' : 'Install',
              () => oninstall(archive),
            )}
          {/each}
        </section>
      {/if}
      {#if offered.length}
        <section class="additional">
          <h2>{download.archives.length ? 'More Files' : 'Files'} on Nexus Mods</h2>
          {#each offered as f (f.fileId)}
            {@render file(f.name, f.version, `${KINDS[f.category] ?? 'File'} · ${date(f.date)}`, getLabel, () =>
              onget(f),
            )}
          {/each}
        </section>
      {:else if !download.archives.length}
        <p class="placeholder">
          {files === null ? 'Reading the files...' : 'The mod has no files to download on Nexus Mods.'}
        </p>
      {/if}
    {/if}
  </div>
</div>

{#snippet file(title: string, version: string | null, meta: string, action: string, run: () => void)}
  <div class="file">
    <div class="file-text">
      <div class="file-name">
        {title}{#if version && !title.includes(version)}<span class="label-description">{version}</span>{/if}
      </div>
      <div class="file-meta">{meta}</div>
    </div>
    <button class="label" onclick={run}>{action}</button>
  </div>
{/snippet}

<style>
  .mod-page {
    flex: 1;
    height: 100%; /* (alone in its container it isn't a flex item: ViewPanes `.single`) */
    min-height: 0;
    overflow: hidden auto;
    user-select: text;
  }
  header {
    padding: 20px 20px 12px;
    font-size: 14px;
  }
  .picture {
    display: block;
    width: 100%;
    max-width: 480px; /* (the side bar maximized: the page under it stays in view) */
    aspect-ratio: 16 / 9;
    object-fit: cover;
    border-radius: 2px;
    margin-bottom: 12px;
  }
  .name {
    margin: 0;
    font-size: 26px;
    font-weight: 600;
    line-height: 30px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* (extensionEditor.css:138-183: entries separated by a 1 px rule 14 px either side) */
  .subtitle {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    padding-top: 6px;
    line-height: 20px;
  }
  .subtitle-entry {
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .subtitle-entry:not(:last-child) {
    border-right: 1px solid rgba(128, 128, 128, 0.7);
    margin-right: 14px;
    padding-right: 14px;
  }
  .link {
    color: var(--fg-link);
    font-size: inherit;
  }
  .link:hover {
    color: var(--fg-link-active);
    text-decoration: underline;
  }
  .description {
    margin-top: 10px;
    line-height: 18.2px;
  }
  /* (extensionEditor.css:189-258: label buttons 22 px high, 6 px apart, 2 px under) */
  .actions {
    margin-top: 10px;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
  }
  .label {
    margin: 0 6px 2px 2px;
    padding: 0 5px;
    line-height: 22px;
    font-size: 11px;
    border: 1px solid var(--button-border, transparent);
    border-radius: var(--radius-s);
    background: var(--button-secondary-bg);
    color: var(--button-secondary-fg);
    white-space: nowrap;
  }
  .label:hover {
    background: var(--button-secondary-hover);
  }
  .label.prominent {
    background: var(--button-bg);
    color: var(--button-fg);
  }
  .label.prominent:hover {
    background: var(--button-hover);
  }
  .status {
    margin-right: 6px;
    font-size: 13px;
    color: var(--fg-description);
  }
  .manage {
    color: var(--fg-icon);
  }
  /* The tabs (extensionEditor.css:358-392). */
  .navbar {
    height: 37px;
    padding-left: 20px;
    display: flex;
    border-bottom: 1px solid var(--panel-section-border);
  }
  .tab {
    padding: 0 10px;
    line-height: 36px;
    font-size: 11px;
    text-transform: uppercase;
    color: var(--pane-tab-fg);
  }
  .tab:hover,
  .tab.checked {
    color: var(--pane-tab-active-fg);
  }
  .tab.checked {
    box-shadow: inset 0 -1px 0 var(--pane-tab-active-border);
  }
  /* The additional details (extensionEditor.css:450-505): 12 px in, a 120 % title 12 px above its entries. */
  .content {
    padding: 12px;
  }
  .additional + .additional {
    margin-top: 20px;
  }
  .additional h2 {
    margin: 0;
    padding-bottom: 12px;
    font-size: 120%;
    font-weight: normal;
  }
  .file {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 0;
    font-size: 90%;
  }
  .file-text {
    flex: 1;
    min-width: 0;
  }
  .file-name {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .file-meta {
    color: var(--fg-description);
  }
  .file .label {
    margin: 0;
  }
  .status-line {
    margin-top: 8px;
    font-size: 13px;
    color: var(--fg-description);
  }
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
    user-select: text;
    overflow-wrap: anywhere;
  }
  .entry-body p,
  .entry-body h3 {
    margin: 4px 0;
  }
  .entry-body h3 {
    font-size: 13px;
    font-weight: 600;
  }
  .entry-body li {
    margin: 2px 0 2px 16px;
  }
</style>
