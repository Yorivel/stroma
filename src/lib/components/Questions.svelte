<script lang="ts">
  /*
   * What Stroma asks the user now: a list to pick from (picks.svelte.ts, PickCard.svelte), and over it a question
   * (questions.svelte.ts), as a card in the shared dialog. VS Code asks in Windows' own
   * dialogs; Stroma's are cards in the style of its sign-in (docs/VSCODE-PARITY.md, "Dialogs"). Beside the workbench,
   * not in it: the core's questions are answered also when the workbench couldn't be drawn.
   */
  import { listen } from '@tauri-apps/api/event';
  import { questions } from '#lib/questions.svelte.ts';
  import { picks } from '#lib/picks.svelte.ts';
  import { seekAttention, unlisten } from '#lib/tauri.ts';
  import Dialog from './Dialog.svelte';
  import PickCard from './PickCard.svelte';

  // (listening first: what waited before is asked for after)
  $effect(() => {
    const take = () => void questions.takeFromCore();
    return unlisten(listen('question', take).then((stop) => (take(), stop)));
  });

  let checked = $state(false);
  $effect(() => {
    if (!questions.now) return;
    checked = false;
    seekAttention();
  });
</script>

{#if picks.now}
  {#key picks.now}<PickCard request={picks.now} />{/key}
{/if}
{#if questions.now}
  {const asked = $derived(questions.now)}
  {const answer = (chosen: number | null) => void questions.answer(asked, { chosen, checked })}
  <Dialog
    title={asked.message}
    width={520}
    question
    buttons={asked.buttons.map((label, i) => ({ label, primary: i === asked.default, run: () => answer(i) }))}
    cancel={asked.cancel ? 'Cancel' : 'OK'}
    cancelPrimary={asked.default === null}
    oncancel={() => answer(null)}
    checkbox={asked.checkbox ?? undefined}
    bind:checked
  >
    {#snippet icon()}<span class={['codicon', `codicon-${asked.kind}`, asked.kind]}></span>{/snippet}
    {#if asked.detail}
      <div class="dialog-message-detail">
        {#each asked.detail.split(/\n{2,}/) as paragraph, i (i)}<p>{paragraph}</p>{/each}
      </div>
    {/if}
  </Dialog>
{/if}

<style>
  .info {
    color: var(--info);
  }
  .warning {
    color: var(--warning);
  }
  p {
    margin: 0;
    white-space: pre-line;
  }
  p + p {
    margin-top: 10px;
  }
</style>
