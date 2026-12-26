<script lang="ts">
  /*
   * The rule window (#89): "Alpha always wins over Gamma", for all files both have, a folder or a single file. The same from
   * the Conflicts view and the mod list's menu, for a new rule and one that is there. VS Code's dialog (Dialog.svelte)
   * with its select boxes; under them the files that would come from another mod with it, read by the core at each
   * change (rule_files.rs), so nothing is saved that wasn't seen.
   */
  import Dialog from '#lib/components/Dialog.svelte';
  import Select from '#lib/components/Select.svelte';
  import Tree from '#lib/components/Tree.svelte';
  import { hover } from '#lib/hover.ts';
  import {
    aboutTheSame,
    firstFolder,
    changesInWords,
    movedFiles,
    opposite,
    ruleFolders,
    ruleWhere,
    scopeOf,
    type RuleScope,
  } from '#lib/rules.ts';
  import { baseName, type TreeRow } from '#lib/tree.ts';
  import type { Rule, RuleFile } from '#lib/types.ts';

  let {
    start,
    instead = null,
    rules,
    rivals,
    read,
    onremove,
    onanswer,
  }: {
    /** What it opens with. */
    start: Rule;
    /** The rule that is changed: the new one takes its place. */
    instead?: Rule | null;
    /** The profile's rules. */
    rules: Rule[];
    /** The mods another shares files with. */
    rivals: (mod: string) => string[];
    /** The files a rule is about (core: `rule_files`). */
    read: (rule: Rule) => Promise<RuleFile[]>;
    /** Remove Rule, of one that is changed. */
    onremove: () => void;
    /** The rule to save; null: cancelled. */
    onanswer: (rule: Rule | null) => void;
  } = $props();

  // (the window is for this one rule: what it opens with doesn't change)
  // svelte-ignore state_referenced_locally
  let { winner, loser } = $state(start);
  // svelte-ignore state_referenced_locally
  let scope = $state<RuleScope>(scopeOf(start));
  // svelte-ignore state_referenced_locally
  let folder = $state(start.folder ?? '');
  // svelte-ignore state_referenced_locally
  let file = $state(start.file ?? '');

  let files = $state.raw<RuleFile[] | null>(null);
  let failed = $state('');

  const loose = $derived((files ?? []).filter((f) => f.shared && f.decided === 'list'));
  const folders = $derived(ruleFolders(loose));
  /** Inside archives the order is of whole archives, or of plugins: a rule for less would do nothing there. */
  const wholeOnly = $derived(!!files?.some((f) => f.shared && f.decided === 'archives'));

  /** Of files that are one to the game but lie at other paths in each mod, too. */
  const apart = $derived(!!files?.some((f) => f.shared && f.decided === 'mods'));

  const rule = $derived<Rule>({
    winner,
    loser,
    ...(scope === 'folder' && { folder }),
    ...(scope === 'file' && { file }),
    ...(scope === 'archives' && { archives: true }),
  });

  let asked = 0;
  $effect(() => {
    const now = ++asked;
    const about = rule;
    read(about).then(
      (found) => now === asked && ((files = found), (failed = '')),
      (e) => now === asked && ((files = []), (failed = String(e))),
    );
  });

  const scopes = $derived([
    { value: 'mod', label: 'All files' },
    ...(folders.length || scope === 'folder' ? [{ value: 'folder', label: 'A folder' }] : []),
    ...(loose.length || scope === 'file' ? [{ value: 'file', label: 'A single file' }] : []),
    ...(scope === 'archives' ? [{ value: 'archives', label: 'Inside archives' }] : []),
  ]);
  /** `paths` with the one chosen, which may have no files any more. */
  const withChosen = (options: { value: string; label: string }[], chosen: string) =>
    !chosen || options.some((o) => o.value.toLowerCase() === chosen.toLowerCase())
      ? options
      : [{ value: chosen, label: chosen }, ...options];
  const folderOptions = $derived(
    withChosen(
      folders.map((f) => ({ value: f.path, label: `${f.path} (${f.files})` })),
      folder,
    ),
  );
  const fileOptions = $derived(
    withChosen(
      loose.map((f) => ({ value: f.path, label: f.path })),
      file,
    ),
  );

  function pickScope(next: string) {
    scope = next as RuleScope;
    if (scope === 'folder' && !folder) folder = firstFolder(folders, file);
    if (scope === 'file' && !file) file = loose[0]?.path ?? '';
  }

  const losers = $derived([...new Set([loser, ...rivals(winner)])].map((name) => ({ value: name, label: name })));
  const swap = () => ([winner, loser] = [loser, winner]);

  const against = $derived(opposite(rules, rule));
  const known = $derived(rules.some((r) => aboutTheSame(r, rule) && r.winner === winner));
  const rows = $derived<TreeRow[]>(
    movedFiles(files ?? []).map((f) => {
      const cut = f.path.lastIndexOf('\\');
      const many = f.count > 1 ? ` (${f.count} files in it)` : '';
      return {
        key: f.key,
        depth: 0,
        label: `${baseName(f.path)}${many}`,
        description: cut > 0 ? f.path.slice(0, cut) : undefined,
        aside: `${f.before} → ${f.after}`,
        title: `${f.path}${many}\nNow from '${f.before}', then from '${f.after}'`,
        foldable: false,
      };
    }),
  );
