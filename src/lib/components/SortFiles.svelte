<script lang="ts">
  /*
   * Sorting a mod's files by hand (#55), when the game would get nothing from an archive as Stroma found it, or as the
   * user asks ("Fix Files..." on a mod, "Choose Files..." on a download). VS Code's dialog (Dialog.svelte) with the
   * archive's whole tree (sortfiles.ts): "Use as Game Folder" makes a folder's contents the mod's, the tick boxes leave
   * files out, dragging puts them into another folder, and archives in it can be unpacked. Each change is laid out by
   * the core at once (one at a time, the last one last) and the line under the tree says what the game gets. With
   * nothing to get, the button is Install Anyway: the mod is marked then, and launches leave it out. An archive with a
   * program and nothing for the game is offered as a tool first: its files stay out of the game.
   */
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import Dialog from '#lib/components/Dialog.svelte';
  import RenameBox from '#lib/components/RenameBox.svelte';
  import Tree from '#lib/components/Tree.svelte';
  import { nameProblem, plural } from '#lib/format.ts';
  import * as sort from '#lib/sortfiles.ts';
  import type { SortRow, Sorting } from '#lib/sortfiles.ts';
  import { baseName } from '#lib/tree.ts';
  import type { FileView, Layout, Look, MenuEntry, PartsView, PendingInstall } from '#lib/types.ts';

  let {
    game,
    pending,
    asked,
    onanswer,
  }: {
    game: string;
    pending: PendingInstall;
    /** The user asked for it (else Stroma couldn't place the files). */
    asked: boolean;
    /** Laid out as it is to be installed, with the parts it has then; null: cancelled. */
    onanswer: (laid: { parts: PartsView | null; tool?: boolean } | null) => void;
  } = $props();

  // (the window is for this one archive: what it starts with doesn't change)
  // svelte-ignore state_referenced_locally
  const { id, title, archive, replaces, program } = pending;
  // svelte-ignore state_referenced_locally
  const start = pending.sort!;
  const full = (l: Partial<Layout>): Layout => ({ root: '', without: [], moved: [], ...l });
  const name = baseName(archive);
  let sorting = $state.raw<Sorting>(sort.sortingOf(name, start.files, full(start.layout)));
  let folded = $state<Record<string, boolean>>({});
  const rows = $derived(sort.sortRows(sorting, folded));

  // --- What the game gets
  let look = $state<Look>(start.look);
  let failed = $state('');
  // svelte-ignore state_referenced_locally
  let parts = $state.raw<PartsView | null>(pending.parts);
  /** The layout the core has, and the work that gives it the next one. */
  let laid = JSON.stringify(full(start.layout));
  let laying: Promise<void> | null = null;
  async function lay() {
    for (;;) {
      const layout = sort.layoutOf(sorting);
      const now = JSON.stringify(layout);
      if (now === laid) return;
      try {
        const got = await invoke<{ look: Look; parts: PartsView | null }>('lay_out_install', { game, id, layout });
        ({ look, parts } = got);
        failed = '';
      } catch (e) {
        failed = String(e);
      }
      laid = now;
    }
  }
  function change(next: Sorting) {
    sorting = next;
    laying ??= lay().finally(() => (laying = null));
  }
  const good = $derived(!failed && !look.trouble);
  let tree = $state<{ focus: () => void }>();
  // (its first button is Install Anyway when the game can't use the files: Enter shouldn't do that at once)
  onMount(() => {
    if (!good && !program) tree?.focus();
  });
  const found = $derived(
    `Looks right: the game gets ${plural(look.used, 'file')} (${look.some.join(', ')}${
      look.used > look.some.length ? ', ...' : ''
    }).`,
  );
  const wrong = $derived(
    failed ||
      (look.trouble?.kind === 'empty'
        ? 'There are no files left to install.'
        : look.trouble?.kind === 'misplaced' || look.trouble?.kind === 'useless'
          ? "The game wouldn't use any of these files where they are now."
          : look.trouble?.why),
  );

  // svelte-ignore state_referenced_locally
  const heading =
    start.look.trouble && program
      ? `${title} looks like a tool`
      : start.look.trouble && !asked
        ? `Stroma can't tell how to install ${title}`
        : `Choose the files of ${title}`;
  const why = start.look.trouble;
  const help = program
    ? 'It has a program, and nothing the game would use. Installed as a tool it runs from its own folder, and its program is in the Tools view. If it is a mod, pick the folder whose contents belong in the game.'
    : why && why.kind !== 'misplaced' && why.kind !== 'archive'
      ? 'You can install it anyway: launches leave it out until its files are fixed.'
      : "Pick the folder whose contents belong in the game's folder, and untick what you don't want. Files can be dragged into other folders.";

  async function answer(yes: boolean, tool = false) {
    if (!yes) return onanswer(null);
    await laying;
    onanswer({ parts: tool ? null : parts, tool });
  }

  // --- The tree
  let problem = $state('');
  async function unpack(path: string) {
    try {
      const files = await invoke<FileView[]>('unpack_in_install', { id, path });
      problem = '';
      change(sort.sortingOf(name, files, sort.layoutOf(sorting)));
    } catch (e) {
      problem = String(e);
    }
  }
  function act(row: SortRow) {
    if (row.item.dir) change(sort.setRoot(sorting, row.key));
    else void unpack(row.key);
  }

  /** The folder made last, while its name is typed. */
  let naming = $state<{ id: string; parent: string } | null>(null);
  let typed = $state('');
  const nameWrong = $derived(
    naming &&
      nameProblem(
        'folder',
        typed,
        sort.namesIn(sorting, naming.parent).filter((n) => n !== ''),
      ),
  );
  function newFolder(parent: string) {
    const made = sort.makeFolder(sorting, parent, '');
    sorting = made.sorting;
    folded = { ...folded, [parent]: false };
    typed = '';
    naming = { id: made.id, parent };
  }
  function named(keep: boolean) {
    if (!naming) return;
    const items = new Map(sorting.items);
    if (keep && !nameWrong) items.set(naming.id, { ...items.get(naming.id)!, name: typed.trim() });
    else items.delete(naming.id);
    naming = null;
    change({ ...sorting, items });
  }

  function menu(row: SortRow, selected: SortRow[]): MenuEntry[] {
    const { item, action } = row;
    const one = selected.length === 1;
    const inMod = selected.filter((r) => r.check !== 'none');
    const all = inMod.every((r) => r.check === 'on');
    return [
      ...(action && one ? [{ label: action.label, run: () => act(row) }] : []),
      ...(inMod.length ? [{ label: all ? 'Leave Out' : 'Include', run: () => toggle(selected) }] : []),
      ...(item.dir && one ? [{ label: 'New Folder...', run: () => newFolder(row.key) }] : []),
    ];
  }
  function toggle(rows: SortRow[]) {
    const keys = rows.filter((r) => r.check !== 'none').map((r) => r.key);
    if (keys.length) change(sort.toggle(sorting, keys));
  }
  const keysOf = (all: SortRow[]) => all.map((r) => r.key);
