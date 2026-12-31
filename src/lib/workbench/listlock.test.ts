import { beforeEach, describe, expect, it, vi } from 'vitest';
import { ListLock, type LockedList } from './listlock';
import { NotificationsModel } from '#lib/notifications.svelte.ts';
import type { GameView, Profile } from '#lib/types.ts';

const asked = vi.hoisted(() => ({ said: [] as string[], answer: true }));
vi.mock('#lib/tauri.ts', () => ({
  confirm: async (message: string, detail: string) => (asked.said.push(`${message} ${detail}`), asked.answer),
}));

/** A game with the locked profile Theirs and Mine; `lists`: the core's locked lists with the mods asked about. */
function host(lists: LockedList[] = []) {
  const log: string[] = [];
  const notifications = new NotificationsModel();
  const lock = new ListLock({
    call: async <T>(command: string, args?: Record<string, unknown>) => {
      log.push(`${command} ${JSON.stringify(args)}`);
      return (command === 'locked_lists_with' ? lists : ({} as GameView)) as T;
    },
    profiles: () => [{ name: 'Theirs', locked: true } as Profile, { name: 'Mine', locked: false } as Profile],
    notifications,
    takeView: async () => {},
    duplicate: ({ profile }) => void log.push(`duplicate ${profile}`),
  });
  return { lock, log, notifications };
}
const theirs = { game: 'Alba', profile: 'Theirs' };
const mine = { game: 'Alba', profile: 'Mine' };

describe('ListLock', () => {
  beforeEach(() => ((asked.said = []), (asked.answer = true)));

  it("doesn't change a locked list, and offers once to edit it or to copy it", () => {
    const { lock, log, notifications } = host();
    expect(lock.allows('move_entries', {}, theirs)).toBe(false);
    expect(lock.allows('output_to_mod', { new: true }, theirs)).toBe(false);
    expect(notifications.all).toHaveLength(1);
    const [edit, copy] = notifications.all[0].actions!;
    copy.run();
    edit.run();
    expect(log).toEqual(['duplicate Theirs', 'set_list_locked {"game":"Alba","profile":"Theirs","locked":false}']);
    expect(notifications.all).toHaveLength(0);
  });

  it('lets everything else go on at once: another list, notes, what a collection does itself', () => {
    const { lock, notifications } = host();
    expect(lock.allows('move_entries', {}, mine)).toBe(true);
    for (const command of ['set_mod_notes', 'ignore_conflicts', 'settle_mods', 'set_own_folders'])
      expect(lock.allows(command, {}, theirs)).toBe(true);
    expect(notifications.all).toHaveLength(0);
  });

  it('asks before the files of a mod are changed that a locked list uses, from any profile', async () => {
    const { lock, log } = host([{ profile: 'Theirs', mods: ['Lamp'] }]);
    asked.answer = false;
    expect(await lock.allows('hide_mod_files', { name: 'Lamp' }, mine)).toBe(false);
    expect(log).toHaveLength(1);
    asked.answer = true;
    expect(await lock.allows('hide_mod_files', { name: 'Lamp' }, mine)).toBe(true);
    expect(log[2]).toBe('allow_mod_changes {"game":"Alba","profile":"Mine","names":["Lamp"]}');
    expect(asked.said[0]).toContain("Do you want to change 'Lamp' in the locked list 'Theirs' too?");
  });

  it('asks about the mod files are cut out of, not about one they are copied from', async () => {
    const { lock, log } = host();
    const paste = (cut: boolean) => lock.allows('paste_mod_files', { name: 'A', files: { source: 'B', cut } }, mine);
    expect(await paste(false)).toBe(true);
    expect(await paste(true)).toBe(true);
    expect(log).toEqual([
      'locked_lists_with {"game":"Alba","names":["A"]}',
      'locked_lists_with {"game":"Alba","names":["A","B"]}',
    ]);
    expect(asked.said).toEqual([]);
  });
});
