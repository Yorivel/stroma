<script lang="ts">
  /*
   * The first run's setup page (setup.rs, issue #27), on the Welcome page's layout: the folder Stroma sets up in (the
   * one Stroma.exe is in when it is named Stroma, else a Stroma folder in it), what
   * the placement check finds wrong with it, and the two ways on: Set Up Here (the folders are made, Stroma starts
   * again in them) or Choose Another Folder... (Windows' folder picker; Stroma copies itself there and the copy takes
   * over). The primary button is Set Up Here, or Choose Another Folder... when the folder is a bad place; then the
   * page also suggests better folders (next to a Steam library, a Games\Stroma of its own), one click each: the
   * folder is made and Stroma copied there. Stroma already set up elsewhere on this PC (installs.rs) comes first, its
   * button the primary one: Update to <version> (this exe in its place) or Open It; that install then starts and this
   * one quits. Nothing is written before a button or a suggestion is pressed.
   */
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { onMount } from 'svelte';
  import { unlisten, windowReady } from '$lib/tauri';
  import type { SetupView } from '$lib/types';
  import GettingStarted from './GettingStarted.svelte';

  let { view }: { view: SetupView } = $props();

  /** A button's work is under way, or the next Stroma is taking over (handoff.rs): every button waits. */
  let busy = $state(false);
  /** Why the last attempt failed. */
  let error = $state('');
  const warned = $derived(view.notices.length > 0);
  /** Stroma is set up elsewhere: its button is the primary one. */
  const found = $derived(view.installs.length > 0);

  async function run(
    command: 'set_up_here' | 'set_up_elsewhere' | 'set_up_in' | 'use_install',
    args?: { folder: string } | { exe: string },
  ) {
    busy = true;
    error = '';
    try {
      // (on its way: the next Stroma takes over this window; only a closed folder picker answers false)
      const handingOver = await invoke<boolean | null>(command, args);
      if (handingOver === false) busy = false;
    } catch (e) {
      error = String(e);
      busy = false;
    }
  }

  onMount(windowReady);
  // The next Stroma quit before taking over: say so, and the page is usable again.
  $effect(() =>
    unlisten(
      listen<string>('handoff-failed', (e) => {
        error = e.payload;
        busy = false;
      }),
    ),
  );
</script>

<GettingStarted subtitle="Set up">
  {#snippet left()}
    {#if found}
      <div class="index-list">
        <h2>Already set up</h2>
        <p>
          Stroma is set up on this PC already. Update it to keep its mods, profiles and settings, or set up another one
          below.
        </p>
        <ul>
          {#each view.installs as install, i (install.exe)}
            <li class="install">
              <span class="icon-widget codicon codicon-folder"></span><span class="where"
                >{install.folder}<span class="description-small">Stroma {install.version}</span></span
              >
              <button
                class="monaco-button {i === 0 ? 'primary' : 'secondary'}"
                disabled={busy}
                onclick={() => run('use_install', { exe: install.exe })}
                >{install.older ? `Update to ${view.version}` : 'Open It'}</button
              >
            </li>
          {/each}
        </ul>
      </div>
    {/if}
    <div class="index-list">
      <h2>This folder</h2>
      <!-- (long paths break after a backslash, not inside a name) -->
      <p class="folder">
        {#each view.folder.split('\\') as part, i (i)}{#if i}\<wbr />{/if}{part}{/each}
      </p>
      <p>
        Stroma.exe and your games' mods, profiles and settings will be kept in this folder. Nothing is written until you
        choose.
      </p>
      {#each view.notices as n (n.id)}
        <p class="notice">
          <span class="codicon codicon-warning"></span><span
            >{n.message} <span class="description-small">{n.suggestion}</span></span
          >
        </p>
      {/each}
      <div class="buttons">
        <button
          class="monaco-button {warned || found ? 'secondary' : 'primary'}"
          disabled={busy}
          onclick={() => run('set_up_here')}>Set Up Here</button
        >
        <button
          class="monaco-button {warned && !found ? 'primary' : 'secondary'}"
          disabled={busy}
          onclick={() => run('set_up_elsewhere')}>Choose Another Folder...</button
        >
      </div>
      {#if error}
        <p class="notice error"><span class="codicon codicon-error"></span><span>{error}</span></p>
      {/if}
    </div>
    {#if view.suggestions.length}
      <div class="index-list">
        <h2>Suggested folders</h2>
        <ul>
          {#each view.suggestions as s (s.folder)}
            <li class="link-row">
              <button class="button-link" disabled={busy} onclick={() => run('set_up_in', { folder: s.folder })}
                ><span class="icon-widget codicon codicon-folder"></span>{s.folder}</button
              ><span class="path description-small">{s.detail}</span>
            </li>
          {/each}
        </ul>
      </div>
    {/if}
  {/snippet}
  {#snippet right()}
    <div class="index-list">
      <h2>What goes there</h2>
      <ul class="tree">
        <li><span class="icon-widget codicon codicon-folder"></span>Stroma</li>
        <li class="nested"><span class="icon-widget codicon codicon-file-binary"></span>Stroma.exe</li>
        <li class="nested">
          <span class="icon-widget codicon codicon-folder"></span>Library<span class="description-small">
            one folder per game: its mods and profiles</span
          >
        </li>
        <li class="nested">
          <span class="icon-widget codicon codicon-folder"></span>System<span class="description-small">
            settings, logs and updates</span
          >
        </li>
      </ul>
      <p class="description-small">Your games' own folders stay untouched.</p>
    </div>
  {/snippet}
</GettingStarted>

<style>
  .folder {
    font-weight: var(--font-semibold);
  }
  /* A finding: the icon, then the message and what to do (as a notification's row). */
  .notice {
    display: flex;
    gap: 6px;
  }
  .notice .codicon {
    flex-shrink: 0;
    margin-top: 1px;
    color: var(--warning);
  }
  .notice.error .codicon {
    color: var(--error);
  }
  .buttons {
    display: flex;
    gap: 8px;
    margin: 16px 0;
  }
  /* An install: the folder and its version taking the room, its button at the end. */
  .install {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 4px;
  }
  .install .icon-widget {
    top: 0;
  }
  .where {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .where .description-small {
    padding-left: 1em;
  }
  .index-list .tree + p {
    margin-top: 8px;
  }
  .nested {
    padding-left: 22px;
  }
  .tree .description-small {
    padding-left: 1em;
  }
</style>
