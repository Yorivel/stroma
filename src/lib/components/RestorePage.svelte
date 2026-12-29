<script lang="ts">
  /*
   * The page of the mods of a game that still wait for their files after a Lite backup was restored (#133; restore.ts), in
   * the import report's look.
   */
  import Markdown from './Markdown.svelte';
  import PageFind from './PageFind.svelte';
  import { takesFocus } from '#lib/focus.ts';
  import { linkOf, restorePage, type RestoreCheck, type RestoreLink } from '#lib/restore.ts';
  import { scrollbar } from '#lib/scrollbar.ts';

  let {
    check,
    premium,
    running,
    troubles,
    game,
    onopen,
    onlink,
  }: {
    check: RestoreCheck;
    /** The account is Premium: files download from here. */
    premium: boolean;
    /** Its mods are being restored. */
    running: boolean;
    /** Why some of them couldn't be, the last time. */
    troubles?: ReadonlyMap<string, string>;
    /** The game's name. */
    game: string;
    onopen: (link: RestoreLink) => void;
    onlink: (url: string) => void;
  } = $props();
</script>

<!-- (focusable, so PageDown and Space scroll it) -->
<PageFind>
  <div class="restore-page" tabindex="-1" {@attach scrollbar()} {@attach takesFocus()}>
    <Markdown blocks={restorePage(check, premium, running, troubles)} onpage={(href) => onopen(linkOf(href))} {onlink}>
      {#snippet before()}<h1>Restore {game}</h1>{/snippet}
    </Markdown>
  </div>
</PageFind>

<style>
  .restore-page {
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
