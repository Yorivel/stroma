<script lang="ts">
  /*
   * The page of a download or tracked mod that isn't installed, in the Mod view (#10, #130): the installed mod's page
   * (ModWindow.svelte) with only the tab it can have yet, its page on Nexus Mods (NexusTab.svelte), so that installing it
   * adds tabs and moves nothing (#144). A download whose page isn't known has its files there instead.
   */
  import type { Snippet } from 'svelte';
  import PageFiles from './PageFiles.svelte';
  import PageHeader from './PageHeader.svelte';
  import PageTabs from './PageTabs.svelte';
  import WorkButton from './WorkButton.svelte';
  import { there } from '#lib/loaded.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import { hover } from '#lib/hover.ts';
  import type { Subject, Work } from '#lib/workbench/operations.svelte.ts';
  import type { Download, DownloadArchive, MenuEntry, NexusPage } from '#lib/types.ts';

  let {
    download,
    page,
    version,
    pageUrl,
    nexus,
    waiting,
    oninstall,
    oninstallmod,
    onget,
    onmanage,
    onlink,
    getLabel,
    doing,
    archiveMenu,
  }: {
    download: Download;
    page?: NexusPage;
    /** The version it tells (lib/pagefiles.ts). */
    version: string;
    /** Its page's address, if it has one. */
    pageUrl: string | null;
    /** The Nexus Mods tab, for a download whose page is known. */
    nexus?: Snippet;
    /** How many of its downloaded files wait for Install, and its button (of several it asks which). */
    waiting: number;
    oninstallmod: () => void;
    /** Install (or install again) one of its archives. */
    oninstall: (archive: DownloadArchive) => void;
    /** Not downloaded yet: getting its main file, and the button's text. */
    onget: () => void;
    getLabel: string;
    /** The Manage gear was clicked (its menu opens under it, right-aligned). */
    onmanage: (at: { x: number; y: number; keyboard: boolean }) => void;
    /** A link to open in the browser. */
    onlink: (url: string) => void;
    /** What runs on a mod or a file of it now, for its button. */
    doing: (mod: Subject) => Work | undefined;
    /** A downloaded file's right-click menu, `first` being its button. */
    archiveMenu: (archive: DownloadArchive, first: MenuEntry) => MenuEntry[];
  } = $props();

  const work = $derived(doing({ modId: download.modId, files: download.archives.map((a) => a.file) }));
</script>

<div class="mod-page page">
  <PageHeader pictureUrl={page?.pictureUrl} {onmanage}>
    {#snippet title()}<h1>{page?.name ?? download.name}</h1>{/snippet}
    {#snippet subtitle()}
      {#if page?.author}<span class="subtitle-entry">{page.author}</span>{/if}
      {#if page?.endorsements != null}
        <span class="subtitle-entry" {@attach hover({ text: 'Endorsements' })}>
          <span class="codicon codicon-thumbsup"></span>{page.endorsements.toLocaleString()}
        </span>
      {/if}
      {#if pageUrl}
        <button class="subtitle-entry link" onclick={() => pageUrl && onlink(pageUrl)}>Nexus Mods</button>
      {:else if download.modId === null}
        <span class="subtitle-entry">Not on Nexus Mods</span>
      {/if}
      {#if version}<span class="subtitle-entry">Version {version}</span>{/if}
    {/snippet}
    {#snippet actions()}
      {#if waiting}
        <WorkButton {work} class="label prominent" onclick={oninstallmod}>
          {waiting > 1 ? 'Install...' : 'Install'}
        </WorkButton>
      {:else if !download.archives.length && download.modId !== null}
        <WorkButton {work} class="label prominent" onclick={onget}>{getLabel}</WorkButton>
      {/if}
    {/snippet}
  </PageHeader>
  <PageTabs tabs={[['page', nexus ? 'Nexus Mods' : 'Downloads']]} value="page" label="Mod" />
  {#if nexus}
    {@render nexus()}
  {:else}
    <div class="files" {@attach scrollbar({ smooth: 125 })}>
      <!-- (no page, so nothing more to read) -->
      <PageFiles
        {download}
        files={there([])}
        {getLabel}
        {doing}
        {oninstall}
        {onget}
        onupdate={() => {}}
        onpossible={() => {}}
        {archiveMenu}
      />
    </div>
  {/if}
</div>

<style>
  .page {
    height: 100%;
    display: flex;
    flex-direction: column;
    overflow: hidden auto;
  }
  .files {
    flex: 1;
    min-height: 0;
    overflow: hidden auto;
    padding: 12px 20px 20px;
  }
</style>
