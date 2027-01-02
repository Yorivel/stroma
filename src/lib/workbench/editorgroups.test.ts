import { describe, expect, it } from 'vitest';
import { EditorGroups, type EditorGroup } from './editorgroups.svelte.ts';
import { inGroup, keepListPlace, listPlace } from '#lib/place.ts';
import type { Tab } from '#lib/types.ts';

const tab = (id: string): Tab => ({ id, label: id.toUpperCase() });
const ids = (group: EditorGroup) => group.tabs.map((t) => t.id);
/** One group with these tabs, the first one shown. */
function one(...open: string[]) {
  const groups = new EditorGroups(() => null as never);
  groups.active.tabs = open.map(tab);
  groups.active.shown = open[0];
  return groups;
}
/** What lies where: each group's tabs, the one shown in capitals, `*` before the active group's. */
const look = (groups: EditorGroups) =>
  groups.all
    .map((g) => (g === groups.active ? '*' : '') + g.tabs.map((t) => (t.id === g.shown ? t.label : t.id)).join(''))
    .join(' ');

describe('the groups of tabs', () => {
  it('closes a tab wherever it is open, and a group left without one', () => {
    const groups = one('a', 'b', 'c');
    groups.split('right');
    expect(look(groups)).toBe('Abc *A');
    groups.close('a');
    expect(look(groups)).toBe('*bC');
    for (const id of ['b', 'c']) groups.close(id);
    expect([look(groups), groups.active.shown]).toEqual(['*', '']);
  });

  it('splits with a copy, or with the tab itself', () => {
    const groups = one('a', 'b');
    groups.split('left', { tab: 'b', move: true });
    expect(look(groups)).toBe('*B A');
    groups.split('down');
    expect(look(groups)).toBe('B *B A');
    expect(groups.layout).toMatchObject({ across: true, parts: [{ across: false, parts: [2, 3] }, 1] });
    // (a group's only tab moved on: the group goes)
    groups.put('b', groups.active, groups.all[2]);
    expect(look(groups)).toBe('B *aB');
  });

  it('keeps a preview that was copied or moved, and has one of its own in each group', () => {
    const groups = one('a');
    groups.open(tab('p'), true);
    groups.split('right');
    expect(groups.all.map((g) => g.tabs.at(-1)!.preview)).toEqual([true, false]);
    groups.open(tab('q'), true);
    groups.open(tab('r'), true);
    expect(look(groups)).toBe('aP *pR');
  });

  it('opens beside a locked group, but in it what it has', () => {
    const groups = one('a', 'b');
    groups.split('right');
    groups.active.locked = true;
    groups.open(tab('c'));
    expect(look(groups)).toBe('*aCb A');
    groups.activate(groups.all[1]);
    groups.open(tab('a'));
    expect(look(groups)).toBe('aCb *A');
    groups.all[0].locked = true;
    groups.open(tab('d'));
    expect(look(groups)).toBe('aCb A *D');
  });

  it('goes to a group by its place, and makes the one after the last', () => {
    const groups = one('a');
    groups.goTo(2);
    expect(look(groups)).toBe('*A');
    groups.goTo(1);
    expect(look(groups)).toBe('A *');
    groups.goTo(0);
    expect(look(groups)).toBe('*A ');
    expect(groups.next(-1)).toBe(groups.all[1]);
    expect(groups.next(-1, false)).toBeUndefined();
  });

  it('goes from the last tab on to the next group, past an empty one', () => {
    const groups = one('a', 'b');
    groups.split('right', { tab: 'b' });
    groups.add('right', groups.all[0]);
    groups.activate(groups.all[0]);
    groups.active.shown = 'b';
    groups.step(1);
    expect(look(groups)).toBe('aB  *B');
    groups.step(1);
    expect(look(groups)).toBe('*Ab  B');
    groups.step(-1);
    expect(look(groups)).toBe('Ab  *B');
  });

  it('joins groups without a tab twice, showing what the active one did', () => {
    const groups = one('a', 'b');
    groups.split('right');
    groups.open(tab('c'));
    groups.join(groups.active, groups.all[0]);
    expect(look(groups)).toBe('*baC');
  });

  it('takes a tab dropped on another group: in, between its tabs, at a side, or as a copy', () => {
    const start = () => {
      const groups = one('a', 'b', 'c');
      groups.split('right', { tab: 'c', move: true });
      groups.open(tab('d'));
      return groups;
    };
    const drop = (tab: string | null, how: Parameters<EditorGroups['dropped']>[3], from = 0, to = 1) => {
      const groups = start();
      groups.dropped(groups.all[from], groups.all[to], tab, how);
      return look(groups);
    };
    expect(look(start())).toBe('Ab *cD');
    expect(drop('b', {})).toBe('A *cdB');
    expect(drop('b', { at: 0 })).toBe('A *Bcd');
    expect(drop('b', { copy: true })).toBe('Ab *cdB');
    expect(drop('b', { side: 'left' })).toBe('A *B cD');
    // along its own strip, and out of it
    expect(drop('a', { at: 2 }, 0, 0)).toBe('*bA cD');
    expect(drop('b', { side: 'left' }, 0, 0)).toBe('*B A cD');
    // the whole group
    expect(drop(null, {})).toBe('*cdAb');
    expect(drop(null, { at: 1, copy: true })).toBe('Ab *cAbd');
    expect(drop(null, { side: 'right' })).toBe('cD *Ab');
    expect(drop(null, { side: 'down', copy: true })).toBe('Ab cD *Ab');
  });

  it('opens what is dragged in from elsewhere where it is dropped, in a locked group too', () => {
    const groups = one('a', 'b');
    const [only] = groups.all;
    const open =
      (...ids: string[]) =>
      () =>
        ids.forEach((id) => groups.open(tab(id)));
    only.locked = true;
    groups.openedIn(only, open('c', 'd'), { at: 0 });
    expect([look(groups), only.locked]).toEqual(['*cDab', true]);
    groups.openedIn(only, open('e'), { side: 'left' });
    expect(look(groups)).toBe('*E cDab');
    groups.openedIn(only, () => {}, { side: 'down' });
    // (nothing opened: back to the one active before)
    expect(look(groups)).toBe('*E cDab');
  });

  it('comes back as it was left, without the tabs that are gone', () => {
    const groups = one('a', 'b');
    groups.split('right', { tab: 'b', move: true });
    groups.layout = { across: true, parts: [1, 2], shares: [0.3, 0.7] };
    groups.active.locked = true;
    groups.add('down');
    const saved = groups.saved((id) => id)!;
    const back = (gone = '', from = saved) => {
      const next = one('x');
      const worked = next.restore(from, (ids) => ids.filter((id) => !gone.includes(id)).map(tab));
      return [look(next), worked];
    };
    expect(back()).toEqual([look(groups), true]);
    expect(look(groups)).toBe('A *B ');
    // (the one active goes with its only tab: the next one; an empty one stays)
    expect(back('b')).toEqual(['*A ', true]);
    expect(back('', { ...saved, layout: 'broken' })).toEqual(['*X', false]);

    const next = one('x');
    next.restore(saved, (ids) => ids.map(tab));
    expect([next.layout, next.find(2)?.locked]).toEqual([groups.layout, true]);
    next.split('left'); // (a number of its own)
    expect(new Set(next.all.map((g) => g.id)).size).toBe(4);
    expect(one('a').saved((id) => id)).toBeUndefined();
  });

  it('refuses a drop that would change nothing', () => {
    const groups = one('a');
    const [only] = groups.all;
    groups.dropped(only, only, 'a', { side: 'right' });
    groups.dropped(only, only, null, { side: 'right', copy: true });
    expect(look(groups)).toBe('*A');
    groups.dropped(only, only, 'a', { side: 'right', copy: true });
    expect(look(groups)).toBe('A *A');
  });

  it('arranges what there is, and fills up with empty groups', () => {
    const groups = one('a');
    groups.arrange('grid');
    expect(look(groups)).toBe('*A   ');
    groups.goTo(3);
    groups.open(tab('d'));
    groups.arrange('rows2');
    expect(look(groups)).toBe('A *D');
    expect(groups.layout).toMatchObject({ across: false });
    groups.turn();
    expect(groups.layout).toMatchObject({ across: true });
    groups.arrange('single');
    expect(look(groups)).toBe('*aD');
  });

  it('moves a group past the one beside it, or out of its column', () => {
    const groups = one('a');
    groups.split('right');
    groups.open(tab('b'));
    groups.move('left');
    expect(look(groups)).toBe('*aB A');
    groups.move('left');
    expect(look(groups)).toBe('*aB A');
    groups.move('down');
    expect(groups.layout).toMatchObject({ across: false, parts: [1, 2] });
  });

  it('ends maximizing when another group is gone to or made', () => {
    const groups = one('a');
    groups.maximized = groups.active;
    expect(groups.maximized).toBeNull();
    groups.split('right');
    groups.maximized = groups.all[0];
    expect([groups.maximized, groups.active]).toEqual([groups.all[0], groups.all[0]]);
    groups.activate(groups.all[1]);
    expect(groups.maximized).toBeNull();
    groups.maximized = groups.active;
    groups.split('down');
    expect(groups.maximized).toBeNull();
  });

  it('opens a tab in another group where it was left in this one', () => {
    const place = (at: string) => ({ focused: at, selected: [], anchor: null });
    const groups = one('a');
    groups.split('right');
    for (const group of groups.all) keepListPlace(`mods|a${inGroup(group.id)}`, place(`in ${group.id}`));
    groups.activate(groups.all[0]);
    groups.split('down');
    expect(listPlace(`mods|a${inGroup(groups.active.id)}`)?.focused).toBe('in 1');
    expect(listPlace(`mods|a${inGroup(2)}`)?.focused).toBe('in 2');
  });

  it('places a tab it has already', () => {
    const groups = one('a', 'b', 'c');
    groups.put('a', groups.active, groups.active, { at: 3 });
    expect(look(groups)).toBe('*bcA');
    groups.put('a', groups.active, groups.active, { at: 1 });
    expect(look(groups)).toBe('*bAc');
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

  it('leaves one tab where a renamed one meets another of its new name', () => {
    const groups = one('a', 'b', 'c');
    groups.active.shown = 'a';
    groups.rename((id) => (id === 'a' ? 'b' : id));
    expect(groups.tabs.map((t) => t.id)).toEqual(['b', 'c']);
    expect(groups.active.shown).toBe('b');
    groups.rename(() => 'z');
    expect(groups.tabs.map((t) => t.id)).toEqual(['z']);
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
