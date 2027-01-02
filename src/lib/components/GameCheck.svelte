<script lang="ts">
  /*
   * The game-file check's card (the vanilla check, games/vanilla.rs): it locks the window while Stroma reads or moves
   * a game's files (Check Game Files, the check after adding a game, the one before a launch, Clean Up), in the
   * onboarding's card (OnboardingCard), the sign-in step's layout: a large icon beside the text. The check can be
   * cancelled; its result stays in the card (a clean folder, or the files found with Clean Up...), as the sign-in step
   * turns into the account. The status bar shows the check too.
   *
   * The files found have ticks (FoundFiles.svelte), and under them is what Clean Up does with the ticked ones: move them to
   * Found Files (FoundTree.svelte), into Game Output with a copy there, or delete them. It says why the folder should be clean,
   * and that the setup in it may not work the same again (cleanup.ts). What takes files out takes two presses (SureButton).
   * A game Stroma doesn't support yet keeps its folder: what was found is only listed (the core refuses it too, #161).
   *
   * At a launch it asks about a changed folder once: Play Anyway starts the game, and from then on the launch only says
   * what is new there. It also asks first when the game was updated since its mods were last played, and after the check it
   * shows how far the mods are. Mods that don't work with the game's version are asked about once too, those of an updated
   * game in the same question; a click on one shows it. (Started outside Stroma, the notice's pill does both: notice.rs.)
   * Play Without Mods (`plain`) asks in the same way, but about each new file that could be a mod's (#175).
   */
  import { tick } from 'svelte';
  import { beforeCleanUp, sureLabel } from '#lib/cleanup.ts';
  import { bytes, plural } from '#lib/format.ts';
  import { isPutRight } from '#lib/workbench/misfits.ts';
  import type { CleanUpKind, GameCheckState, Misfit, Misfits } from '#lib/types.ts';
  import type { Subject, Work } from '#lib/workbench/operations.svelte.ts';
  import { choiceKeys } from '#lib/keys.ts';
  import CardProgress from './CardProgress.svelte';
  import FoundFiles from './FoundFiles.svelte';
  import OnboardingCard from './OnboardingCard.svelte';
  import SureButton from './SureButton.svelte';
  import WorkButton from './WorkButton.svelte';

  let {
    check,
    oncancel,
    oncleanup,
    onvortex,
    onfull,
    oncheckagain,
    onshowfound,
    onlaunch,
    onanyway,
    onvanilla,
    onshowmod,
    onfix,
    getLabel,
    doing,
    onclose,
  }: {
    check: GameCheckState;
    /** Cancel: the check stops (what it read is kept for the next one). */
    oncancel: () => void;
    /** Clean Up: what to do with the files at `paths`. */
    oncleanup: (paths: string[], how: CleanUpKind) => void;
    /** Take Vortex's Mods Out. */
    onvortex: () => void;
    /** Read Every File: the check again, hashing every file. */
    onfull: () => void;
    /** Check Again, after a clean-up. */
    oncheckagain: () => void;
    /** Show Found Files, after a clean-up: the Explorer's pane. */
    onshowfound: () => void;
    /** Launch, though the game was updated, or not all of its mods fit its version. */
    onlaunch: () => void;
    /** Play Anyway, though the game's folder isn't as Steam installed it. */
    onanyway: () => void;
    /** Play Without Mods, as the game was updated, or not all of its mods fit its version. */
    onvanilla: () => void;
    /** A click on a mod that doesn't fit the game's version. */
    onshowmod: (name: string) => void;
    /** Puts one right (its `outcome` says how that goes): the mod that is off switched on, or the file for this version. */
    onfix: (misfit: Misfit) => Promise<void>;
    /** What the button of a file that isn't downloaded yet says. */
    getLabel: string;
    /** What runs on a mod now, for its button. */
    doing: (mod: Subject) => Work | undefined;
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

  const HOW: { id: CleanUpKind; label: string; about: string }[] = [
    {
      id: 'keep',
      label: 'Move to Found Files',
      about: 'Kept in the Explorer, where you can put them back or make a mod of them.',
    },
    {
      id: 'use',
      label: 'Move to Game Output',
      about:
        'The game gets them through Stroma from now on. A copy stays in Found Files; changed game files go only there.',
    },
    {
      id: 'delete',
      label: 'Delete for Good',
      about: 'For a fresh start: no copy is kept. Files that look like saves stay.',
    },
  ];
  let how = $state<CleanUpKind>('keep');
  /** The files ticked: at first all but Vortex's (it takes its own out), saves, and what does nothing by itself. */
  let ticked = $state<string[]>([]);
  // (the check's own, so going back to it after a declined question keeps them)
  const report = $derived(check.report);
  $effect.pre(() => {
    const r = report;
    if (!r) return;
    const left = new Set([...r.vortex, ...r.idle, ...r.saves]);
    ticked = [...r.extra, ...r.changed].filter((path) => !left.has(path));
  });
  const saves = $derived(new Set(check.report?.saves));
  const picked = $derived(how === 'delete' ? ticked.filter((path) => !saves.has(path)) : ticked);
  /** Clean Up has something to do: files ticked, or Steam's own to bring back. */
  const canClean = $derived(picked.length > 0 || !!check.report?.missing.length);
  const before = $derived(report && canClean ? beforeCleanUp(report, picked, how) : null);
  /** An unsupported game's list shows this many; the log has them all. */
  const LISTED = 200;
  const listed = $derived(found.flatMap(([kind, paths]) => paths.map((path) => ({ kind, path }))));
  /** The first few paths by name, and how many more there are. */
  const namedFew = (paths: string[]) =>
    paths.slice(0, 3).join(', ') + (paths.length > 3 ? ` and ${paths.length - 3} more` : '');
  const cleaned = $derived(check.cleaned);
  const fixing = $derived(!!check.unfit?.files.some((f) => f.outcome === 'working'));
  /** None is about the game's version: another file has its place. */
  const onlyTaken = $derived(!!check.unfit?.files.every((f) => f.taken));
  const unfitTitle = $derived(
    onlyTaken ? `${name} Doesn't Use All Mods' Files` : `Not All Mods Fit ${name} ${check.unfit?.version}`,
  );
  /** Something was put right: the launch looks again, so what is left is asked about. */
  const fixed = $derived(isPutRight(check.unfit?.files));

  const OUTCOMES = {
    on: 'Turned on',
    installed: 'Installed',
    opened: 'Opened on Nexus Mods: press Play here once it is installed',
  };
  async function putRight(misfit: Misfit) {
    await onfix(misfit);
    await tick();
    // (its button is gone)
    if (!card?.contains(document.activeElement)) focusMain();
  }

  // Each step's main button takes the focus (the card's footer, as the onboarding's steps).
  const focusMain = () =>
    (
      card?.querySelector<HTMLElement>('.onboarding-a-btn-primary') ??
      card?.querySelector<HTMLElement>('.onboarding-a-btn-secondary')
    )?.focus();
  $effect(() => {
    void check.phase;
    void tick().then(focusMain);
  });
</script>

<!-- What doesn't fit the game's version: a mod's name shows it, so its update is a click away. -->
{#snippet misfits({ files, version }: Misfits)}
  <ul class="found misfits" aria-label="Mods with a problem">
    {#each files as misfit, i (`${misfit.mod}|${misfit.file}`)}
      {const { mod, file, why, fix, outcome } = $derived(misfit)}
      <li>
        <div class="told">
          {#if mod && mod !== files[i - 1]?.mod}<button class="link" onclick={() => onshowmod(mod)}>{mod}</button>{/if}
          <span class="says">{file} {why}</span>
          {#if outcome === 'none'}<span class="says" role="status">
              Its page on Nexus Mods has no file for {version} yet.
            </span>{/if}
        </div>
        {#if outcome && outcome in OUTCOMES}
          <span class="outcome" role="status">
            <span class="codicon codicon-check" aria-hidden="true"></span>
            {OUTCOMES[outcome as keyof typeof OUTCOMES]}
          </span>
        {:else if fix && outcome !== 'none'}
          {const work = $derived(fix.kind === 'get' ? doing({ modId: fix.page }) : undefined)}
          <WorkButton
            class="extension-action"
            work={work ?? (outcome === 'working' ? { label: 'Installing...' } : undefined)}
            title={fix.kind === 'get'
              ? `${getLabel} the file for ${name} ${version}${fix.replace ? ` in place of ${fix.replace}` : ''}`
              : fix.kind === 'checkFiles'
                ? "Lists what isn't from Steam in the game's folder, to take it out"
                : `Turn on ${fix.mod}, which is among your mods`}
            onclick={() => void putRight(misfit)}
          >
            {fix.kind === 'get' ? getLabel : fix.kind === 'checkFiles' ? 'Check Game Files' : 'Turn On'}
          </WorkButton>
        {/if}
      </li>
    {/each}
  </ul>
{/snippet}

<!-- The files found, what to do with the ticked ones, and what that means for the setup in the folder. -->
{#snippet cleanUp()}
  {#if before}
    <p class="before">
      <span class="codicon codicon-warning" aria-hidden="true"></span>
      <span><strong>{before.lead}</strong> {before.text}</span>
    </p>
  {/if}
  <FoundFiles report={check.report!} bind:ticked keepsaves={how === 'delete'} />
  {#if check.report?.vortex.length}
    {const count = $derived(check.report.vortex.length)}
    <p class="hint">
      {files(count)} came from Vortex, which keeps its own copies. Without {count === 1 ? 'it' : 'them'} the game's own files
      are back, and the setup you play with now stops working, until Deploy Mods in Vortex.
      <SureButton
        class="link"
        label="Take Vortex's Mods Out"
        sure={count === 1 ? 'Take 1 File Out?' : `Take ${count} Files Out?`}
        onsure={onvortex}
      />
    </p>
  {/if}
  <!-- svelte-ignore a11y_interactive_supports_focus (its radio buttons have the focus; the arrows go among them) -->
  <div
    class="choices"
    role="radiogroup"
    aria-label="What to do with the files"
    onkeydown={(e) => choiceKeys(e, e.currentTarget, true)}
  >
    {#each HOW as h (h.id)}
      <button
        class="choice"
        type="button"
        role="radio"
        tabindex={how === h.id ? 0 : -1}
        aria-checked={how === h.id}
        onclick={() => (how = h.id)}
      >
        <span class={['monaco-checkbox radio', { checked: how === h.id }]}></span>
        <span class="choice-title">{h.label}</span>
        <span class="choice-description">{h.about}</span>
      </button>
    {/each}
  </div>
{/snippet}

<OnboardingCard
  label={check.phase === 'updated'
    ? `${name} was updated`
    : check.phase === 'unfit'
      ? unfitTitle
      : `Checking ${name}'s files`}
  closable={!busy}
  bind:card
  {onclose}
>
  <div class={['onboarding-a-signin game-check', { files: check.phase === 'result' && !clean }]}>
    <div class="onboarding-a-signin-brand">
      <span class="onboarding-a-signin-brand-icon">
        {#if check.phase === 'cleaning' || (check.phase === 'checking' && check.launch && read)}
          <span class="big codicon codicon-loading codicon-modifier-spin" aria-hidden="true"></span>
        {:else if check.phase === 'updated'}
          <span class="big codicon codicon-info" aria-hidden="true"></span>
        {:else if check.phase === 'checking'}
          <span class="big codicon codicon-verified" aria-hidden="true"></span>
        {:else if clean || check.phase === 'cleaned'}
          <span class="big codicon codicon-pass" aria-hidden="true"></span>
        {:else if check.phase === 'result' && !check.game.supported}
          <span class="big codicon codicon-info" aria-hidden="true"></span>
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
          {#if check.unfit}
            <p class="onboarding-a-signin-subtitle wrap">
              {onlyTaken ? "These aren't used:" : "These don't work with the new version:"}
            </p>
            {@render misfits(check.unfit)}
          {:else if check.update?.mods.length}
            <p class="onboarding-a-signin-subtitle wrap">
              These bring plugins written for one version of the game, so look for updates of them first:
            </p>
            <ul class="found" aria-label="Mods with plugins">
              {#each check.update.mods as mod (mod)}
                <li><span class="path">{mod}</span></li>
              {/each}
            </ul>
          {/if}
        {:else if check.phase === 'unfit' && check.unfit}
          <h2 class="onboarding-a-signin-title">{unfitTitle}</h2>
          <p class="onboarding-a-signin-subtitle wrap">
            {#if onlyTaken}
              The mods are fine, but another version of these files plays instead of theirs.
            {:else}
              What isn't made for your version of the game doesn't load, and what needs it may not work. Each mod's page
              on Nexus Mods often has a file for your version.
            {/if}
          </p>
          {@render misfits(check.unfit)}
          {#if !fixed}<p class="hint">If you play anyway, you aren't asked about these again.</p>{/if}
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
            {#if check.plain}
              Stroma looks for files in the game's folder that aren't from Steam, as they would load without your mods
              too.
            {:else}
              Stroma compares the game's folder with what Steam installed, so mods only ever go on top of the game as
              Steam has it.
            {/if}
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
          <p class="onboarding-a-signin-subtitle wrap">Taking out the files you picked...</p>
        {:else if check.phase === 'cleaned' && cleaned}
          <h2 class="onboarding-a-signin-title">
            {#if !cleaned.files && !cleaned.failed.length}
              Steam Is Restoring {name}'s Files
            {:else}
              {cleaned.how === 'delete' ? 'Deleted' : 'Moved'}
              {files(cleaned.files)}
              {cleaned.how === 'delete' ? 'from' : 'out of'}
              {name}'s Folder
            {/if}
          </h2>
          {#if cleaned.files && cleaned.how !== 'delete'}
            <p class="onboarding-a-signin-subtitle wrap">
              {#if cleaned.how === 'use'}
                {files(cleaned.used)} went into Game Output, where the game gets {cleaned.used === 1 ? 'it' : 'them'} from
                Stroma; its row in the mod list shows them. A copy of everything is in Found Files, at the bottom of the Explorer.
              {:else}
                {cleaned.files === 1 ? "It's" : "They're"} in Found Files, at the bottom of the Explorer. From there you can
                put {cleaned.files === 1 ? 'it' : 'them'} back or make a mod.
              {/if}
            </p>
          {/if}
          {#if cleaned.kept.length}
            <p class="onboarding-a-signin-subtitle wrap">
              Game Output had {files(cleaned.kept.length)} of the same name, which {cleaned.kept.length === 1
                ? 'stays'
                : 'stay'}; the one from the folder is in Found Files.
            </p>
          {/if}
          {#if cleaned.repairing}
            <p class="onboarding-a-signin-subtitle wrap">
              Steam is restoring the game's own files: check again once it has finished.
            </p>
          {/if}
          {#if cleaned.failed.length}
            <p class="onboarding-a-signin-subtitle wrap">
              {files(cleaned.failed.length)} couldn't be moved or deleted:
            </p>
            <ul class="found" aria-label="Files that couldn't be cleaned up">
              {#each cleaned.failed as [path, why] (path)}
                <li><span class="path" title={path}>{path}</span><span class="why" title={why}>{why}</span></li>
              {/each}
            </ul>
          {/if}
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
              .join(', ')}.
            {#if check.plain}
              What isn't from Steam or was changed loads without Stroma too. An anti-cheat can take it for a cheat, so {check
                .game.supported
                ? 'clean up'
                : 'take it out'} before you play online.
            {:else if check.game.supported}
              Mods already in the folder load beside the ones Stroma adds while the game runs. Two that change the same
              part of the game can conflict, crash it, or keep your mods from loading.
            {:else}
              Stroma doesn't support {name} yet: it can't start it with your mods. So it leaves the folder as it is, and what
              you play with now keeps working.
            {/if}
            {#if check.launch && !check.plain}You can play anyway, but clean up first if something doesn't work.{/if}
          </p>
          {#if check.plain && check.fresh?.length}
            <p class="onboarding-a-signin-subtitle wrap">
              {#if check.fresh.length < listed.length}
                New since you last played without mods: {namedFew(check.fresh)}.
              {/if}
              If you play anyway, you aren't asked about the same files again.
            </p>
          {/if}
          {#if check.launch && check.inTheWay}
            <p class="onboarding-a-signin-subtitle wrap">
              Stroma's own file goes where {check.inTheWay} is, so Play Anyway moves that one to Found Files.
            </p>
          {/if}
          {#if check.launch && check.report?.missing.length}
            <p class="onboarding-a-signin-subtitle wrap">With files missing, the game may not start.</p>
          {/if}
          {#if !check.game.supported}
            <!-- svelte-ignore a11y_no_noninteractive_tabindex (the keyboard scrolls it) -->
            <ul class="found" aria-label="Files found" tabindex="0">
              {#each listed.slice(0, LISTED) as { kind, path } (path)}
                <li><span class="path" title={path}>{path}</span><span class="why">{kind}</span></li>
              {/each}
              {#if listed.length > LISTED}
                <li><span class="why">and {listed.length - LISTED} more, which the log lists</span></li>
              {/if}
            </ul>
          {:else}
            {@render cleanUp()}
          {/if}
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
    {#if check.phase === 'updated' || check.phase === 'unfit'}
      <button class="onboarding-a-btn onboarding-a-btn-secondary" type="button" onclick={dismiss}>Not Now</button>
      <button class="onboarding-a-btn onboarding-a-btn-secondary" type="button" onclick={onvanilla}>
        Play Without Mods
      </button>
      <button class="onboarding-a-btn onboarding-a-btn-primary" type="button" disabled={fixing} onclick={onlaunch}>
        {check.unfit && !fixed ? 'Play Anyway' : 'Play'}
      </button>
    {:else if check.phase === 'checking'}
      {#if preparing || !(check.launch && read)}
        <button class="onboarding-a-btn onboarding-a-btn-secondary" type="button" onclick={oncancel}>Cancel</button>
      {/if}
    {:else if check.phase === 'cleaned'}
      <button class="onboarding-a-btn onboarding-a-btn-secondary" type="button" onclick={dismiss}>Close</button>
      {#if cleaned?.files && cleaned.how !== 'delete'}
        <button class="onboarding-a-btn onboarding-a-btn-secondary" type="button" onclick={onshowfound}>
          Show Found Files
        </button>
      {/if}
      <button class="onboarding-a-btn onboarding-a-btn-primary" type="button" onclick={oncheckagain}>
        Check Again
      </button>
    {:else if check.phase === 'result'}
      {#if clean}
        <button class="onboarding-a-btn onboarding-a-btn-primary" type="button" onclick={dismiss}>Continue</button>
      {:else}
        <button
          class={['onboarding-a-btn', check.game.supported ? 'onboarding-a-btn-secondary' : 'onboarding-a-btn-primary']}
          type="button"
          onclick={dismiss}
        >
          {check.game.supported ? 'Not Now' : 'Close'}
        </button>
        {#if check.launch}
          <button class="onboarding-a-btn onboarding-a-btn-secondary" type="button" onclick={onanyway}>
            Play Anyway
          </button>
        {/if}
        {#if check.game.supported && check.report}
          <SureButton
            class="onboarding-a-btn onboarding-a-btn-primary"
            disabled={!canClean}
            label="Clean Up"
            sure={sureLabel(check.report, picked, how)}
            about={[picked, how]}
            onsure={() => oncleanup(picked, how)}
          />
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
  /* The files found and what to do with them: wider, the icon smaller; the list gives way, then all of it scrolls. */
  .files {
    gap: 24px;
    grid-template-rows: minmax(0, 100%);
  }
  .files .onboarding-a-signin-brand-icon {
    width: 96px;
    height: 96px;
  }
  .files .big {
    font-size: 72px;
  }
  .files .onboarding-a-signin-content {
    max-width: 700px;
    max-height: 100%;
    overflow: auto;
  }
  .files .onboarding-a-signin-content-main {
    flex: 0 1 auto;
    min-height: 0;
    justify-content: flex-start;
    gap: 8px;
  }
  .files .onboarding-a-signin-subtitle {
    font-size: 13px;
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
  .why {
    flex: 0 1 auto;
    max-width: 50%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--fg-description);
  }
  /* (its reasons are read in full: under the mod's name, on as many lines as they take) */
  .misfits li {
    align-items: center;
    padding-block: 4px;
  }
  .told {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
  }
  .outcome {
    flex: 0 1 auto;
    max-width: 45%;
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .hint :global(.link),
  .misfits .link {
    color: var(--fg-link);
    text-align: left;
  }
  .hint :global(.link:hover),
  .misfits .link:hover {
    text-decoration: underline;
  }
  .says {
    color: var(--fg-description);
    overflow-wrap: anywhere;
  }
  .files :is(h2, p, .choices) {
    flex: none;
  }
  .hint {
    margin: 0;
  }
  .before {
    display: flex;
    gap: 8px;
    margin: 0;
    font-size: 13px;
  }
  .before .codicon {
    line-height: inherit;
    color: var(--warning);
  }
  .choices {
    padding: 0;
  }
  .choices .choice {
    padding: 3px 8px;
  }
  .choices .choice-description {
    font-size: 12px;
  }
</style>
