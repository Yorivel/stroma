import { describe, expect, it, vi } from 'vitest';
import { EditorGroups } from './editorgroups.svelte.ts';
import { groupCommands, groupMenu, LAYOUT_MENU, splitEntries, type GroupHost } from './groupcommands.ts';
import type { MenuEntry } from '#lib/types.ts';

function setUp(...tabs: string[]) {
  const groups = new EditorGroups(() => null as never);
  for (const id of tabs) groups.open({ id, label: id });
  const host = { groups, closeGroups: vi.fn(), focus: vi.fn() } satisfies GroupHost;
  const commands = groupCommands(host);
  const command = (id: string) => commands.find((c) => c.id === id)!;
  const look = () =>
    groups.all.map((g) => (g === groups.active ? '*' : '') + g.tabs.map((t) => t.id).join('')).join(' ');
  return { groups, host, commands, command, look, run: (id: string) => command(id).run() };
}
const labels = (entries: MenuEntry[]) => entries.map((e) => (typeof e === 'string' ? '-' : e.label));

describe('the commands of the groups', () => {
  it('have names, ids and keys of their own, and the menus lead to them', () => {
    const { commands, command } = setUp('a');
    const ids = commands.map((c) => c.id);
    expect(new Set(ids).size).toBe(ids.length);
    expect(new Set(commands.map((c) => c.label)).size).toBe(ids.length);
    const keys = commands.flatMap((c) => c.keys ?? []);
    expect(new Set(keys).size).toBe(keys.length);
    for (const id of LAYOUT_MENU) if (id !== '-') expect(command(id), id).toBeDefined();
    const shown = { ...command('split-editor'), menuLabel: 'Show Opened Editors' };
    const menu = groupMenu((id) => command(id) ?? shown, []);
    expect(labels(menu)).toContain('Lock Group');
  });

  it('move a tab to the next group, or to a new one at the end', () => {
    const { look, run, host } = setUp('a', 'b');
    run('move-editor-next-group');
    expect(look()).toBe('a *b');
    run('move-editor-previous-group');
    expect(look()).toBe('*ab');
    run('move-editor-group-up');
    expect(look()).toBe('*b a');
    expect(host.focus).toHaveBeenCalledTimes(3);
  });

  it('join with the group at the right, else with one that is there', () => {
    const { groups, look, run } = setUp('a', 'b');
    run('move-editor-next-group');
    run('join-two-groups');
    expect(look()).toBe('*ab');
    expect(groups.active.shown).toBe('b');
  });

  it('split from the menu of a tab in a group that is not the active one', () => {
    const { groups, host, look } = setUp('a', 'b');
    groups.split('right');
    const entries = splitEntries(host, groups.all[0], 'a', undefined);
    expect(labels(entries)).toEqual(['Split Right', 'Split & Move']);
    const moves = (entries[1] as { submenu: MenuEntry[] }).submenu;
    (moves.find((e) => typeof e !== 'string' && e.label === 'Move Below') as { run: () => void }).run();
    expect(look()).toBe('b *a b');
    expect(labels(splitEntries(host, groups.active, null, undefined))).toHaveLength(4);
  });
});
