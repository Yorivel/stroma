/**
 * The Plugins view (components/PluginsView.svelte): the game's own plugin files (Skyrim's .esp) as its rows, and where
 * those dragged or moved with the keys may go. Pure functions, tested without a window (plugins.test.ts). What the game
 * does itself is the core's (plugin_files.rs): its own come first, master files before the others.
 */
import type { TreeLanding, TreeRow } from './tree';
import { plural } from './format.ts';
import { toDo, type LootMessage } from './loot.ts';
import type { PluginFile, PluginsList, PluginTrouble, RunPlugins } from './types';

export interface PluginRow extends TreeRow {
  /** None: the heading of the game's own. */
  plugin?: PluginFile;
}

/** The heading of the plugins the game loads itself: its key among the folded. */
export const OWN = 'own';
export const keyOfPlugin = (name: string) => `p:${name}`;

/** The plugins whose place and state are the user's. */
export const movable = (list: PluginsList) => list.plugins.filter((p) => !p.fixed);

/** The worst of a plugin's troubles: a game that can't start with it comes before a wrong order. */
const isError = (trouble: PluginTrouble) => trouble.kind !== 'late' && trouble.kind !== 'oldForm';

/** Everything known of a plugin, for its tooltip. */
function told(p: PluginFile, loot: string[]): string {
  const kind = [p.master && 'master', p.light && 'light'].filter(Boolean).join(', ');
  return [
    p.name + (kind ? ` (${kind})` : ''),
    ...p.troubles.map((t) => t.text),
    ...loot.map((message) => `LOOT: ${message}`),
    p.fixed ? 'The game always loads it itself, before the others.' : p.owner ? `Mod: ${p.owner}` : '',
    p.author && p.author !== 'DEFAULT' ? `By ${p.author}` : '',
    p.description,
    p.masters.length ? `Needs ${p.masters.join(', ')}` : '',
  ]
    .filter(Boolean)
    .join('\n');
}

/** What a run changed in the plugin list, in words. */
export function listChanged(by: string, { moved, on, off }: RunPlugins['changed']): string {
  const parts = [
    moved && `${plural(moved, 'plugin')} moved`,
    on.length && `${plural(on.length, 'plugin')} turned on`,
    off.length && `${plural(off.length, 'plugin')} turned off`,
  ].filter(Boolean);
  return `${by} changed the plugin list: ${parts.join(', ')}.`;
}

/** The view's rows: the game's own under a heading, then the others. `search`: only those with it in their name or
 *  their mod's; the heading is open then. `loot`: what LOOT's list says of them, by name. */
export function pluginRows(
  list: PluginsList,
  game: string,
  folded: Record<string, boolean>,
  search = '',
  loot: Record<string, LootMessage[]> = {},
): PluginRow[] {
  const wanted = search.trim().toLowerCase();
  const found = (p: PluginFile) =>
    !wanted || p.name.toLowerCase().includes(wanted) || !!p.owner?.toLowerCase().includes(wanted);
  const row = (p: PluginFile): PluginRow => {
    const tag = [p.master && !/\.es[ml]$/i.test(p.name) && 'Master', p.light && !/\.esl$/i.test(p.name) && 'Light'];
    const advised = p.enabled ? toDo(loot[p.name]) : [];
    return {
      key: keyOfPlugin(p.name),
      plugin: p,
      depth: p.fixed ? 1 : 0,
      foldable: false,
      label: p.name,
      description: p.fixed ? undefined : (p.owner ?? "In the game's folder"),
      tag: tag.filter(Boolean).join(', ') || undefined,
      aside: p.number ?? undefined,
      title: told(p, advised),
      dim: !p.enabled,
      check: p.fixed ? undefined : p.enabled ? 'on' : 'off',
      // (what LOOT says is a warning at most: red is for what keeps the game from starting)
      mark:
        p.troubles.length || advised.length
          ? {
              letter: '!',
              kind: p.troubles.some(isError) ? 'error' : 'warning',
              title: [...p.troubles.map((t) => t.text), ...advised.map((message) => `LOOT: ${message}`)].join(' '),
            }
          : undefined,
    };
  };
  const own = list.plugins.filter((p) => p.fixed && found(p));
  const heading: PluginRow = {
    key: OWN,
    depth: 0,
    foldable: true,
    label: `${game}'s Own`,
    badge: own.length,
    title: 'The game always loads these itself, before the others.',
  };
  return [
    ...(own.length ? [heading, ...(folded[OWN] && !wanted ? [] : own.map(row))] : []),
    ...movable(list).filter(found).map(row),
  ];
}

