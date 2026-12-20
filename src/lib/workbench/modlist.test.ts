import { describe, expect, it, vi } from 'vitest';

const sure = vi.hoisted(() => ({ answer: true, asked: [] as string[] }));
vi.mock('#lib/tauri.ts', () => ({
  confirm: async (message: string) => (sure.asked.push(message), sure.answer),
}));

import { ModListActions, type ModListHost } from './modlist.svelte';
import type { Downloads } from './downloads.svelte';
import type { Installing } from './installing.svelte';
import type { Entry, GameView, MenuEntry, PickItem, QuickRequest } from '#lib/types.ts';

const mod = (name: string, more: Partial<Entry> = {}) =>
  ({ name, isSeparator: false, enabled: true, version: null, ...more }) as Entry;
const separator = (name: string) => ({ name, isSeparator: true }) as Entry;
const labels = (entries: MenuEntry[]): string[] =>
  entries.map((e) => (typeof e === 'object' ? `${e.label}${e.disabled ? ' (off)' : ''}` : '-'));

/** The list: Alpha, then separator Group with Beta (off) and Gamma. `answer` answers the quick input. */
function host(log: string[] = [], answer?: (request: QuickRequest) => void, entries?: Entry[]) {
  const list = entries ?? [mod('Alpha'), separator('Group'), mod('Beta', { enabled: false }), mod('Gamma')];
  const current = { game: { id: 'Alba', profile: 'Default' }, entries: list } as unknown as GameView;
  const h: ModListHost = {
    call: async <T>(command: string) => (command === 'unused_mods' ? ['Old', 'Spare'] : null) as T,
    notify: (severity, message) => void log.push(`${severity}: ${message}`),
    current,
    ask: (request) => answer?.(request),
    downloads: { trackedIds: new Set(), tracked: null, endorsed: null, load: async () => {} } as unknown as Downloads,
    installing: { optionsEntries: () => [] } as unknown as Installing,
    running: false,
    premium: false,
    nexusDomain: 'alba',
    modList: undefined,
    edit: async (command, args) => {
      log.push(`${command} ${JSON.stringify(args)}`);
      // (a move changes the list the next step reads)
      if (command === 'move_entry') {
        const { from, to } = args as { from: number; to: number };
        const [moved] = list.splice(from, 1);
        list.splice(to > from ? to - 1 : to, 0, moved);
      }
    },
    command: (id) => ({ label: id, run: () => {} }),
    foldEntries: () => [{ label: 'Fold All', run: () => {} }],
    openModWindow: () => {},
    conflictEntries: () => [],
    modUpdate: () => [],
  };
  return { h, list };
}

describe('ModListActions', () => {
  it("gives the empty area the list's own entries, and a mod its own", () => {
    const actions = new ModListActions(host().h);
    expect(labels(actions.menu(null, []))).toEqual([
      'install-mod',
      'clean-up-unused',
      'New Separator...',
      '-',
      'filter-mods',
      '-',
      'Fold All',
      '-',
      'Reveal in File Explorer',
    ]);
    const alpha = mod('Alpha');
    expect(labels(actions.menu(alpha, [alpha]))).toEqual([
      'Open',
      'Edit Notes',
      '-',
      'Disable',
      'Fix Files...',
      'Mark as Tool...',
      '-',
      'New Separator...',
      'filter-mods',
      'Move To',
      '-',
      'Reveal in File Explorer',
      '-',
      'Rename...',
      'Delete',
    ]);
  });

  it("acts on a separator's own mods: Enable All turns on the ones that are off", () => {
    const log: string[] = [];
    const { h, list } = host(log);
    const actions = new ModListActions(h);
    const menu = actions.menu(list[1], [list[1]]);
    const enable = menu.find((e) => typeof e === 'object' && e.label === 'Enable All');
    expect(enable).toBeTruthy();
    (enable as { run: () => void }).run();
    expect(log).toEqual(['set_mod_enabled {"names":["Beta"],"enabled":true}']);
  });

  it('moves mods after the one picked, keeping their order', async () => {
    const log: string[] = [];
    let picked: Promise<void> | undefined;
    const { h, list } = host(log, (request) => {
      expect(request.items?.map((i) => i.id)).toEqual(['s:Group', 'm:Beta', 'm:Gamma']);
      picked = request.onpick?.({ id: 'm:Gamma' } as PickItem) as unknown as Promise<void>;
    });
    const actions = new ModListActions(h);
    const alpha = list[0];
    const moveTo = actions.menu(alpha, [alpha]).find((e) => typeof e === 'object' && e.label === 'Move To');
    const after = (moveTo as { submenu: MenuEntry[] }).submenu.find(
      (e) => typeof e === 'object' && e.label === 'Mod or Separator...',
    );
    (after as { run: () => void }).run();
    await picked;
    expect(list.map((e) => e.name)).toEqual(['Group', 'Beta', 'Gamma', 'Alpha']);
  });

  it('deletes separators at once and mods only when the user says so', async () => {
    const log: string[] = [];
    const actions = new ModListActions(host(log).h);
    sure.answer = false;
    await actions.delete([mod('Alpha'), separator('Group')]);
    expect(log).toEqual([]);
    await actions.delete([separator('Group')]);
    sure.answer = true;
    await actions.delete([mod('Alpha')]);
    expect(log).toEqual(['remove_separator {"label":"Group"}', 'delete_mod {"name":"Alpha"}']);
  });

  it('cleans up the unused mods not kept, outdated ones first; after an update only when one is unused', async () => {
    const log: string[] = [];
    let items: string[] = [];
    const { h } = host(log, (request) => {
      items = request.items?.map((i) => `${i.id}: ${i.description}`) ?? [];
      request.onaccept?.([{ id: 'Spare' } as PickItem]);
    });
    const actions = new ModListActions(h);
    await actions.cleanUpUnused({ Gone: 'Outdated' });
    expect(items).toEqual([]);
    sure.asked = [];
    await actions.cleanUpUnused({ Old: 'Outdated: Night City revision 3 no longer uses it' });
    expect(items).toEqual(['Old: Outdated: Night City revision 3 no longer uses it', 'Spare: Not on in any profile']);
    expect(sure.asked).toEqual(["Are you sure you want to delete 'Old'?"]);
    expect(log).toEqual(['delete_mod {"name":"Old"}']);
  });

  it("switches a required mod on, and offers it in the mod's menu", () => {
    const log: string[] = [];
    const needs = mod('Needs', {
      requirements: [{ name: 'Beta', state: 'off', installed: 'Beta', optional: false, nexusId: 2 }],
    } as Partial<Entry>);
    const actions = new ModListActions(host(log).h);
    const menu = labels(actions.menu(needs, [needs]));
    expect(menu).toContain('Switch On Beta');
    expect(menu).toContain('Ignore Requirements');
    actions.runRequirement('Needs', needs.requirements![0], 'switch-on');
    actions.runRequirement('Needs', needs.requirements![0], 'ignore');
    expect(log).toEqual([
      'set_mod_enabled {"names":["Beta"],"enabled":true}',
      'ignore_requirement {"name":"Needs","nexusId":2,"ignore":true}',
    ]);
  });
});
