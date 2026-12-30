<script lang="ts">
  /*
   * A mod page's Nexus Mods tab (#54), before the mod is installed and after (#144): its page there, drawn by Stroma from
   * Nexus's API: the whole description, the changelog, the files. A link to another mod of the game shows that mod's page here, under its name with a button
   * back; every other link opens in the browser.
   */
  import LoadState from './LoadState.svelte';
  import { type Loaded } from '#lib/loaded.ts';
  import { untrack } from 'svelte';
  import Description from './Description.svelte';
  import PageChangelog from './PageChangelog.svelte';
  import PageFind from './PageFind.svelte';
  import PageFiles from './PageFiles.svelte';
  import WorkButton from './WorkButton.svelte';
  import type { Subject, Work } from '#lib/workbench/operations.svelte.ts';
  import { hover } from '#lib/hover.ts';
  import { leading } from '#lib/updates.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import { toolbar } from '#lib/keys.ts';
  import type {
    Download,
    DownloadArchive,
    MenuEntry,
    DownloadUpdate,
    ModFile,
    NexusPage,
    NexusSubTab,
    Requirement,
    RequirementAction,
  } from '#lib/types.ts';

  let {
    download,
    page,
    pageUrl,
    description,
    files,
    updates,
    followed,
    tops,
    subTab = $bindable(),
    getLabel,
    doing,
    onback,
    onlink,
    onbrowser,
    oninstall,
    waiting = 0,
    oninstallmod,
    onget,
    onupdate,
    onpossible,
    requirements,
    onrequirement,
    archiveMenu,
  }: {
    /** The mod whose page shows, as the Downloads view has it. */
    download: Download;
    page?: NexusPage;
    pageUrl: string;
    /** Its description (BBCode). */
    description: Loaded<string>;
    files: Loaded<ModFile[]>;
    updates?: DownloadUpdate[];
    /** The page came from a link: it has its own header, with the way back. */
    followed: boolean;
    /** Where each page was scrolled to, for the way back and for the page of a mod that was just installed. */
    tops: Map<string, number>;
    subTab: NexusSubTab;
    getLabel: string;
    /** What runs on a mod or a file of it now, for its button. */
    doing: (mod: Subject) => Work | undefined;
    onback: () => void;
    /** A link in the page. */
    onlink: (url: string) => void;
    /** A page to open in the browser. */
    onbrowser: (url: string) => void;
    oninstall: (archive: DownloadArchive) => void;
    /** How many of its downloaded files wait for Install, and its button (of several it asks which). */
    waiting?: number;
    oninstallmod: () => void;
    onget: (file?: ModFile) => void;
    onupdate: (update: DownloadUpdate) => void;
    onpossible: (update: DownloadUpdate) => void;
    /** What its page lists as required, as it stands in the open profile (PageFiles). */
    requirements?: Requirement[];
    onrequirement?: (r: Requirement, action: RequirementAction) => void;
    /** A downloaded file's right-click menu, `first` being its button. */
    archiveMenu: (archive: DownloadArchive, first: MenuEntry) => MenuEntry[];
  } = $props();

  const SUB_TABS: [NexusSubTab, string][] = [
    ['description', 'Description'],
    ['changelog', 'Changelog'],
    ['downloads', 'Downloads'],
  ];

  let scroller = $state<HTMLDivElement>();
  const place = $derived(`${download.modId}|${subTab}`);
  let shown: string | undefined;
  $effect(() => {
    const top = tops.get(place) ?? 0;
    const turned = shown !== undefined && shown !== place;
    shown = place;
    untrack(() => {
      if (!scroller) return;
      scroller.scrollTop = top;
      // (a link or button that led here may be gone: the keys scroll the page)
      if (turned && document.activeElement === document.body) scroller.focus();
    });
  });
</script>

<PageFind>
  <div class="nexus">
    {#if followed}
      <div class="followed">
        <button class="icon-button" aria-label="Go Back" {@attach hover({ text: 'Go Back' })} onclick={onback}>
          <span class="codicon codicon-arrow-left"></span>
        </button>
        <div class="followed-text">
          <span class="followed-name">{page?.name ?? download.name}</span>
          {#if page?.author}<span class="label-description">{page.author}</span>{/if}
          {#if download.installed.length}<span class="label-description">installed</span>{/if}
        </div>
        {#if !download.installed.length}
          <WorkButton
            work={doing({ modId: download.modId, files: download.archives.map((a) => a.file) })}
            class="label prominent"
            onclick={() => (waiting ? oninstallmod() : onget())}
          >
            {waiting ? (waiting > 1 ? 'Install...' : 'Install') : getLabel}
          </WorkButton>
        {/if}
      </div>
    {/if}
    <!-- (as the page's tabs: one Tab stop, the arrows between its buttons; PageTabs.svelte) -->
    <div class="bar" {@attach toolbar({ label: 'Page on Nexus Mods', start: '.prominent' })}>
      {#each SUB_TABS as [id, label] (id)}
        <button
          class={['label', { prominent: subTab === id }]}
          aria-pressed={subTab === id}
          onclick={() => (subTab = id)}
        >
          {label}
        </button>
      {/each}
      <button class="link" onclick={() => onbrowser(pageUrl)}>Open on Nexus Mods</button>
    </div>
    <div
      class="sheet"
      tabindex="-1"
      bind:this={scroller}
      onscroll={(e) => tops.set(place, e.currentTarget.scrollTop)}
      {@attach scrollbar({ smooth: 125 })}
    >
      {#if subTab === 'changelog'}
        <div class="inset">
          <PageChangelog {download} {files} update={leading(updates)} {pageUrl} onlink={onbrowser} />
        </div>
      {:else if subTab === 'downloads'}
        <div class="inset">
          <PageFiles
            {download}
            {files}
            {updates}
            {getLabel}
            {doing}
            {oninstall}
            {onget}
            {onupdate}
            {onpossible}
            {requirements}
            {onrequirement}
            {archiveMenu}
          />
        </div>
      {:else if description.state !== 'there'}
        <LoadState of={description} what="the description" />
      {:else if description.value.trim()}
        <Description source={description.value} {onlink} />
      {:else}
        <p class="placeholder">This mod has no description on Nexus Mods.</p>
      {/if}
    </div>
  </div>
</PageFind>

<style>
  .nexus {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .followed {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 10px 20px 0 16px;
  }
  .followed-text {
    flex: 1;
    min-width: 0;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .followed-name {
    font-size: 18px;
    font-weight: 600;
  }
  .bar {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    padding: 12px 20px 8px 18px;
  }
  .bar .link {
    margin-left: auto;
  }
  .sheet {
    outline: none;
    flex: 1;
    min-height: 0;
    overflow: hidden auto;
  }
  .inset {
    max-width: 882px;
    margin: 0 auto;
    padding: 4px 20px 20px;
  }
  .sheet > .placeholder {
    margin: 4px 20px;
    color: var(--fg-description);
  }
</style>
