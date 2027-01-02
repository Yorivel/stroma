<script lang="ts">
  /*
   * The tab "ReShade" of the page of the mod that holds it (#80; lib/workbench/reshade.svelte.ts): the profile's presets and
   * those its mods bring, what they still need, and the few choices there are. Presets are picked as VS Code's themes are:
   * the one in use is marked, Enter or a double click uses another. Files dropped anywhere on it are added.
   */
  import LoadState from './LoadState.svelte';
  import RenameBox from './RenameBox.svelte';
  import Tree from './Tree.svelte';
  import { tick as drawn, untrack } from 'svelte';
  import { takesDrops, type DropPlace } from '#lib/drag.svelte.ts';
  import { hover } from '#lib/hover.ts';
  import { plural } from '#lib/format.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import type { TreeRow } from '#lib/tree.ts';
  import type { MenuEntry, ReShadePreset } from '#lib/types.ts';
  import { inGameInWords, keyInWords, missingOf, type ReShade } from '#lib/workbench/reshade.svelte.ts';

  let {
    reshade,
    running,
    profile,
    onmod,
    oncheck,
  }: {
    reshade: ReShade;
    /** The game runs: ReShade has its settings open, and writes them as the game ends. */
    running: boolean;
    /** The profile whose presets they are. */
    profile: string;
    /** Shows a mod. */
    onmod: (name: string) => void;
    /** Checks the game's own files. */
    oncheck: () => void;
  } = $props();

  interface PresetRow extends TreeRow {
    preset: ReShadePreset;
  }

  const view = $derived(reshade.view.state === 'there' ? reshade.view.value : null);
  const presets = $derived(view?.presets ?? []);
  const rows = $derived(
    presets.map((preset): PresetRow => {
      const { from, missing } = preset;
      return {
        key: preset.path,
        depth: 0,
        label: preset.name,
        icon: preset.used ? 'check' : 'symbol-color',
        tag: preset.used ? 'In use' : undefined,
        description: from ? (preset.newer ? `${from} has a newer one` : from) : undefined,
        title: preset.path,
        foldable: false,
        mark: missing.length
          ? { letter: '!', kind: 'warning', title: `Needs ${plural(missing.length, 'effect')}: ${missing.join(', ')}` }
          : undefined,
        action: preset.used || running ? undefined : { text: true, label: 'Use' },
        preset,
      };
    }),
  );
  /** What the presets need and can be got; what none of the collections has is only said at their rows. */
  const canGet = (effect: string) => !reshade.nowhere.has(effect.toLowerCase());
  const needing = $derived(presets.filter((p) => p.missing.some(canGet)));
  const missing = $derived(missingOf(needing).filter(canGet));
  const key = $derived(view && keyInWords(view.key));
  const build = $derived(view?.installed?.build ?? 'standard');

  // --- A preset's name typed in place
  let naming = $state.raw<ReShadePreset | null>(null);
  let typed = $state('');
  let tree = $state<{ focus: (key?: string) => void }>();
  function rename(preset: ReShadePreset) {
    typed = preset.name;
    naming = preset;
  }
  function named(keep: boolean) {
    const preset = naming;
    const name = typed.trim();
    const good = keep && preset && name !== preset.name && !reshade.nameWrong(preset, name);
    naming = null;
    tree?.focus();
    if (good) void reshade.rename(preset, name);
  }
  // (what was added, renamed or picked is selected once it is there)
  $effect(() => {
    const { landed } = reshade;
    if (!landed || !rows.some((r) => r.key === landed)) return;
    untrack(() => (reshade.landed = null));
    void drawn().then(() => tree?.focus(landed));
  });

  function menu({ preset }: PresetRow, selected: PresetRow[]): MenuEntry[] {
    const all = selected.map((r) => r.preset);
    const own = all.filter((p) => p.own);
    const several = all.length > 1;
    const needs = missingOf(all).some(canGet);
    const remove = {
      label: several ? `Delete ${plural(own.length, 'Preset')}` : 'Delete',
      keybinding: 'Delete',
      disabled: running || !own.length,
      run: () => void reshade.delete(own),
    };
    const effects = needs ? [{ label: 'Get Missing Effects', run: () => void reshade.getMissing(all) }] : [];
    if (several) return [...effects, ...(effects.length ? ['separator' as const] : []), remove];
    const { from } = preset;
    return [
      { label: 'Use', keybinding: 'Enter', disabled: running || preset.used, run: () => void reshade.use(preset) },
      ...(preset.newer
        ? [{ label: "Take the Mod's Newer One...", disabled: running, run: () => void reshade.takeNewer(preset) }]
        : []),
      ...effects,
      'separator',
      ...(from ? [{ label: `Show '${from}'`, run: () => onmod(from) }] : []),
      { label: 'Reveal in File Explorer', keybinding: 'Shift+Alt+R', run: () => void reshade.reveal(preset) },
      'separator',
      { label: 'Rename...', keybinding: 'F2', disabled: running || !preset.own, run: () => rename(preset) },
      remove,
    ];
  }

  function onkey(e: KeyboardEvent, { preset }: PresetRow, selected: PresetRow[]): boolean {
    if (e.shiftKey && e.altKey && e.key.toLowerCase() === 'r') void reshade.reveal(preset);
    else if (e.ctrlKey || e.altKey || e.shiftKey) return false;
    else if (e.key === 'F2' && preset.own && !running) rename(preset);
    else if (e.key === 'Delete' && !running) void reshade.delete(selected.map((r) => r.preset));
    else return false;
    return true;
  }

  const drops: DropPlace = {
    over(dragged) {
      if (!view || dragged.kind !== 'mods' || !dragged.files) return null;
      return running
        ? { accept: false, says: 'The game is running' }
        : { accept: true, says: `Add to the presets of '${profile}'` };
    },
    drop: (dragged) => dragged.kind === 'mods' && dragged.files && void reshade.add(dragged.files),
  };
