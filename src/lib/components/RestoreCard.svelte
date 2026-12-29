<script lang="ts">
  /*
   * The card before a Lite backup is restored (#133; restore.ts, workbench/restores.svelte.ts): what is on this PC, what is
   * downloaded, and the mods whose file nobody has any more, with what can be done about them. In the shared dialog.
   */
  import { restoreCard } from '#lib/restore.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import type { RestoreAnswer, RestoreAsk } from '#lib/workbench/restores.svelte.ts';
  import Dialog from './Dialog.svelte';
  import Markdown from './Markdown.svelte';

  let {
    ask,
    onanswer,
    onlink,
  }: { ask: RestoreAsk; onanswer: (answer: RestoreAnswer | null) => void; onlink: (url: string) => void } = $props();

  const card = $derived(restoreCard(ask.name, ask.check, ask.premium));
  const buttons = $derived(
    card.list.length
      ? [
          { label: '&Choose Files...', run: () => onanswer('files') },
          { label: '&Look Again', run: () => onanswer('look') },
          { label: '&Restore Anyway', run: () => onanswer('restore') },
        ]
      : [{ label: '&Restore', run: () => onanswer('restore') }],
  );
</script>

{#snippet missing()}
  <!-- (focusable: the arrows scroll it) -->
  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div class="missing" role="group" aria-label="Mods that can't be restored" tabindex="0" {@attach scrollbar()}>
    <Markdown blocks={card.list} {onlink} />
  </div>
{/snippet}

<Dialog title={card.title} {buttons} oncancel={() => onanswer(null)} body={card.list.length ? missing : undefined}>
  <div class="dialog-message-detail said"><Markdown blocks={card.detail} {onlink} /></div>
</Dialog>

<style>
  /* (in line with the title above it and the buttons below) */
  .said :global(article) {
    padding: 0;
  }
  .said :global(p) {
    margin: 0 0 10px;
  }
  .missing :global(article) {
    padding: 6px 28px;
  }
  .missing {
    min-height: 60px;
    overflow: auto;
  }
</style>
