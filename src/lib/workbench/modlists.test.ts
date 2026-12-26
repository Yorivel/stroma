import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { GameView, Tab } from '#lib/types.ts';
import { ModLists } from './modlists';
import { joined, leaveTexts } from './texts';

let answer: number | null = 0;
let asked: string[] = [];
vi.mock('#lib/tauri.ts', () => ({
  choose: async (message: string, detail: string) => (asked.push(message, detail), answer),
}));

const view = (profile: string, unsaved: boolean) => ({ game: { id: 'l/G', name: 'G', profile }, unsaved }) as GameView;

describe('the mod lists as documents', () => {
  let views: Record<string, GameView>;
  let sent: string[];
  let works: boolean;
  const lists = new ModLists({
    get views() {
      return views;
    },
    change: async (command, { profile }) => {
      sent.push(`${command} ${profile}`);
      return works ? view(profile, false) : null;
    },
  });
  beforeEach(() => {
    [views, sent, asked, works] = [{ a: view('A', true), b: view('B', false), c: view('C', true) }, [], [], true];
  });
  const leave = (choice: number | null, ids: string[]) => ((answer = choice), leaveTexts(lists.unsavedTexts(ids)));

  it('puts a dot on those with changes, other tabs left alone', () => {
    const tabs = [{ id: 'a' }, { id: 'b', dirty: true }, { id: 'home', dirty: true }] as Tab[];
    const dotted = lists.dotted(tabs);
    expect(dotted.map((t) => !!t.dirty)).toEqual([true, false, true]);
    expect(lists.dotted(dotted)).toBe(dotted);
  });

  it('asks before one closes: saves, gives up, or stays', async () => {
    expect(await leave(0, ['b', 'home'])).toBe(true);
    expect(asked).toEqual([]);
    expect(await leave(0, ['a', 'b'])).toBe(true);
    expect(asked[0]).toBe('Do you want to save the changes you made to the mod list of G · A?');
    expect(await leave(1, ['a'])).toBe(true);
    expect(await leave(null, ['a'])).toBe(false);
    expect(sent).toEqual(['save_mod_list A', 'revert_mod_list A']);
  });

  it('stays open when saving or giving up fails', async () => {
    works = false;
    expect(await leave(0, ['a', 'c'])).toBe(false);
    expect(await leave(1, ['a'])).toBe(false);
    expect(sent).toEqual(['save_mod_list A', 'revert_mod_list A']);
  });

  it('is one question with the files', async () => {
    const saved: string[] = [];
    const files = { names: ['x.ini'], save: async () => !!saved.push('x.ini') };
    answer = 0;
    expect(await leaveTexts(joined([files, lists.unsavedTexts(['a', 'c'])]))).toBe(true);
    expect(asked[0]).toBe('Do you want to save the changes to the following 3 files?');
    expect([saved, sent]).toEqual([['x.ini'], ['save_mod_list A', 'save_mod_list C']]);
    answer = 1;
    expect(await leaveTexts(joined([files, lists.unsavedTexts(['c'])]))).toBe(true);
    expect(sent.at(-1)).toBe('revert_mod_list C');
  });
});
