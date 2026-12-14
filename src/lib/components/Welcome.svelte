<script lang="ts">
  /*
   * VS Code's welcome page as an editor tab (contrib/welcomeGettingStarted/browser/gettingStarted.ts), on its layout
   * (GettingStarted.svelte): Start and Recent on the left; on the right, where VS Code lists walkthroughs, how Stroma
   * works; the footer with "Show welcome page on startup".
   *
   * Start lists commands (their palette labels and icons, as the app defines them, only those that can run now);
   * Recent lists the profiles opened, of any game, the way VS Code lists recent folders (gettingStarted.ts
   * buildRecentlyOpenedList): the 5 most recent, the name as a link and its game after it, an x on the hovered row
   * removing it (also in its context menu), then More... (all of them: New Tab...) when there are more.
   */
  import type { Command } from '$lib/commands';
  import { contextmenu } from '$lib/contextmenu.svelte';
  import { hover } from '$lib/hover';
  import GettingStarted from './GettingStarted.svelte';

  /** A Recent entry: its name (the link), what follows it, what picking it does and its removal. */
  export interface RecentEntry {
    id: string;
    name: string;
    detail: string;
    open: () => void;
    remove: () => void;
  }

  /** How many Recent shows (VS Code's index list limit). */
  const RECENT_SHOWN = 5;

  let {
    start,
    recent,
    hasGames,
    onmore,
    moreKey,
    showOnStartup,
    onshowonstartup,
  }: {
    start: Command[];
    recent: RecentEntry[];
    /** Any game added: Recent's empty text asks to open a profile, else to add a game. */
    hasGames: boolean;
    /** More... and the empty text's link: every profile to pick from (New Tab...). */
    onmore: () => void;
    /** More...'s key, for its hover. */
    moreKey?: string;
    showOnStartup: boolean;
    onshowonstartup: (show: boolean) => void;
  } = $props();

  const menu = (r: RecentEntry) => () => [
    { label: 'Open', run: r.open },
    { label: 'Remove from Recent', run: r.remove },
  ];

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
          {#each recent.slice(0, RECENT_SHOWN) as r (r.id)}
            <li class="link-row" use:contextmenu={menu(r)}>
              <button class="button-link" aria-label="Open profile {r.name} of {r.detail}" onclick={r.open}
                >{r.name}</button
              ><span class="path">{r.detail}</span>
              <button
                class="icon-button remove codicon codicon-close"
                aria-label="Remove {r.name} from Recent"
                use:hover={{ text: 'Remove from Recent' }}
                onclick={r.remove}
              ></button>
            </li>
          {/each}
          {#if recent.length > RECENT_SHOWN}
            <li class="more">
              <button
                class="button-link"
                use:hover={{ text: `Show All Profiles${moreKey ? ` (${moreKey})` : ''}` }}
                onclick={onmore}>More...</button
              >
            </li>
          {/if}
        </ul>
      {:else if hasGames}
        <p class="description-small">
          You have no recent profiles, <button class="button-link" onclick={onmore}>open one</button> to start.
        </p>
      {:else}
        <p class="description-small">You have no games yet. Add one to start.</p>
      {/if}
    </div>
  {/snippet}
  {#snippet right()}
    <div class="index-list">
      <h2>How it works</h2>
      <p>
        Stroma finds the games you have installed through Steam. Each game you add gets its own folder in a Stroma
        library (a Stroma folder on the game's drive), with its mods and profiles. The game's own folder stays
        untouched.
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
  /* A row's x (gettingStarted.css .recently-opened-delete-button): 24 px at the row's right end, room kept for it,
     shown while the row is hovered or holds focus. */
  .recently-opened li.link-row {
    position: relative;
    padding-right: 24px;
  }
  .remove {
    visibility: hidden;
    position: absolute;
    right: 0;
    top: 50%;
    transform: translateY(-50%);
    width: 24px;
    height: 24px;
    padding: 4px;
    font-size: 16px;
  }
  li:hover > .remove,
  li:focus-within > .remove {
    visibility: visible;
  }
</style>