</script>

<Dialog
  title={instead ? 'Change a conflict rule' : 'Always let one mod win'}
  buttons={[
    { label: instead ? 'Save Rule' : 'Add Rule', run: () => onanswer(rule), disabled: known && !instead },
    ...(instead ? [{ label: 'Remove Rule', run: onremove, secondary: true }] : []),
  ]}
  oncancel={() => onanswer(null)}
>
  {#snippet icon()}<span class="codicon codicon-git-compare"></span>{/snippet}
  <div class="dialog-message-detail">
    The rule counts whatever the two mods' places in the list are. For these files the winner also wins over the mods
    between them.
  </div>
  <div class="rule">
    <span id="rule-winner" class="name">Wins</span>
    <span class="value winner" aria-labelledby="rule-winner">{winner}</span>
    <button
      class="icon-button"
      aria-label="Swap the Two Mods"
      {@attach hover({ text: 'Swap the Two Mods' })}
      onclick={swap}
    >
      <span class="codicon codicon-arrow-swap"></span>
    </button>
    <span class="name">Over</span>
    <div class="value wide">
      <Select label="Over" options={losers} value={loser} width="fill" onchange={(name) => (loser = name)} />
    </div>
    <span class="name">For</span>
    <div class="value wide">
      <Select label="For" options={scopes} value={scope} width="fill" onchange={pickScope} />
    </div>
    {#if scope === 'folder' || scope === 'file'}
      <span class="name">{scope === 'folder' ? 'Folder' : 'File'}</span>
      <div class="value wide">
        {#if scope === 'folder'}
          <Select
            label="Folder"
            options={folderOptions}
            value={folder}
            width="fill"
            onchange={(path) => (folder = path)}
          />
        {:else}
          <Select label="File" options={fileOptions} value={file} width="fill" onchange={(path) => (file = path)} />
        {/if}
      </div>
    {/if}
  </div>
  {#if wholeOnly}
    <p class="note">
      Some of these files are inside archives. The game goes by whole archives there, so only a rule for all files
      counts for them.
    </p>
  {/if}
  {#if apart}
    <p class="note">
      Some of these files lie in different places in the two mods, and are one file to the game. Only a rule for all
      files counts for them.
    </p>
  {/if}
  {#if against}
    <p class="note">
      This takes the place of the rule that lets '{against.winner}' win over '{against.loser}' ({ruleWhere(against)}).
    </p>
  {/if}
  <p class="note" role="status">
    {#if failed}
      Couldn't read the mods' files: {failed}
    {:else if !files}
      Reading the mods' files...
    {:else if known && !instead}
      This rule is there already.
    {:else}
      {changesInWords(rule, files)}
    {/if}
  </p>
  {#if rows.length}
    <div class="files">
      <Tree
        {rows}
        folded={{}}
        onfold={() => {}}
        label="Files that would come from another mod"
        menu={() => null}
        onopen={() => {}}
        place="rule-files"
      />
    </div>
  {/if}
</Dialog>

<style>
  .rule {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 8px 12px;
    margin-top: 12px;
  }
  .value {
    min-width: 0;
  }
  .winner {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 600;
  }
  .wide {
    grid-column: 2 / -1;
  }
  .note {
    margin: 12px 0 0;
    overflow-wrap: anywhere;
  }
  .files {
    height: 176px;
    margin-top: 4px;
    border: 1px solid var(--dropdown-border);
    border-radius: var(--radius-s);
    overflow: hidden;
  }
</style>
