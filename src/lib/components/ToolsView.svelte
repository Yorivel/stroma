<script lang="ts">
  /**
   * The Tools view's list (#65): the game first, always, then the game's tools (core: library/tools.rs), on the shared
   * tree (Tree.svelte) as VS Code's views list things. Each row runs on Enter, a double click or its ▷ (shown on hover,
   * as an inline action); its right-click menu has the rest. A tool's name is typed in its row (F2), the rows drag to
   * reorder, Delete removes one. Which tool the title's ▷ runs is chosen there (ToolStart) or by a click on a row.
   */
  import LoadState from './LoadState.svelte';
  import Welcome from './Welcome.svelte';
  import { type Loaded } from '#lib/loaded.ts';
  import RenameBox from '#lib/components/RenameBox.svelte';
  import Tree from '#lib/components/Tree.svelte';
  import { nameProblem } from '#lib/format.ts';
  import type { TreeRow } from '#lib/tree.ts';
  import type { MenuEntry, Tool } from '#lib/types.ts';

  let {
    game,
    read,
    gameExe,
    tools,
    missing,
    made,
    madeEntry,
    outdated,
    chosen = $bindable(-1),
    canRun,
    onrun,
    onchange,
    onprogram,
    onarguments,
    onstartin,
    onoutput,
    showEntries,
    onreveal,
    emptyActions,
  }: {
    /** The game's name (its row's label). */
    game: string;
    /** How the reading of them stands. */
    read: Loaded<unknown>;
    /** The game's own program, as the tools file writes one; null: no plugin knows it. */
    gameExe: string | null;
    tools: Tool[];
    /** The names of those whose program isn't there. */
    missing: string[];
    /** The names of those with a finished mod in their own folder, not among the mods yet. */
    made: string[];
    /** What puts it there. */
    madeEntry: (tool: string) => { label: string; run: () => void };
    /** The places of those whose work may be outdated, each with why. */
    outdated: Map<number, string>;
    /** The tool the title's ▷ runs: -1 the game, else its index. */
    chosen?: number;
    /** Why the row can't run now (the game runs, ...), else null. */
    canRun: (index: number) => string | null;
    /** Run the game (-1) or tool `index`. */
    onrun: (index: number) => void;
    /** The tools as they are now (renamed, reordered, toggled, removed): to be saved. */
    onchange: (tools: Tool[]) => void;
    /** Change tool `index`'s program, arguments, start folder (each asks). */
    onprogram: (index: number) => void;
    onarguments: (index: number) => void;
    onstartin: (index: number) => void;
    /** Choose the mod tool `index` writes into (asks). */
    onoutput: (index: number) => void;
    /** The menu entries that show a mod (a tool's output mod), which they name. */
    showEntries: (name: string) => MenuEntry[];
    /** Show the program of the game (-1) or tool `index` in File Explorer. */
    onreveal: (index: number) => void;
    /** What the view offers while there are no tools. */
    emptyActions: MenuEntry[];
  } = $props();

  interface ToolRow extends TreeRow {
    /** -1: the game. */
    index: number;
  }

  let tree = $state<Tree<ToolRow>>();
  /** The tool whose name is typed (its index), and the text so far. */
  let renaming = $state<number | null>(null);
  let typed = $state('');

  const rows = $derived<ToolRow[]>([
    {
      key: 'game',
      index: -1,
      depth: 0,
      foldable: false,
      label: game,
      icon: 'game',
      description: gameExe ?? (read.state === 'there' ? 'Stroma has no plugin for it yet' : ''),
      title: `${game} (the game itself: Launch)`,
      action: { icon: 'play', label: `Launch ${game}` },
    },
    ...tools.map((t, index): ToolRow => ({
      key: `t:${index}`,
      index,
      depth: 0,
      foldable: false,
      label: t.name,
      icon: 'tools',
      description: t.exe,
      aside: t.seesMods ? undefined : 'Without Mods',
      dim: missing.includes(t.name),
      mark: markOf(t.name, index),
      title: `${missing.includes(t.name) ? "Its program isn't there: " : ''}${t.exe}${t.arguments ? ` ${t.arguments}` : ''}${t.seesMods ? ` (writes to ${t.output || 'Game Output'})` : ' (runs without the mods)'}`,
      action: { icon: 'play', label: `Run ${t.name}` },
    })),
  ]);

  function markOf(name: string, index: number): TreeRow['mark'] {
    const title = missing.includes(name) ? "Its program isn't there." : outdated.get(index);
    return title ? { letter: '!', kind: 'warning', title } : undefined;
  }

  export function focus() {
    tree?.focus();
  }

  /** Shows tool `index`: its row active, with the keyboard. */
  export function reveal(index: number) {
    tree?.focus(`t:${index}`);
  }

  /** Starts typing tool `index`'s name in its row (F2, Rename). */
  export function rename(index: number) {
    typed = tools[index]?.name ?? '';
    renaming = index;
  }

  /** What is wrong with the name typed (none empty, none twice; not a folder's name). */
  const problem = $derived(
    renaming === null
      ? null
      : nameProblem(
          'tool',
          typed,
          tools.filter((_, i) => i !== renaming).map((t) => t.name),
          false,
        ),
  );

  function finishRename(keep: boolean) {
    const index = renaming;
    renaming = null;
    tree?.focus();
    if (index === null || !keep || problem) return;
    const name = typed.trim();
    if (name !== tools[index].name) onchange(tools.map((t, i) => (i === index ? { ...t, name } : t)));
  }

  const without = (index: number) => tools.filter((_, i) => i !== index);
  const moved = (index: number, to: number) => {
    const next = without(index);
    next.splice(to, 0, tools[index]);
    return next;
  };

  /** Moves a tool, the active row going with it. */
  function move(index: number, to: number) {
    onchange(moved(index, to));
    tree?.focus(`t:${to}`);
  }

  function menu(row: ToolRow): MenuEntry[] {
    const i = row.index;
    const cannot = canRun(i);
    const run: MenuEntry = {
      label: i < 0 ? 'Launch' : 'Run',
      keybinding: 'Enter',
      disabled: !!cannot,
      run: () => onrun(i),
    };
    if (i < 0)
      return [run, 'separator', { label: 'Reveal in File Explorer', disabled: !gameExe, run: () => onreveal(i) }];
    const t = tools[i];
    const finished = made.includes(t.name) ? madeEntry(t.name) : null;
    return [
      run,
      ...(finished ? [{ ...finished, label: `${finished.label} from What It Made`, disabled: !!cannot }] : []),
      'separator',
      {
        label: 'Sees the Mods',
        checked: t.seesMods,
        run: () => onchange(tools.map((x, n) => (n === i ? { ...x, seesMods: !x.seesMods } : x))),
      },
      'separator',
      { label: 'Change Program...', run: () => onprogram(i) },
      { label: 'Edit Arguments...', run: () => onarguments(i) },
      { label: 'Change Start Folder...', run: () => onstartin(i) },
      { label: 'Choose Output Mod...', disabled: !t.seesMods, run: () => onoutput(i) },
      ...(t.output ? showEntries(t.output) : []),
      'separator',
      { label: 'Move Up', keybinding: 'Alt+UpArrow', disabled: i === 0, run: () => move(i, i - 1) },
      {
        label: 'Move Down',
        keybinding: 'Alt+DownArrow',
        disabled: i === tools.length - 1,
        run: () => move(i, i + 1),
      },
      'separator',
      { label: 'Reveal in File Explorer', run: () => onreveal(i) },
      { label: 'Rename...', keybinding: 'F2', run: () => rename(i) },
      { label: 'Remove', keybinding: 'Del', run: () => onchange(without(i)) },
    ];
  }

  function key(e: KeyboardEvent, row: ToolRow): boolean {
    if (row.index < 0) return false;
    const by = e.altKey && !e.ctrlKey && !e.shiftKey && { ArrowUp: -1, ArrowDown: 1 }[e.key];
    if (by) {
      const to = row.index + by;
      if (to >= 0 && to < tools.length) move(row.index, to);
    } else if (e.key === 'F2') rename(row.index);
    else if (e.key === 'Delete') onchange(without(row.index));
    else return false;
    return true;
  }
