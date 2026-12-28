<script lang="ts">
  /*
   * The question Stroma asks now (questions.svelte.ts), as a card in the shared dialog. VS Code asks in Windows' own
   * dialogs; Stroma's are cards in the style of its sign-in (docs/VSCODE-PARITY.md, "Dialogs"). Beside the workbench,
   * not in it: the core's questions are answered also when the workbench couldn't be drawn.
   */
  import { listen } from '@tauri-apps/api/event';
  import { getCurrentWindow, UserAttentionType } from '@tauri-apps/api/window';
  import { log } from '#lib/log.ts';
  import { questions } from '#lib/questions.svelte.ts';
  import { unlisten } from '#lib/tauri.ts';
  import Dialog from './Dialog.svelte';

  // (listening first: what waited before is asked for after)
  $effect(() => {
    const take = () => void questions.takeFromCore();
    return unlisten(listen('question', take).then((stop) => (take(), stop)));
  });

  let checked = $state(false);
  // Behind another program its taskbar button lights up, as Windows does it for a dialog: never in front by itself, a
  // game may be played there.
  $effect(() => {
    if (!questions.now) return;
    checked = false;
    if (!document.hasFocus())
      getCurrentWindow()
        .requestUserAttention(UserAttentionType.Informational)
        .catch((e) => log.warn(`the taskbar button couldn't be lit: ${e}`));
  });
</script>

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
