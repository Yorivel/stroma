<script lang="ts">
  /*
   * The page of a download or tracked mod that isn't installed, in the Mod view (#10, #130), as VS Code's extension page in a narrow editor
   * (contrib/extensions/browser/extensionEditor.ts, media/extensionEditor.css; measured live at 400 px, 2026-12-12):
   * a header 20 px in (12 px under it), the name in 26 px semi-bold, a 14 px subtitle whose entries a rule
   * separates (author, endorsements, the Nexus page), the summary 10 px under it, the actions 10 px under that (the
   * 11 px label buttons, 22 px, and the Manage gear), then the tabs (11 px capitals on a 36 px bar with the section
   * line under it, the open one underlined). Nexus's pictures are banners, not icons: the picture runs across the
   * top (the approved design) where VS Code puts a 128 px icon beside the name. Details: its description
   * (PageDescription), then its requirements and files (PageFiles), as the page's additional details. Changelog: PageChangelog.
   */
  import PageFind from './PageFind.svelte';
  import { READING, valueOf, type Loaded } from '#lib/loaded.ts';
  import PageDescription from './PageDescription.svelte';
  import PageChangelog from './PageChangelog.svelte';
  import PageFiles from './PageFiles.svelte';
  import WorkButton from './WorkButton.svelte';
  import type { Subject, Work } from '#lib/workbench/operations.svelte.ts';
  import PageTabs from './PageTabs.svelte';
  import { scrollbar } from '#lib/scrollbar.ts';
  import { fadeIn } from '#lib/dom.ts';
  import { hover } from '#lib/hover.ts';
  import type {
    Download,
    DownloadArchive,
    MenuEntry,
    DownloadUpdate,
    ModFile,
    NexusPage,
    Requirement,
    RequirementAction,
  } from '#lib/types.ts';

  let {
    download,
    page,
    nexusDomain,
    oninstall,
    waiting = 0,
    oninstallmod,
    onmanage,
    onlink,
    update,
    files: read = READING,
    description,
    tab = $bindable('details'),
    onupdate,
    getLabel,
    doing,
    onget,
    requirements,
    onrequirement,
    archiveMenu,
    onmod,
  }: {
    download: Download;
    page?: NexusPage;
    /** The game's name on Nexus Mods (its pages' addresses). */
    nexusDomain: string | null;
    /** Install (or install again) one of its archives. */
    oninstall: (archive: DownloadArchive) => void;
    /** How many of its downloaded files wait for Install, and its button (of several it asks which). */
    waiting?: number;
    oninstallmod: () => void;
    /** The Manage gear was clicked (its menu opens under it, right-aligned). */
    onmanage: (at: { x: number; y: number; keyboard: boolean }) => void;
    /** A link to open in the browser. */
    onlink: (url: string) => void;
    /** Its installed file's update, when checked. */
    update?: DownloadUpdate;
    /** Its page's files, newest first. */
    files?: Loaded<ModFile[]>;
    /** Its page's description (none: it has no page). */
    description?: Loaded<string>;
    /** The open tab (kept as other downloads are opened). */
    tab?: 'details' | 'changelog';
    /** "Update to ...". */
    onupdate: () => void;
    /** Not downloaded yet: the buttons' text, and getting one of the page's files (none: its main one). */
    getLabel: string;
    /** What runs on a mod or a file of it now, for its button. */
    doing: (mod: Subject) => Work | undefined;
    onget: (file?: ModFile) => void;
    /** What its page lists as required, as it stands in the open profile (PageFiles). */
    requirements?: Requirement[];
    onrequirement?: (r: Requirement, action: RequirementAction) => void;
    /** A downloaded file's right-click menu, `first` being its button. */
    archiveMenu: (archive: DownloadArchive, first: MenuEntry) => MenuEntry[];
    /** It is installed by now: to its mod's own page. */
    onmod?: () => void;
  } = $props();

  const work = $derived(doing({ modId: download.modId, files: download.archives.map((a) => a.file) }));

  const files = $derived(valueOf(read));

  /** Versions newer than the installed file have changelogs to read. */
  const news = $derived.by(() => {
    const since = files?.find((f) => f.fileId === update?.installedFile)?.date;
    return since !== undefined && files!.some((f) => f.date > since && f.changelogText.some((l) => l.trim()));
  });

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
</script>

<PageFind>
  <div class="mod-page" {@attach scrollbar({ smooth: 125 })}>
    <header>
      {#if page?.pictureUrl && !pictureFailed}
        <img
          class="picture"
          src={page.pictureUrl}
          alt=""
          {@attach fadeIn(page.pictureUrl)}
          onerror={() => (pictureFailed = true)}
        />
      {/if}
      <h1>{name}</h1>
      <div class="subtitle">
        <span class="subtitle-entry">
          {page?.author ?? (download.modId === null ? 'Not on Nexus Mods' : 'Nexus Mods')}
        </span>
        {#if page?.endorsements != null}
          <span class="subtitle-entry" {@attach hover({ text: 'Endorsements' })}>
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
        {#if onmod}<button class="label prominent" onclick={onmod}>Show Mod</button>{/if}
        {#if newest}
          <WorkButton
            {work}
            class={['label', { prominent: !download.installed.length }]}
            onclick={() => (waiting ? oninstallmod() : oninstall(newest))}
          >
            {!waiting ? 'Reinstall' : waiting > 1 ? 'Install...' : 'Install'}
          </WorkButton>
        {:else if !download.installed.length && download.modId !== null}
          <WorkButton {work} class="label prominent" onclick={() => onget()}>{getLabel}</WorkButton>
        {/if}
        {#if update?.update.kind === 'available' && !(newest && work)}
          <WorkButton {work} class="label prominent" onclick={onupdate}>
            Update to {update.file?.version ?? 'the newest file'}
          </WorkButton>
        {/if}
        {#if installedVersion}<span class="status">Installed: {installedVersion}</span>{/if}
        <button
          class="icon-button manage"
          aria-label="Manage"
          {@attach hover({ text: 'Manage' })}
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
          Update available{#if news}: <button class="link" onclick={() => (tab = 'changelog')}>What's new</button>{/if}
        </div>
      {:else if update?.update.kind === 'retired'}
        <div class="status-line">
          The author retired this file.{#if pageUrl}
            <button class="link" onclick={() => pageUrl && onlink(`${pageUrl}?tab=files`)}>See the files</button>{/if}
        </div>
      {/if}
    </header>
    <PageTabs
      tabs={[
        ['details', 'Details'],
        ['changelog', 'Changelog'],
      ]}
      bind:value={tab}
      label={'Mod page'}
    />
    <div class="content">
      {#if tab === 'changelog'}
        <PageChangelog {download} files={read} {update} {pageUrl} {onlink} />
      {:else}
        {#if description}
          {#key download.key}<PageDescription {description} {onlink} />{/key}
        {/if}
        <PageFiles
          {download}
          files={read}
          {update}
          {getLabel}
          {doing}
          {oninstall}
          {onget}
          {onupdate}
          {requirements}
          {onrequirement}
          {archiveMenu}
        />
      {/if}
    </div>
  </div>
</PageFind>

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
  .description {
    margin-top: 10px;
    line-height: 18.2px;
  }
  .status {
    margin-right: 6px;
    font-size: 13px;
    color: var(--fg-description);
  }
  .manage {
    color: var(--fg-icon);
  }
  /* The additional details (extensionEditor.css:450-505): 12 px in, a 120 % title 12 px above its entries. */
  .content {
    padding: 12px;
  }
  .status-line {
    margin-top: 8px;
    font-size: 13px;
    color: var(--fg-description);
  }
</style>