</script>

<!-- (with no tools yet the list is only as tall as the game's row, the hint right under it) -->
<div class={['tools', { empty: !tools.length }]}>
  <Tree
    bind:this={tree}
    {rows}
    folded={{}}
    onfold={() => {}}
    label="Tools"
    {menu}
    onopen={(row) => !canRun(row.index) && onrun(row.index)}
    onpick={(row) => (chosen = row.index)}
    onaction={(row) => !canRun(row.index) && onrun(row.index)}
    onkey={key}
    drop={{
      moves: (row) => row.index >= 0,
      land(row, over, lower) {
        // (the game's own row stays the first)
        const to = !over ? tools.length : Math.max(0, over.index + Number(lower));
        if (to === row.index || to === row.index + 1) return null;
        return to < tools.length ? { key: `t:${to}`, edge: 'before' } : { key: `t:${to - 1}`, edge: 'after' };
      },
      put(row, { key, edge }) {
        const to = rows.find((r) => r.key === key)!.index + Number(edge === 'after');
        move(row.index, to > row.index ? to - 1 : to);
      },
    }}
    edit={renaming === null ? null : { key: `t:${renaming}`, box: nameBox }}
  />
  {#if read.state !== 'there'}
    <LoadState of={read} what="the tools" />
  {:else if !tools.length}
    <Welcome actions={emptyActions}>
      Add the programs you run for {game} (save editors, mod tools, configurators). Each runs from here, seeing the game's
      folder with the mods as the game does.
    </Welcome>
  {/if}
</div>

{#snippet nameBox()}
  <RenameBox bind:value={typed} label="Type tool name." {problem} onend={finishRename} />
{/snippet}

<style>
  .tools {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .empty > :global(.scroll) {
    flex: none;
  }
</style>
