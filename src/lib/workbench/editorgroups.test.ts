import { describe, expect, it } from 'vitest';
import { EditorGroup, EditorGroups } from './editorgroups.svelte.ts';
import type { Tab } from '#lib/types.ts';

const tab = (id: string): Tab => ({ id, label: id.toUpperCase() });
const ids = (group: EditorGroup) => group.tabs.map((t) => t.id);
/** One group with these tabs, the first one shown. */
function one(...open: string[]) {
  const groups = new EditorGroups();
  groups.active.tabs = open.map(tab);
  groups.active.shown = open[0];
  return groups;
}

describe('the groups of tabs', () => {
  it('closes a tab wherever it is open, and shows the last one where it showed', () => {
    const groups = one('a', 'b', 'c');
    const other = new EditorGroup(2);
    [other.tabs, other.shown] = [[tab('a'), tab('d')], 'd'];
    groups.all = [...groups.all, other];
    groups.close('a');
    expect([ids(groups.active), groups.active.shown]).toEqual([['b', 'c'], 'c']);
    expect([ids(other), other.shown]).toEqual([['d'], 'd']);
    expect(groups.isOpen('a')).toBe(false);
    groups.close('d');
    expect([ids(other), other.shown]).toEqual([[], '']);
  });

  it('keeps one tab when its profile becomes one that is open already', () => {
    const groups = one('a', 'b');
    groups.becomes('a', 'b');
    expect([ids(groups.active), groups.active.shown]).toEqual([['b'], 'b']);
    groups.becomes('b', 'c');
    expect([ids(groups.active), groups.active.shown]).toEqual([['c'], 'c']);
  });

  it('renames tabs at their places', () => {
    const groups = one('a', 'b');
    groups.rename(
      (id) => (id === 'a' ? 'z' : id),
      () => ({ label: 'New' }),
    );
    expect(groups.tabs).toEqual([{ id: 'z', label: 'New' }, tab('b')]);
    expect(groups.active.shown).toBe('z');
  });

  it('leaves tabs alone that nothing changes', () => {
    const groups = one('a');
    const before = groups.active.tabs;
    groups.change((tabs) => tabs);
    expect(groups.active.tabs).toBe(before);
    groups.change((tabs) => tabs.map((t) => ({ ...t, dirty: true })));
    expect(groups.tabs[0].dirty).toBe(true);
  });
});
