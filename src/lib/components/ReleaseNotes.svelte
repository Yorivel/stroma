<script lang="ts">
  /*
   * The release notes tab, as VS Code's (contrib/update/browser/releaseNotesEditor.ts): a version's notes in the editor
   * (Markdown.svelte has VS Code's look). The notes are this version's CHANGELOG.md section, built into the app.
   */
  import Markdown from './Markdown.svelte';
  import PageFind from './PageFind.svelte';
  import { takesFocus } from '#lib/focus.ts';
  import { scrollbar } from '#lib/scrollbar.ts';

  let {
    version,
    source,
    onlink,
  }: {
    /** The version the notes are for. */
    version: string;
    /** Its CHANGELOG section (Markdown). */
    source: string;
    /** Opens a link in the browser. */
    onlink: (url: string) => void;
  } = $props();
</script>

<!-- (focusable, so PageDown and Space scroll it) -->
<PageFind>
  <div class="release-notes" tabindex="-1" {@attach scrollbar()} {@attach takesFocus()}>
    <Markdown {source} {onlink}>
      {#snippet before()}<h1>Stroma {version}</h1>{/snippet}
    </Markdown>
  </div>
</PageFind>

<style>
  .release-notes {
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
