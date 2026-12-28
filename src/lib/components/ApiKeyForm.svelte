<script lang="ts">
  /*
   * Signing in with a Nexus Mods Personal API Key (the path for builds without Nexus's OAuth client id): what to do,
   * the key's input box, a refused key's message under it, and the API Access page again. The welcome step shows it
   * in place of its sign-in button, the Accounts menu in a dialog (Dialog.svelte, Workbench); either way it sits where the
   * user looks on coming back from the browser, not in the quick input at the window's top edge (the user, 12-15).
   *
   * The input is VS Code's input box (app.css .monaco-inputbox, 26 px); its error message as VS Code's input box
   * shows one (inputBox.css .monaco-inputbox-message: 12 px, 17 px lines, 0.4em padding, the validation colours, joined
   * to the box). Enter signs in. Under it, that the key is only for the test versions, and where it is kept (#134).
   */
  import { onMount } from 'svelte';

  let {
    key = $bindable(''),
    error = null,
    busy = false,
    onsubmit,
    onopenpage,
  }: {
    key?: string;
    /** Why the last key was refused (Nexus's answer), null for none. */
    error?: string | null;
    /** A key is being checked: the input waits. */
    busy?: boolean;
    /** Enter in the input. */
    onsubmit: () => void;
    /** Opens the API Access page (again). */
    onopenpage: () => void;
  } = $props();

  // The focus goes in, so coming back from the browser Ctrl+V pastes the key (after a menu that opened it has given
  // the focus back to its button).
  let input: HTMLInputElement;
  onMount(() => requestAnimationFrame(() => input?.focus()));
  // (refused: the next one pasted takes its place)
  $effect(() => {
    if (error) input.select();
  });
</script>

<div class="api-key-form">
  <ol class="steps">
    <li>On the API Access page, opened in your browser, copy your Personal API Key.</li>
    <li>Paste it here:</li>
  </ol>
  <div class={['monaco-inputbox', { invalid: !!error }]}>
    <input
      type="password"
      placeholder="Personal API Key"
      aria-label="Nexus Mods Personal API Key"
      autocomplete="off"
      spellcheck="false"
      readonly={busy}
      bind:this={input}
      bind:value={key}
      onkeydown={(e) => {
        if (e.key === 'Enter' && key.trim() && !busy) {
          e.preventDefault();
          onsubmit();
        }
      }}
    />
  </div>
  {#if busy}<div class="checking" role="status">Checking the key...</div>{/if}
  {#if error}<div class="message" role="alert">{error}</div>{/if}
  <p class="about">
    The key is only for this test version, until Nexus Mods has registered Stroma. It is kept in Windows' credential
    store and sent only to Nexus Mods.
  </p>
  <a
    class="again"
    href="https://www.nexusmods.com/users/myaccount?tab=api"
    onclick={(e) => (e.preventDefault(), onopenpage())}
  >
    Open the API Access page again
  </a>
</div>

<style>
  .api-key-form {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }
  .steps {
    margin: 0 0 8px;
    padding-left: 18px;
    line-height: 20px;
  }
  .monaco-inputbox input {
    padding: 4px 6px;
    line-height: 17px;
  }
  .message {
    margin-top: -1px;
    padding: 0.4em;
    font-size: 12px;
    line-height: 17px;
    overflow-wrap: break-word;
    color: var(--fg);
    border: 1px solid var(--validation-error-border);
    background: var(--validation-error-bg);
  }
  .checking {
    margin-top: 4px;
    font-size: 12px;
    line-height: 17px;
    color: var(--fg-description);
  }
  .about {
    margin: 8px 0 0;
    font-size: 12px;
    line-height: 17px;
    color: var(--fg-description);
  }
  .again {
    align-self: flex-start;
    margin-top: 8px;
    color: var(--fg-link);
    text-decoration: none;
  }
  .again:hover {
    color: var(--fg-link-active);
    text-decoration: underline;
  }
</style>
