/*
 * A profile's conflict rules (#89; core: library/rules.rs): "Alpha wins over Gamma", for all files both have, a folder of the
 * game's, a single file, or only inside archives. What the rule window (RuleDialog.svelte) offers and says of them.
 */
import type { PickRow } from './picks.svelte';
import type { ModConflicts, Rule, RuleFile } from './types';

/** What a rule is about. */
export type RuleScope = 'mod' | 'folder' | 'file' | 'archives';

const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase();

export const scopeOf = (rule: Rule): RuleScope =>
  rule.archives ? 'archives' : rule.file !== undefined ? 'file' : rule.folder !== undefined ? 'folder' : 'mod';

/** Where it counts, in words (`all files`, `textures\sky`). */
export const ruleWhere = (rule: Rule): string =>
  ({ mod: 'all files', archives: 'inside archives', folder: rule.folder, file: rule.file })[scopeOf(rule)] ?? '';

/** The rule in words: `'Alpha' wins over 'Gamma' (all files)`. */
export const ruleInWords = (rule: Rule): string => `'${rule.winner}' wins over '${rule.loser}' (${ruleWhere(rule)})`;

const key = (r: Rule) => [r.winner, r.loser, scopeOf(r), ruleWhere(r)].join('|').toLowerCase();
/** Whether two rules say the same. */
export const sameRule = (a: Rule, b: Rule) => key(a) === key(b);
/** What undoing (or making again: `redo`) a change of rules did, in words; empty: the rules are the same. */
export function rulesChanged(before: Rule[] = [], after: Rule[] = [], redo = false): string {
  const [had, has] = [before, after].map((rules) => new Set(rules.map(key)));
  const back = after.filter((r) => !had.has(key(r)));
  const gone = before.filter((r) => !has.has(key(r)));
  if (!back.length && !gone.length) return '';
  const named = (rules: Rule[]) => (rules.length > 1 ? `${rules.length} rules` : `the rule ${ruleInWords(rules[0])}`);
  const said = [
    back.length && `${named(back)} ${back.length > 1 ? 'count' : 'counts'} again`,
    gone.length && `${named(gone)} ${gone.length > 1 ? 'are' : 'is'} gone`,
  ];
  return `${redo ? 'Redone' : 'Undone'}: ${said.filter(Boolean).join(', ')}.`;
}

/** The rows to pick rules of another profile from: those this one has are left out; those that would take the place of one
 *  it has say so, and with a mod it doesn't have, or in such a place, they start unticked. */
export function rulePicks(theirs: Rule[], own: Rule[], mods: string[]): (PickRow & { rule: Rule })[] {
  return theirs.flatMap((rule, at) => {
    const known = own.find((r) => aboutTheSame(r, rule));
    if (known && same(known.winner, rule.winner)) return [];
    const gone = [rule.winner, rule.loser].filter((name) => !mods.some((m) => same(m, name)));
    const says = [
      gone.length > 0 && `${gone.map((n) => `'${n}'`).join(' and ')} not installed`,
      known && `takes the place of '${known.winner}' over '${known.loser}'`,
    ].filter(Boolean);
    return {
      id: `${at}`,
      label: `${rule.winner} over ${rule.loser}`,
      description: [ruleWhere(rule), ...says].join(' · '),
      picked: !says.length,
      rule,
    };
  });
}

/** Whether it names mod `name`. */
export const aboutMod = (rule: Rule, name: string): boolean => same(rule.winner, name) || same(rule.loser, name);

/** Whether they are about the same files of the same two mods, whichever of them wins. */
export function aboutTheSame(a: Rule, b: Rule): boolean {
  const mods =
    (same(a.winner, b.winner) && same(a.loser, b.loser)) || (same(a.winner, b.loser) && same(a.loser, b.winner));
  return mods && scopeOf(a) === scopeOf(b) && same(ruleWhere(a), ruleWhere(b));
}

/** The rule that says the opposite of `rule`: it would take its place. */
export const opposite = (rules: Rule[], rule: Rule): Rule | undefined =>
  rules.find((r) => aboutTheSame(r, rule) && same(r.winner, rule.loser));

/** The folders of the game's the loose ones of `files` lie in, by name, with how many of them. */
export function ruleFolders(files: RuleFile[]): { path: string; files: number }[] {
  const found = new Map<string, { path: string; files: number }>();
  for (const { path, decided } of files) {
    if (decided !== 'list') continue;
    const parts = path.split('\\');
    for (let n = parts.length - 1; n > 0; n--) {
      const folder = parts.slice(0, n).join('\\');
      const known = found.get(folder.toLowerCase());
      if (known) known.files++;
      else found.set(folder.toLowerCase(), { path: folder, files: 1 });
    }
  }
  return [...found.values()].sort((a, b) => a.path.localeCompare(b.path));
}

/** The folder of `folders` a rule starts with: that of the file `of`, else the deepest one with the most files. */
export function firstFolder(folders: { path: string; files: number }[], of = ''): string {
  const own = of.slice(0, Math.max(of.lastIndexOf('\\'), 0));
  const depth = (path: string) => path.split('\\').length;
  const best = [...folders].sort((a, b) => b.files - a.files || depth(b.path) - depth(a.path))[0];
  return folders.find((f) => same(f.path, own))?.path ?? best?.path ?? '';
}

/** The mods `name` shares files with: those that win over it first. */
export function rivalsOf(name: string, conflicts: ModConflicts[], output: string): string[] {
  const own = conflicts.find((m) => m.name === name);
  const all = [...(own?.loses ?? []), ...(own?.wins ?? [])].flatMap((c) => c.mods);
  return [...new Set(all)].filter((other) => other !== output);
}

/** What is said of the files a rule would change (`files`: those the two mods share, and any other it changes). */
export function changesInWords(rule: Rule, files: RuleFile[]): string {
  const shared = files.filter((f) => f.shared);
  const changed = files.filter((f) => f.before !== f.after);
  const count = (n: number) => `${n} ${n === 1 ? 'file' : 'files'}`;
  if (!shared.length)
    return `'${rule.winner}' and '${rule.loser}' have no file in common now. The rule counts once they do.`;
  if (changed.length) return `${count(changed.length)} would come from another mod:`;
  const plugins = shared.every((f) => f.decided === 'plugins');
  if (plugins)
    return `The game takes the files inside these mods' archives by the order of its plugins, so a rule can't change them.`;
  const there = shared.filter((f) => f.covered);
  if (!there.length)
    return `'${rule.winner}' and '${rule.loser}' have no file in common there now. The rule counts once they do.`;
  if (there.every((f) => same(f.before, rule.winner)))
    return `Nothing changes now: '${rule.winner}' wins there already. The rule keeps it that way when the list's order changes.`;
  return `Nothing changes now: another rule decides there, a more exact one or one about a third mod.`;
}

/** The files that come from another mod with a rule, one of each. Those inside an archive that doesn't name them go by the
 *  archive's path: they are one line, which says how many. */
export function movedFiles(files: RuleFile[]): (RuleFile & { key: string; count: number })[] {
  const found = new Map<string, RuleFile & { key: string; count: number }>();
  for (const file of files) {
    if (file.before === file.after) continue;
    const key = [file.path, file.before, file.after].join('|');
    found.set(key, { ...file, key, count: (found.get(key)?.count ?? 0) + 1 });
  }
  return [...found.values()];
}