</script>

{#snippet box()}
  <RenameBox
    bind:value={typed}
    label="Type the new name."
    problem={naming && reshade.nameWrong(naming, typed)}
    onend={named}
  />
{/snippet}

{#snippet tick(label: string, about: string, on: boolean, turn: (on: boolean) => void)}
  <button
    class="tick"
    role="checkbox"
    aria-checked={on}
    disabled={running}
    {@attach hover({ text: about })}
    onclick={() => turn(!on)}
  >
    <span class="monaco-checkbox" aria-hidden="true">
      <span class={['codicon codicon-check', { unchecked: !on }]}></span>
    </span>
    {label}
  </button>
{/snippet}

<div class="reshade" {@attach scrollbar()} {@attach takesDrops(drops)}>
  <LoadState of={reshade.view} what="ReShade's settings" />
  {#if view}
    {#each view.others as name (name)}
      <p class="note">
        <span class="codicon codicon-warning" aria-hidden="true"></span>
        <span>
          <button class="link" onclick={() => onmod(name)}>{name}</button> has a ReShade too. Turn it off, or two may run
          at once.
        </span>
      </p>
    {/each}
    {#if view.inGame}
      <p class="note">
        <span class="codicon codicon-warning" aria-hidden="true"></span>
        <span>
          {inGameInWords(view.inGame)}
          <button class="link" onclick={oncheck}>Check Game Files</button> lets you take it out.
        </span>
      </p>
    {/if}
    {#if view.needsAddon && build === 'standard'}
      <p class="note">
        <span class="codicon codicon-warning" aria-hidden="true"></span>
        Mods you have on bring add-ons for ReShade. Turn on 'Load add-ons' to use them.
      </p>
    {/if}
    <p class="about">
      {running
        ? 'The game is running: change ReShade in the game itself.'
        : key
          ? `In the game, ${key} opens ReShade. What you change there is kept in this profile.`
          : 'What you change in ReShade in the game is kept in this profile.'}
    </p>
    <div class="choices-line">
      {@render tick(
        'Load add-ons',
        "Takes ReShade's other build, which loads the add-ons some mods bring. Not for online games: an anti-cheat may ban for it",
        build === 'addon',
        (on) => void reshade.setBuild(on ? 'addon' : 'standard'),
      )}
      {@render tick(
        "Hide the banner at the game's start",
        'Warnings of ReShade still show',
        !!view.installed?.bannerHidden,
        (on) => void reshade.hideBanner(on),
      )}
    </div>
    <div class="head">
      <h2>Presets</h2>
      <button class="label" disabled={running} onclick={() => void reshade.add()}>Add Preset...</button>
      <button class="label" onclick={() => void reshade.pickEffects()}>Get Effects...</button>
    </div>
    {#if missing.length}
      <p class="note" role="status">
        <span class="codicon codicon-warning" aria-hidden="true"></span>
        <span>
          {needing.length === 1 ? `'${needing[0].name}' needs` : `${needing.length} presets need`}
          {plural(missing.length, 'effect')} you don't have.
          <button class="link" onclick={() => void reshade.getMissing(needing)}>Get Missing Effects</button>
        </span>
      </p>
    {/if}
    {#if rows.length}
      <div class="list">
        <Tree
          bind:this={tree}
          {rows}
          folded={{}}
          onfold={() => {}}
          label="Presets"
          multiple
          {menu}
          onopen={({ preset }) => !running && void reshade.use(preset)}
          {onkey}
          onaction={({ preset }) => void reshade.use(preset)}
          edit={naming && { key: naming.path, box }}
        />
      </div>
    {:else}
      <p class="about">No presets yet. Make one in the game, install a mod that has one, or drop its file here.</p>
    {/if}
  {/if}
</div>

<style>
  .reshade {
    flex: 1 1 auto;
    min-height: 200px;
    height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden auto;
    padding: 12px 12px 0;
  }
  p {
    flex: none;
    margin: 0 8px 10px;
    line-height: 20px;
    overflow-wrap: anywhere;
  }
  .about {
    color: var(--fg-description);
  }
  .note {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }
  .note .codicon {
    flex: none;
    align-self: flex-start;
    line-height: 20px;
    color: var(--warning);
  }
  .link {
    padding: 0;
    font: inherit;
  }
  .choices-line,
  .head {
    flex: none;
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px 20px;
    margin: 0 8px 10px;
  }
  .tick {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0;
    font: inherit;
    color: inherit;
  }
  .tick:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .unchecked {
    visibility: hidden;
  }
  .head {
    margin: 8px 8px 6px;
    gap: 0;
  }
  h2 {
    margin: 0 12px 0 0;
    font-size: 13px;
    font-weight: 600;
  }
  .list {
    flex: 1 1 auto;
    min-height: 132px;
    display: flex;
    flex-direction: column;
  }
</style>