</script>

{#snippet box()}
  <RenameBox bind:value={typed} label="Type folder name." problem={nameWrong} onend={named} />
{/snippet}

<Dialog
  title={heading}
  width={640}
  buttons={[
    ...(program && !good
      ? [{ label: `${replaces ? 'Save' : 'Install'} as Tool`, run: () => void answer(true, true) }]
      : []),
    {
      label: `${replaces ? 'Save' : 'Install'}${good ? '' : ' Anyway'}`,
      secondary: !good,
      run: () => void answer(true),
    },
  ]}
  oncancel={() => void answer(false)}
>
  {#snippet icon()}
    <span class="codicon {program ? 'codicon-tools' : why && !asked ? 'codicon-warning warning' : 'codicon-package'}"
    ></span>
  {/snippet}
  <div class="dialog-message-detail">{why && !program ? `${why.why} ` : ''}{help}</div>
  <div class="tree">
    <Tree
      bind:this={tree}
      {rows}
      {folded}
      onfold={(f) => (folded = f)}
      label="The files of {title}"
      {menu}
      onopen={(row) => row.action && act(row)}
      onaction={act}
      multiple
      oncheck={(_, all) => toggle(all)}
      drop={{
        // (a file stands for the folder it is in: explorerViewer.ts, TreeDragOverBubble.Up)
        land(_, over, __, all) {
          const folder = over && (over.item.dir ? over.key : over.item.parent);
          return folder !== null && sort.move(sorting, keysOf(all), folder) ? { key: folder, edge: 'into' } : null;
        },
        put: (_, { key }, all) => change(sort.move(sorting, keysOf(all), key) ?? sorting),
      }}
      edit={naming && { key: naming.id, box }}
    />
  </div>
  <div class="state" role="status">
    <span class="codicon {good && !problem ? 'codicon-check' : 'codicon-warning'}"></span>
    <span>{problem || (good ? found : wrong)}</span>
  </div>
</Dialog>

<style>
  .codicon.warning,
  .state .codicon-warning {
    color: var(--warning);
  }
  .tree {
    display: flex;
    flex-shrink: 0;
    flex-direction: column;
    height: 270px;
    margin-top: 12px;
    overflow: hidden;
    user-select: none;
    border: 1px solid var(--widget-border);
    border-radius: var(--radius-m);
    background: var(--editor-bg);
  }
  .state {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    min-height: 40px;
    margin-top: 10px;
    line-height: 20px;
  }
  .state .codicon {
    line-height: 20px;
  }
  .state .codicon-check {
    color: var(--debug-start);
  }
</style>
