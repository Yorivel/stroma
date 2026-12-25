<script lang="ts">
  /*
   * The game-file check's card (the vanilla check, games/vanilla.rs): it locks the window while Stroma reads or moves
   * a game's files (Check Game Files, the check after adding a game, the one before a launch, Clean Up), in the
   * onboarding's card (OnboardingCard), the sign-in step's layout: a large icon beside the text. The check can be
   * cancelled; its result stays in the card (a clean folder, or the files found with Clean Up...), as the sign-in step
   * turns into the account. The status bar shows the check too.
   *
   * At a launch it asks about a changed folder once: Play Anyway starts the game, and from then on the launch only says
   * what is new there. It also asks first when the game was updated since its mods were last played, and after the check it
   * shows how far the mods are. (Started outside Stroma, the notice's pill does both: notice.rs.)
   */
  import { tick } from 'svelte';
  import { bytes, plural } from '#lib/format.ts';
  import type { GameCheckState } from '#lib/types.ts';
  import CardProgress from './CardProgress.svelte';
  import OnboardingCard from './OnboardingCard.svelte';

  let {
    check,
    oncancel,
    oncleanup,
    onfull,
    oncheckagain,
    onopenfound,
    onmakemod,
    onlaunch,
    onanyway,
    onvanilla,
    onclose,
  }: {
    check: GameCheckState;
    /** Cancel: the check stops (what it read is kept for the next one). */
    oncancel: () => void;
    /** Clean Up...: the core asks, then moves the files. */
    oncleanup: () => void;
    /** Read Every File: the check again, hashing every file. */
    onfull: () => void;
    /** Check Again, after a clean-up. */
    oncheckagain: () => void;
    /** Open Folder, after a clean-up: "Found in Game Folder". */
    onopenfound: () => void;
    /** Make a Mod, after a clean-up: what it moved out. */
    onmakemod: () => void;
    /** Launch, though the game was updated. */
    onlaunch: () => void;
    /** Play Anyway, though the game's folder isn't as Steam installed it. */
    onanyway: () => void;
    /** Play Vanilla, as the game was updated. */
    onvanilla: () => void;
    onclose: () => void;
  } = $props();

  let card = $state<HTMLElement>();
  const name = $derived(check.game.name);
  const busy = $derived(check.phase === 'checking' || check.phase === 'cleaning');
  const [done, total] = $derived(check.progress ?? [0, 0]);
  /** The check has read all it had to: a launch goes on to start the game. */
  const read = $derived(!!check.progress && done >= total);
  const percent = $derived(total ? Math.floor((done * 100) / total) : 0);
  /** How far the mods are (a launch, after the check). */
  const prepared = $derived(check.launch && read ? (check.prepared ?? null) : null);
  const preparing = $derived(prepared !== null && prepared < 1000);
  const files = (n: number) => plural(n, 'file');
  /** What the check found, by kind (the empty ones left out). */
  const found = $derived(
    check.report
      ? (
          [
            ['not from Steam', check.report.extra],
            ['changed', check.report.changed],
            ['missing', check.report.missing],
          ] as [string, string[]][]
        ).filter(([, paths]) => paths.length)
      : [],
  );
  const clean = $derived(check.phase === 'result' && !found.length);

  // Each step's main button takes the focus (the card's footer, as the onboarding's steps).
  $effect(() => {
    void check.phase;
    void tick().then(() =>
      (
        card?.querySelector<HTMLElement>('.onboarding-a-btn-primary') ??
        card?.querySelector<HTMLElement>('.onboarding-a-btn-secondary')
      )?.focus(),
    );
  });
</script>

<OnboardingCard
  label={check.phase === 'updated' ? `${name} was updated` : `Checking ${name}'s files`}
  closable={!busy}
  bind:card
  {onclose}
