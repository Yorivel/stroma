<script lang="ts">
  /*
   * The Import Report tab (importreport.ts): what an import from another mod manager brought, what it didn't, and what needs a
   * look, in the release notes' look (ReleaseNotes.svelte). Its links lead to the mods, the profiles and the Tools view.
   */
  import Markdown from './Markdown.svelte';
  import PageFind from './PageFind.svelte';
  import { takesFocus } from '#lib/focus.ts';
  import {
    linkOf,
    reportBlocks,
    type ArchiveCheck,
    type Imported,
    type MovedSetup,
    type ReportLink,
  } from '#lib/importreport.ts';
  import { scrollbar } from '#lib/scrollbar.ts';

  let {
    report,
    check,
    comparing,
    moved,
    game,
    supported,
    has,
    hasProfile,
    onopen,
  }: {
    report: Imported;
    /** Its mods against their archives, once that is known; and whether they are being compared. */
    check: ArchiveCheck | null;
    comparing: boolean;
    /** The setups whose mods can go back. */
    moved: MovedSetup[];
    /** The game's name. */
    game: string;
    /** Whether Stroma can start it with mods. */
    supported: boolean;
    /** Whether the game still has the mod, and the profile. */
    has: (mod: string) => boolean;
    hasProfile: (profile: string) => boolean;
    onopen: (link: ReportLink) => void;
  } = $props();

  const blocks = $derived(reportBlocks(report, game, has, hasProfile, check, comparing, moved, supported));
  const from = $derived(report.setup === report.manager ? report.manager : `${report.manager}: ${report.setup}`);
</script>

<!-- (focusable, so PageDown and Space scroll it) -->
<PageFind>
  <div class="import-report" tabindex="-1" {@attach scrollbar()} {@attach takesFocus()}>
    <Markdown {blocks} onpage={(href) => onopen(linkOf(href))}>
      {#snippet before()}<h1>Import from {from}</h1>{/snippet}
    </Markdown>
  </div>
</PageFind>

<style>
  .import-report {
    flex: 1;
    min-height: 0;
    overflow: auto;
    outline: none;
    background: var(--editor-bg);
    color: var(--editor-fg);
    font-size: 13px;
    user-select: text;
  }
</style>
