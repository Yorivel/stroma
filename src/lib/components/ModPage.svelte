<script lang="ts">
  /*
   * A download's page in the Secondary Side Bar (#10), as VS Code's extension page in a narrow editor
   * (contrib/extensions/browser/extensionEditor.ts, media/extensionEditor.css; measured live at 400 px, 2026-12-12):
   * a header 20 px in (12 px under it), the name in 26 px semi-bold, a 14 px subtitle whose entries a rule
   * separates (author, endorsements, the Nexus page), the summary 10 px under it, the actions 10 px under that (the
   * 11 px label buttons, 22 px, and the Manage gear), then the tabs (11 px capitals on a 36 px bar with the section
   * line under it, the open one underlined). Nexus's pictures are banners, not icons: the picture runs across the
   * top (the approved design) where VS Code puts a 128 px icon beside the name. Details lists the downloaded files
   * as the page's additional details (a 120 % title, 90 % entries).
   */
  import { scrollbar } from '$lib/scrollbar';
  import { hover } from '$lib/hover';
  import type { Download, DownloadArchive, NexusPage } from '$lib/types';

  let {
    download,
    page,
    nexusDomain,
    oninstall,
    onmanage,
    onlink,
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
  } = $props();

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
  const installedVersion = $derived(download.installed[0]?.version ?? null);

  const size = (bytes: number) =>
    bytes >= 1048576 ? `${(bytes / 1048576).toFixed(1)} MB` : `${Math.max(1, Math.round(bytes / 1024))} KB`;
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
  </header>
  <div class="navbar" role="tablist" aria-label="Mod page">
    <button class="tab checked" role="tab" aria-selected="true">Details</button>
  </div>
  <div class="content">
    <section class="additional">
      <h2>Downloaded Files</h2>
      {#each download.archives as archive (archive.file)}
        <div class="file">
          <div class="file-text">
            <div class="file-name">
              {archive.title}{#if archive.version && !archive.title.includes(archive.version)}<span
                  class="label-description">{archive.version}</span
                >{/if}
            </div>
            <div class="file-meta">
              {size(archive.size)} · {date(archive.modified)}{archive.installed.length ? ' · installed' : ''}
            </div>
          </div>
          <button class="label" onclick={() => oninstall(archive)}>
            {archive.installed.length ? 'Reinstall' : 'Install'}
          </button>
        </div>
      {/each}
    </section>
  </div>
</div>

<style>
  .mod-page {
    flex: 1;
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
</style>
