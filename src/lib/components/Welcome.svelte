<script lang="ts">
  /*
   * VS Code's welcome page as an editor tab (contrib/welcomeGettingStarted/browser/gettingStarted.ts), on its layout
   * (GettingStarted.svelte): Start and Recent on the left; on the right, where VS Code lists walkthroughs, how Stroma
   * works; the footer with "Show welcome page on startup".
   *
   * Start lists commands (their palette labels and icons, as the app defines them, only those that can run now);
   * Recent lists the open game's profiles, the way VS Code lists recent folders: the name as a link, its details
   * after it. Picking one opens it.
   */
  import type { Command } from '$lib/commands';
  import GettingStarted from './GettingStarted.svelte';

  /** A Recent entry: its name (the link), what follows it, and what picking it does. */
  export interface RecentEntry {
    name: string;
    detail: string;
    open: () => void;
  }

  let {
    start,
    recent,
    showOnStartup,
    onshowonstartup,
  }: {
    start: Command[];
    recent: RecentEntry[];
    showOnStartup: boolean;
    onshowonstartup: (show: boolean) => void;
  } = $props();

  const toggle = () => onshowonstartup(!showOnStartup);
</script>

<GettingStarted subtitle="Mod manager">
  {#snippet left()}
    <div class="index-list start-container">
      <h2>Start</h2>
      <ul>
        {#each start.filter((c) => c.enabled?.() ?? true) as c (c.id)}
          <li>
            <button class="button-link" onclick={c.run}>
              <span class="icon-widget codicon codicon-{c.icon ?? 'blank'}"></span>{c.label}
            </button>
          </li>
        {/each}
      </ul>
    </div>
    <div class="index-list recently-opened">
      <h2>Recent</h2>
      {#if recent.length}
        <ul>
          {#each recent as r (r.name)}
            <li>
              <button class="button-link" onclick={r.open}>{r.name}</button><span class="path">{r.detail}</span>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="description-small">You have no games yet. Add one to start.</p>
      {/if}
    </div>
  {/snippet}
  {#snippet right()}
    <div class="index-list">
      <h2>How it works</h2>
      <p>
        Stroma finds the games you have installed through Steam. Each game you add gets its own folder in
        Stroma\Library, with its mods and profiles. The game's own folder stays untouched.
      </p>
      <p class="description-small">Crimson Desert is supported. Other games can be added to organise their mods.</p>
    </div>
  {/snippet}
  {#snippet footer()}
    <!-- (VS Code's .showOnStartup: its checkbox and a label that toggles it too) -->
    <p class="showOnStartup">
      <button
        class="monaco-checkbox"
        role="checkbox"
        aria-checked={showOnStartup}
        aria-label="When checked, this page will be shown on startup."
        onclick={toggle}
      >
        {#if showOnStartup}<span class="codicon codicon-check"></span>{/if}
      </button>
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <span class="label" onclick={toggle}>Show welcome page on startup</span>
    </p>
  {/snippet}
</GettingStarted>

<style>
  /* The start-up checkbox's row (gettingStarted.css .showOnStartup): centred, 8 px between box and label. */
  .showOnStartup {
    display: flex;
    gap: 8px;
    justify-content: center;
    align-items: center;
    margin: 0;
    padding: 4px;
  }
  .showOnStartup .monaco-checkbox {
    --checkbox-size: 18px;
    margin-right: 2px;
  }
  .showOnStartup .label {
    cursor: pointer;
  }
  .index-list.recently-opened {
    margin-bottom: 8px; /* (spacing.size80) */
  }
  /* A Recent row: the name, then its details taking what is left (gettingStarted.css:240-255). */
  .recently-opened li {
    display: flex;
  }
  .recently-opened .button-link {
    flex-shrink: 0;
  }
  .path {
    flex: 1;
    min-width: 0;
    padding-left: 1em;
    overflow: hidden;
    text-overflow: ellipsis;
  }
</style>