>
  <div class="onboarding-a-signin game-check">
    <div class="onboarding-a-signin-brand">
      <span class="onboarding-a-signin-brand-icon">
        {#if check.phase === 'cleaning' || (check.launch && read)}
          <span class="big codicon codicon-loading codicon-modifier-spin" aria-hidden="true"></span>
        {:else if check.phase === 'updated'}
          <span class="big codicon codicon-info" aria-hidden="true"></span>
        {:else if check.phase === 'checking'}
          <span class="big codicon codicon-verified" aria-hidden="true"></span>
        {:else if clean || check.phase === 'cleaned'}
          <span class="big codicon codicon-pass" aria-hidden="true"></span>
        {:else}
          <span class="big codicon codicon-warning" aria-hidden="true"></span>
        {/if}
      </span>
    </div>
    <div class="onboarding-a-signin-content">
      <div class="onboarding-a-signin-content-main">
        {#if check.phase === 'updated'}
          <h2 class="onboarding-a-signin-title">{name} Was Updated</h2>
          <p class="onboarding-a-signin-subtitle wrap">
            From {check.update?.from} to {check.update?.to}, since you last played it with mods. Stroma prepares the
            mods again for the new version, but some may need an update of their own.
          </p>
          {#if check.update?.mods.length}
            <p class="onboarding-a-signin-subtitle wrap">
              These bring plugins written for one version of the game, so look for updates of them first:
            </p>
            <ul class="found" aria-label="Mods with plugins">
              {#each check.update.mods as mod (mod)}
                <li><span class="path">{mod}</span></li>
              {/each}
            </ul>
          {/if}
        {:else if preparing}
          <h2 class="onboarding-a-signin-title">Preparing {name}'s Mods</h2>
          <p class="onboarding-a-signin-subtitle wrap">
            Stroma puts the mods' files together, so each one reaches the game as the mod list says.
          </p>
          <div class="onboarding-a-signin-actions column">
            <CardProgress label="Mods prepared" percent={Math.floor((prepared ?? 0) / 10)} doing={check.doing ?? ''} />
          </div>
        {:else if check.phase === 'checking'}
          <h2 class="onboarding-a-signin-title">Checking {name}'s Files</h2>
          <p class="onboarding-a-signin-subtitle wrap">
            Stroma compares the game's folder with what Steam installed, so mods only ever go on top of the game as
            Steam has it.
          </p>
          <div class="onboarding-a-signin-actions column">
            {#if check.launch && read}
              <div class="onboarding-a-signin-confirmation">Starting {name}...</div>
            {:else}
              <CardProgress
                label="Files read"
                percent={check.progress ? percent : null}
                doing={check.progress
                  ? `${bytes(done)} of ${bytes(total)} read (${percent}%)`
                  : 'Reading Steam’s list of the game’s files...'}
              />
              <div class="hint">The first check reads every file; later ones read only what changed since.</div>
            {/if}
          </div>
        {:else if check.phase === 'cleaning'}
          <h2 class="onboarding-a-signin-title">Cleaning Up {name}'s Folder</h2>
          <p class="onboarding-a-signin-subtitle wrap">
            Moving the files that aren't as Steam installed them into the game's library folder...
          </p>
        {:else if check.phase === 'cleaned'}
          <h2 class="onboarding-a-signin-title">Moved {files(check.moved ?? 0)} out of {name}'s Folder</h2>
          <p class="onboarding-a-signin-subtitle wrap">
            They're in "Found in Game Folder" in its library folder: Make a Mod turns them into a mod (off at first),
            and the game's menus offer it later too. If Steam is restoring the game's own files, check again once it has
            finished.
          </p>
        {:else if clean}
          <h2 class="onboarding-a-signin-title">{name}'s Folder Is as Steam Installed It</h2>
          <p class="onboarding-a-signin-subtitle wrap">
            {check.report?.checked} files checked.{check.full
              ? ''
              : ' Only files changed since the last check were read.'}
          </p>
        {:else}
          <h2 class="onboarding-a-signin-title">
            {check.launch ? `${name} Wasn't Started` : `${name}'s Folder Isn't as Steam Installed It`}
          </h2>
          <p class="onboarding-a-signin-subtitle wrap">
            {check.launch ? 'Its folder has ' : 'It has '}{found
              .map(([kind, paths]) => `${files(paths.length)} ${kind}`)
              .join(', ')}. {#if check.launch}Play Anyway starts it as it is: your mods go on top, and Stroma only tells
              you when something else changes there.{/if} Clean Up moves the extra and changed files into its library folder,
            where you can put them back or make a mod of them; Steam then restores its own.
          </p>
          {#if check.launch && check.inTheWay}
            <p class="onboarding-a-signin-subtitle wrap">
              Stroma's own file goes where {check.inTheWay} is, so Play Anyway moves that one into the library folder.
            </p>
          {/if}
          {#if check.launch && check.report?.missing.length}
            <p class="onboarding-a-signin-subtitle wrap">With files missing, the game may not start.</p>
          {/if}
          <ul class="found" aria-label="Files found">
            {#each found as [kind, paths] (kind)}
              {#each paths as path (path)}
                <li><span class="path">{path}</span><span class="kind">{kind}</span></li>
              {/each}
            {/each}
          </ul>
        {/if}
      </div>
    </div>
  </div>
  {#snippet footerLeft()}
    {#if clean && !check.full}
      <button class="onboarding-a-btn onboarding-a-btn-secondary" type="button" onclick={onfull}>
        Read Every File
      </button>
    {/if}
  {/snippet}
  {#snippet footerRight(dismiss: () => void)}
    {#if check.phase === 'updated'}
      <button class="onboarding-a-btn onboarding-a-btn-secondary" type="button" onclick={dismiss}>Not Now</button>
      <button class="onboarding-a-btn onboarding-a-btn-secondary" type="button" onclick={onvanilla}>
        Play Vanilla
      </button>
      <button class="onboarding-a-btn onboarding-a-btn-primary" type="button" onclick={onlaunch}>Play</button>
    {:else if check.phase === 'checking'}
      {#if preparing || !(check.launch && read)}
        <button class="onboarding-a-btn onboarding-a-btn-secondary" type="button" onclick={oncancel}>Cancel</button>
      {/if}
    {:else if check.phase === 'cleaned'}
      <button class="onboarding-a-btn onboarding-a-btn-secondary" type="button" onclick={dismiss}>Close</button>
      <button class="onboarding-a-btn onboarding-a-btn-secondary" type="button" onclick={onopenfound}>
        Open Folder
      </button>
      <button class="onboarding-a-btn onboarding-a-btn-secondary" type="button" onclick={onmakemod}>Make a Mod</button>
      <button class="onboarding-a-btn onboarding-a-btn-primary" type="button" onclick={oncheckagain}>
        Check Again
      </button>
    {:else if check.phase === 'result'}
      {#if clean}
        <button class="onboarding-a-btn onboarding-a-btn-primary" type="button" onclick={dismiss}>Continue</button>
      {:else}
        <button class="onboarding-a-btn onboarding-a-btn-secondary" type="button" onclick={dismiss}>Not Now</button>
        <button
          class={['onboarding-a-btn', check.launch ? 'onboarding-a-btn-secondary' : 'onboarding-a-btn-primary']}
          type="button"
          onclick={oncleanup}
        >
          Clean Up...
        </button>
        {#if check.launch}
          <button class="onboarding-a-btn onboarding-a-btn-primary" type="button" onclick={onanyway}>
            Play Anyway
          </button>
        {/if}
      {/if}
    {/if}
  {/snippet}
</OnboardingCard>

<style>
  /* (the sign-in step's layout, without the disclaimer's space under it) */
  .game-check {
    padding-bottom: 4px;
  }
  .big {
    font-size: 96px;
    color: var(--fg-description);
  }
  .big.codicon-pass {
    color: var(--progress);
  }
  .big.codicon-warning {
    color: var(--warning);
  }
  .wrap {
    white-space: normal;
  }
  .column {
    flex-direction: column;
    gap: 6px;
    width: 420px;
    max-width: 100%;
  }
  .hint {
    font-size: 12px;
    color: var(--fg-description);
  }
  .found {
    list-style: none;
    margin: 4px 0 0;
    padding: 4px 0;
    max-height: 190px;
    overflow: auto;
    border: 1px solid var(--widget-border);
    border-radius: 6px;
    font-size: 12px;
  }
  .found li {
    display: flex;
    gap: 12px;
    padding: 1px 10px;
    line-height: 20px;
  }
  .path {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .kind {
    flex: none;
    color: var(--fg-description);
  }
</style>
