<script lang="ts">
  /*
   * The files the game-file check found, in its card (GameCheck.svelte), by folder: each with a tick for Clean Up, and
   * on the right what is up with it. A folder's tick is for all in it, the first row's for everything, as the checkbox
   * over VS Code's quick pick (`canPickMany`). Files Steam misses have no tick: there is nothing to move.
   *
   * One Tab stop: the arrow keys, Home and End move, Space ticks, Left and Right close and open a folder.
   */
  import { plural } from '#lib/format.ts';
  import { rove } from '#lib/keys.ts';
  import type { VanillaReport } from '#lib/types.ts';

  let {
    report,
    ticked = $bindable(),
    keepsaves = false,
  }: {
    report: VanillaReport;
    /** The paths ticked. */
    ticked: string[];
    /** What looks like a save can't be ticked (Clean Up deletes). */
    keepsaves?: boolean;
  } = $props();

  interface Found {
    path: string;
    name: string;
    /** What is up with it. */
    about: string;
    missing: boolean;
    save: boolean;
  }
  /** More files than this: their folders start closed. */
  const MANY = 200;

  const folders = $derived.by(() => {
    const [vortex, idle, saves] = [new Set(report.vortex), new Set(report.idle), new Set(report.saves)];
    const all = new Map<string, Found[]>();
    const add = (path: string, kind: string, missing = false) => {
      const at = path.lastIndexOf('\\');
      const about = vortex.has(path)
        ? 'from Vortex'
        : saves.has(path)
          ? 'looks like a save'
          : idle.has(path)
            ? 'log or settings'
            : kind;
      const list = all.get(path.slice(0, Math.max(at, 0))) ?? [];
      list.push({ path, name: path.slice(at + 1), about, missing, save: saves.has(path) });
      all.set(path.slice(0, Math.max(at, 0)), list);
    };
    for (const path of report.extra) add(path, 'not from Steam');
    for (const path of report.changed) add(path, 'changed');
    for (const path of report.missing) add(path, 'missing', true);
    return [...all].sort(([a], [b]) => a.localeCompare(b)).map(([dir, files]) => ({ dir, files }));
  });
  const total = $derived(report.extra.length + report.changed.length + report.missing.length);
  /** The folders turned the other way than they start. */
  let turned = $state<string[]>([]);
  const isOpen = (dir: string) => turned.includes(dir) !== total <= MANY;

  const on = $derived(new Set(ticked));
  const can = (f: Found) => !f.missing && !(keepsaves && f.save);
  const isOn = (f: Found) => can(f) && on.has(f.path);
  const everything = $derived(folders.flatMap((f) => f.files));
  /** All, some or none of `files` ticked. */
  function ticks(files: Found[]): 'true' | 'false' | 'mixed' {
    const some = files.filter(can);
    const n = some.filter(isOn).length;
    return n === 0 ? 'false' : n === some.length ? 'true' : 'mixed';
  }
  function tick(files: Found[]) {
    const paths = new Set(files.filter(can).map((f) => f.path));
    const add = ticks(files) !== 'true';
    ticked = [...ticked.filter((p) => !paths.has(p)), ...(add ? paths : [])];
  }
  const turn = (dir: string) => (turned = turned.includes(dir) ? turned.filter((d) => d !== dir) : [...turned, dir]);

  /** The row with the Tab stop. */
  let active = $state('all');
  function onkeydown(e: KeyboardEvent & { currentTarget: HTMLElement }) {
    const row = (e.target as HTMLElement).closest<HTMLElement>('[role="checkbox"]');
    const dir = row?.dataset.dir;
    if (dir !== undefined && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) {
      e.preventDefault();
      if (isOpen(dir) !== (e.key === 'ArrowRight')) turn(dir);
    } else rove(e, e.currentTarget, '[role="checkbox"]', { orientation: 'vertical', wrap: false });
  }
</script>

{#snippet box(checked: 'true' | 'false' | 'mixed', off = false)}
  <span class={['monaco-checkbox', { checked: checked !== 'false', locked: off }]}>
    {#if checked !== 'false'}
      <span class={['codicon', checked === 'mixed' ? 'codicon-dash' : 'codicon-check']}></span>
    {/if}
  </span>
{/snippet}

<!-- svelte-ignore a11y_no_static_element_interactions, a11y_no_noninteractive_element_interactions (its rows have the focus) -->
<div class="found" role="group" aria-label="Files found" {onkeydown}>
  <button
    class="row all"
    type="button"
    role="checkbox"
    aria-checked={ticks(everything)}
    tabindex={active === 'all' ? 0 : -1}
    onfocus={() => (active = 'all')}
    onclick={() => tick(everything)}
  >
    {@render box(ticks(everything))}
    <span class="path">{everything.filter(isOn).length} of {plural(everything.filter(can).length, 'file')} ticked</span>
  </button>
  {#each folders as { dir, files } (dir)}
    {const open = $derived(isOpen(dir))}
    <div class="folder">
      <button
        class="twistie codicon {open ? 'codicon-chevron-down' : 'codicon-chevron-right'}"
        type="button"
        tabindex="-1"
        aria-label={open ? 'Collapse' : 'Expand'}
        onclick={() => turn(dir)}
      ></button>
      <button
        class="row"
        type="button"
        role="checkbox"
        aria-checked={ticks(files)}
        aria-disabled={!files.some(can)}
        tabindex={active === `d:${dir}` ? 0 : -1}
        data-dir={dir}
        onfocus={() => (active = `d:${dir}`)}
        onclick={() => tick(files)}
      >
        {@render box(ticks(files), !files.some(can))}
        <span class="path" title={dir}>{dir || "The game's folder"}</span>
        <span class="about">{files.length}</span>
      </button>
    </div>
    {#if open}
      {#each files as f (f.path)}
        <button
          class="row file"
          type="button"
          role="checkbox"
          aria-checked={isOn(f)}
          aria-disabled={!can(f)}
          tabindex={active === f.path ? 0 : -1}
          onfocus={() => (active = f.path)}
          onclick={() => tick([f])}
        >
          {#if f.missing}<span class="none"></span>{:else}{@render box(isOn(f) ? 'true' : 'false', !can(f))}{/if}
          <span class="path" title={f.path}>{f.name}</span>
          <span class="about">{f.about}</span>
        </button>
      {/each}
    {/if}
  {/each}
</div>

<style>
  .found {
    --checkbox-size: 15px;
    --checkbox-tick: 13px;
    flex: 0 1 auto;
    min-height: 76px;
    max-height: 168px;
    padding: 4px 0;
    overflow: auto;
    border: 1px solid var(--widget-border);
    border-radius: 6px;
    font-size: 12px;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: 1;
    min-width: 0;
    width: 100%;
    height: 22px;
    padding: 0 10px 0 4px;
    text-align: left;
    color: inherit;
    background: none;
    border: 0;
    cursor: pointer;
  }
  .row.all {
    padding-left: 24px;
  }
  .row.file {
    padding-left: 46px;
  }
  .row[aria-disabled='true'] {
    cursor: default;
  }
  .row:hover {
    background: var(--list-hover);
  }
  .row:focus-visible {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }
  .folder {
    display: flex;
    align-items: center;
  }
  .twistie {
    flex: none;
    width: 20px;
    height: 22px;
    padding: 0 0 0 4px;
    color: inherit;
    background: none;
    border: 0;
    cursor: pointer;
  }
  .none {
    flex: none;
    width: 15px;
  }
  .path {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .about {
    flex: none;
    color: var(--fg-description);
  }
</style>