export const MASTERS_FIRST = 'Master files load before the others';
export const OWN_FIRST = 'The game loads its own first';

/** Where plugins dragged over a row land, and right before which plugin that is (null: the end); or why they can't. */
export type PluginLanding = { landing: TreeLanding; above: string | null } | { refused: string } | null;

/** Where `moving` land with the pointer over `over` (null: under the last row), in its lower half or not; null: they are
 *  there already. */
export function landPlugins(
  list: PluginsList,
  rows: PluginRow[],
  moving: string[],
  over: PluginRow | null,
  lower: boolean,
): PluginLanding {
  const all = movable(list);
  if (over && !over.plugin) return { refused: OWN_FIRST };
  if (over?.plugin?.fixed) return { refused: OWN_FIRST };
  const to = over ? all.findIndex((p) => p.name === over.plugin!.name) + Number(lower) : all.length;
  const goes = new Set(moving);
  const masters = all.filter((p) => p.master).length;
  const kinds = new Set(all.filter((p) => goes.has(p.name)).map((p) => p.master));
  // (both kinds together: each goes as far as it can)
  if (kinds.size === 1 && (kinds.has(true) ? to > masters : to < masters)) return { refused: MASTERS_FIRST };
  const above = all.slice(to).find((p) => !goes.has(p.name))?.name ?? null;
  const rest = all.filter((p) => !goes.has(p.name));
  const at = above === null ? rest.length : rest.findIndex((p) => p.name === above);
  const next = [...rest.slice(0, at), ...all.filter((p) => goes.has(p.name)), ...rest.slice(at)];
  if (next.every((p, i) => p === all[i])) return null;
  const last = rows.at(-1)!;
  return {
    landing: over ? { key: over.key, edge: lower ? 'after' : 'before' } : { key: last.key, edge: 'after' },
    above,
  };
}

/** Right before which plugin `moving` go one place up (-1) or down (1), null the end; undefined: they can't. */
export function stepPlugins(list: PluginsList, moving: string[], by: -1 | 1): string | null | undefined {
  const all = movable(list);
  const at = all.flatMap((p, i) => (moving.includes(p.name) ? [i] : []));
  if (!at.length) return undefined;
  const edge = by < 0 ? at[0] : at[at.length - 1];
  const next = all[edge + by];
  if (!next || next.master !== all[edge].master) return undefined;
  return by < 0 ? next.name : (all[edge + 2]?.name ?? null);
}

/** Right before which plugin `name` has to be to load after `after`. */
export function belowPlugin(list: PluginsList, after: string): string | null {
  const all = movable(list);
  return all[all.findIndex((p) => p.name.toLowerCase() === after.toLowerCase()) + 1]?.name ?? null;
}

/** How many are on of how many the game takes; `over`: too many for it to start. */
export function pluginCount(list: PluginsList): { text: string; over: boolean } {
  const { full, light, maxFull, maxLight } = list;
  const over = full > maxFull || light > maxLight;
  return {
    text: over
      ? `Too many plugins: ${full.toLocaleString('en')} of ${maxFull} full and ${light.toLocaleString('en')} of ${maxLight.toLocaleString('en')} light ones are on. The game can't start with them.`
      : `${full.toLocaleString('en')} of ${maxFull} full, ${light.toLocaleString('en')} of ${maxLight.toLocaleString('en')} light`,
    over,
  };
}
