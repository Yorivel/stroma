import type { ListLock } from './listlock';
import { describe, expect, it, vi } from 'vitest';

const sure = vi.hoisted(() => ({ answer: true, asked: [] as string[], said: [] as string[] }));
vi.mock('#lib/tauri.ts', () => ({
  confirm: async (message: string, detail: string, button: string) => (
    sure.asked.push(message),
    sure.said.push(`${button}: ${detail}`),
    sure.answer
  ),
}));

import { grouped } from '#lib/commands.ts';
import { picks } from '#lib/picks.svelte.ts';
import { movedTogether } from '#lib/tree.ts';
import { CHOOSE_PLACES } from './texts';
import { ModListActions, type ModListHost } from './modlist.svelte';
import type { Downloads } from './downloads.svelte';
import type { GameMods } from './gamemods.ts';
import type { Installing } from './installing.svelte';
import type { Tools } from './tools.svelte';
import type { Entry, GameView, MenuEntry, ModConflicts, PickItem, QuickRequest } from '#lib/types.ts';

const mod = (name: string, more: Partial<Entry> = {}) =>
  ({ name, isSeparator: false, enabled: true, version: null, ...more }) as Entry;
const separator = (name: string) => ({ name, isSeparator: true }) as Entry;
const labels = (entries: MenuEntry[]): string[] =>
  entries.map((e) => (typeof e === 'object' ? `${e.label}${e.disabled ? ' (off)' : ''}` : '-'));
/** The entry `label` of a menu. */
const entryAt = (entries: MenuEntry[], label: string) => {
  const entry = entries.find((e) => typeof e === 'object' && e.label === label);
  if (typeof entry !== 'object') throw new Error(`no ${label} in ${labels(entries).join(', ')}`);
  return entry;
};

/** The list: Alpha, then separator Group with Beta (off) and Gamma. `answer` answers the quick input. */
type Ref = { name: string; separator: boolean };
function host(log: string[] = [], answer?: (request: QuickRequest) => void, entries?: Entry[]) {
  const list = entries ?? [mod('Alpha'), separator('Group'), mod('Beta', { enabled: false }), mod('Gamma')];
  const current = { game: { id: 'Alba', profile: 'Default' }, entries: list } as unknown as GameView;
  const h: ModListHost = {
    call: async <T>(command: string) => (command === 'unused_mods' ? ['Old', 'Spare'] : null) as T,
    notify: (severity, message) => void log.push(`${severity}: ${message}`),
    current,
    conflicts: async () => [],
    ask: (request) => answer?.(request),
    downloads: {
      trackedIds: new Set(),
      tracked: null,
      endorsed: null,
      load: async () => {},
      holding: () => undefined,
      updateOf: () => undefined,
      updatable: [],
      pageEntries: () => [{ label: 'Open Its Page', run: () => {} }],
      nexusMenu: (...groups: MenuEntry[][]) => ({ label: 'Nexus Mods', run: () => {}, submenu: grouped(...groups) }),
    } as unknown as Downloads,
    installing: {
      optionsEntries: () => [],
      renameEntries: () => [],
      asToolFiles: async (name: string) => void log.push(`tool files ${name}`),
    } as unknown as Installing,
    gameMods: { pageEntries: () => [], backEntries: () => [] } as unknown as GameMods,
    tools: {
      list: { tools: [{ name: 'Builder', output: 'Gamma' }], madeInto: {} },
      name: () => 'Builder',
      problem: () => null,
      run: async (index: number) => void log.push(`run ${index}`),
      addModTool: async (name: string) => void log.push(`add tool ${name}`),
      removeModTools: async (name: string) => void log.push(`remove tools ${name}`),
    } as unknown as Tools,
    running: false,
    premium: false,
    showRestore: () => {},
    nexusDomain: 'alba',
    modList: undefined,
    lock: { mayChange: () => true, mayChangeFiles: async () => true, listsWith: async () => [] } as unknown as ListLock,
    edit: async (command, args) => {
      log.push(`${command} ${JSON.stringify(args)}`);
      // (a move changes the list the next step reads)
      if (command === 'set_mod_tool') {
        const { name, tool } = args as { name: string; tool: string | null };
        const at = list.findIndex((e) => e.name === name);
        list[at] = { ...list[at], tool: tool ?? undefined } as Entry;
      }
      if (command === 'move_entries') {
        const { entries, above } = args as Record<'entries', Ref[]> & { above: Ref | null };
        const at = (ref: Ref) => list.findIndex((e) => e.name === ref.name && e.isSeparator === ref.separator);
        const moving = entries.map((ref) => list[at(ref)]);
        list.splice(0, list.length, ...(movedTogether(list, moving, above ? at(above) : list.length) ?? list));
      }
      return current;
    },
    offerUndo: (message) => void log.push(`offer undo: ${message}`),
    command: (id) => ({ label: id, run: () => {} }),
    foldEntries: () => [{ label: 'Fold All', run: () => {} }],
    openMod: () => {},
    openLarge: () => {},
    choosePage: () => {},
    conflictEntries: () => [],
    logEntries: () => [],
    modUpdate: () => [],
    openRecord: () => {},
    unsavedIn: () => [],
    isOutdated: (name) => name === 'Gamma',
    dismissOutdated: (name) => void log.push(`dismiss ${name}`),
  };
  return { h, list };
}

describe('ModListActions', () => {
  it('offers no folder to reveal for a mod whose folder is gone', () => {
    const gone = mod('Gone', { missing: true });
    expect(labels(new ModListActions(host([], undefined, [gone]).h).menu(gone, [gone]))).toContain(
      'Reveal in File Explorer (off)',
    );
  });
  it('does with several mods what it says, to all of them and only those left', async () => {
    const log: string[] = [];
    const paged = [mod('A', { nexusId: 5 }), mod('B', { nexusId: 6, updates: 'ignore' })];
    const [group, inside] = [{ ...mod('Group'), isSeparator: true }, mod('Inside', { enabled: false })];
    const { h } = host(log, undefined, [...paged, group, inside]);
    const call = async (command: string, args?: unknown) => (log.push(`${command} ${JSON.stringify(args)}`), null);
    const actions = new ModListActions({ ...h, call } as ModListHost);
    const entry = (picked: Entry[], label: string) => entryAt(actions.menu(picked[0], picked), label);
    const all = entry(paged, 'Nexus Mods').submenu!;
    expect(labels(all)).toEqual(['Open Its Page', '-', 'Ignore Updates']);
    await entryAt(all, 'Ignore Updates').run!();
    entry(paged, 'Reveal in File Explorer').run!();
    // (a separator among them stands for its mods; it moves between groups only)
    entry([paged[0], group], 'Turn On All').run!();
    actions.turn(paged);
    expect(log).toEqual([
      'set_mod_updates {"names":["A"],"updates":"ignore"}',
      'reveal_mods {"game":"Alba","names":["A","B"]}',
      'set_mod_enabled {"names":["Inside"],"enabled":true}',
      'set_mod_enabled {"names":["A","B"],"enabled":false}',
    ]);
    expect(labels(entry([paged[0], group], 'Move To').submenu!)).toContain('Separator...');
    expect(labels(actions.menu(group, [group]))).toEqual([
      'Turn On All',
      'Move To',
      '-',
      'New Mod...',
      'New Separator Above...',
      '-',
      'Fold All',
      '-',
      'Copy Name',
      'Rename...',
      'Delete',
    ]);
  });
  it('leaves the mods the list hides alone, unless only those are there', () => {
    const log: string[] = [];
    const { h } = host(log);
    const group = h.current!.entries[1];
    const [beta, gamma] = h.current!.entries.slice(2);
    const hidden = new Set([beta]);
    const modList = { isHidden: (e: Entry) => hidden.has(e) } as unknown as ModListHost['modList'];
    const actions = new ModListActions({ ...h, modList } as ModListHost);
    // (Gamma is on, and all that shows: Beta isn't turned on with it)
    expect(labels(actions.menu(group, [group]))[0]).toBe('Turn Off All');
    actions.turn([group]);
    expect(log).toEqual(['set_mod_enabled {"names":["Gamma"],"enabled":false}']);
    hidden.add(gamma);
    expect(labels(actions.menu(group, [group]))[0]).toBe('Turn On 2 Hidden Mods');
  });
  it("gives the empty area the list's own entries, and a mod its own", () => {
    const actions = new ModListActions(host().h);
    expect(labels(actions.menu(null, []))).toEqual([
      'install-mod',
      'clean-up-unused',
      '-',
      'New Mod...',
      'New Separator...',
      '-',
      'filter-mods',
      '-',
      'Fold All',
      '-',
      'Reveal in File Explorer',
    ]);
    const broken = mod('Broken', { brokenRecord: 'Mod.toml has a mistake' });
    expect(labels(actions.menu(broken, [broken])).slice(0, 4)).toEqual(['Open', 'Open Large', 'Open Mod.toml', '-']);
    const alpha = mod('Alpha');
    expect(labels(actions.menu(alpha, [alpha]))).toEqual([
      'Open',
      'Open Large',
      '-',
      'Turn Off',
      'Move To',
      '-',
      'Edit Notes',
      'Files',
      'Nexus Mods',
      '-',
      'New Mod Above...',
      'New Separator Above...',
      '-',
      'Copy Name',
      'Reveal in File Explorer',
      'Rename...',
      'Delete',
    ]);
    const inside = (of: Entry, label: string) => labels(entryAt(actions.menu(of, [of]), label).submenu!);
    expect(inside(alpha, 'Files')).toEqual([CHOOSE_PLACES, 'Use as a Tool']);
    expect(inside(alpha, 'Nexus Mods')).toEqual(['Choose Its Page...']);
    expect(inside(mod('Paged', { nexusId: 5 }), 'Nexus Mods')).toEqual([
      'Open Its Page',
      '-',
      'Ignore Updates',
      '-',
      'Change Its Page...',
    ]);
    // (its folder is gone: nothing to do with its files)
    const gone = mod('Gone', { missing: true });
    expect(labels(actions.menu(gone, [gone]))).not.toContain('Files');
    expect(labels(actions.menu(alpha, [alpha, mod('Other')]))).toEqual([
      'Turn Off All',
      'Move To',
      '-',
      'New Mod Above...',
      'New Separator Above...',
      '-',
      'Copy Names',
      'Reveal in File Explorer',
      'Delete',
    ]);
    const heading = { ...mod('Group'), isSeparator: true };
    expect(labels(actions.menu(heading, [heading]))).toEqual([
      'Turn On All',
      'Move To',
      '-',
      'New Mod...',
      'New Separator Above...',
      '-',
      'Fold All',
      '-',
      'Copy Name',
      'Rename...',
      'Delete',
    ]);
  });

  it('puts a new mod above the row it was asked on, and first under a separator', async () => {
    const { h, list } = host();
    const rows: unknown[] = [];
    const made: unknown[] = [];
    h.edit = async (command, args) => (made.push([command, args]), null);
    Object.assign(h, { modList: { newRow: async (...row: unknown[]) => void rows.push(row) } });
    const actions = new ModListActions(h);
    const at = list.findIndex((e) => e.isSeparator);
    const mod = list.find((e) => !e.isSeparator)!;
    for (const row of [null, mod, list[at]]) actions.newMod(row);
    expect(rows).toEqual([
      ['mod', null],
      ['mod', mod],
      ['mod', list[at + 1]],
    ]);
    actions.makeMod('Mine', null);
    actions.makeMod('Mine', list[at]);
    expect(made).toEqual([
      ['new_mod', { name: 'Mine', above: null }],
      ['new_mod', { name: 'Mine', above: { name: list[at].name, separator: true } }],
    ]);
  });

  it("acts on a separator's own mods: Turn On All turns on the ones that are off", () => {
    const log: string[] = [];
    const { h, list } = host(log);
    const actions = new ModListActions(h);
    const menu = actions.menu(list[1], [list[1]]);
    const enable = menu.find((e) => typeof e === 'object' && e.label === 'Turn On All');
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

  it('moves the selected ones up and down a row together, each move after the one before', async () => {
    const { h, list } = host();
    const shown: string[][] = [];
    Object.assign(h, {
      modList: {
        isFolded: () => false,
        isHidden: () => false,
        showMoved: async (moved: Entry[]) => void shown.push(moved.map((e) => e.name)),
      },
    });
    const actions = new ModListActions(h);
    const names = () => list.map((e) => e.name).join(' ');
    const [alpha, group] = list;
    expect(names()).toBe('Alpha Group Beta Gamma');
    void actions.nudge([alpha], 1);
    await actions.nudge([alpha], 1);
    expect(names()).toBe('Group Beta Alpha Gamma');
    await actions.nudge([list[1], alpha], 1);
    expect(names()).toBe('Group Gamma Beta Alpha');
    await actions.nudge([group], 1); // (the last group: it stays)
    expect(names()).toBe('Group Gamma Beta Alpha');
    await actions.nudge([alpha], -1);
    expect(names()).toBe('Group Gamma Alpha Beta');
    expect(shown.at(-1)).toEqual(['Alpha']);
  });

  it('goes on moving in the profile the key was pressed in, whatever is opened meanwhile', async () => {
    const { h, list } = host();
    const targets: unknown[] = [];
    const first = h.current!;
    const { edit } = h;
    h.edit = async (command, args, target) => {
      targets.push(target);
      await edit(command, args);
      const other = [mod('Beta'), mod('Alpha'), mod('Gamma')];
      Object.assign(h, { current: { game: { id: 'Alba', profile: 'Testing' }, entries: other } });
      return { ...first, entries: [...list] };
    };
    const actions = new ModListActions(h);
    const [alpha] = list;
    await Promise.all([1, 2, 3].map(() => actions.nudge([alpha], 1)));
    expect(targets).toEqual([1, 2, 3].map(() => ({ game: 'Alba', profile: 'Default' })));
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
    expect(log).toEqual(['remove_separators {"labels":["Group"]}', 'delete_mods {"names":["Alpha"]}']);
  });

  it('says that no files go where the folder is gone already', async () => {
    sure.answer = true;
    sure.said = [];
    const actions = new ModListActions(host().h);
    await actions.delete([mod('Alpha', { missing: true })]);
    await actions.delete([mod('Alpha', { missing: true }), mod('Beta')]);
    expect(sure.said[0]).toBe(
      '&Delete: It leaves every profile. Nothing goes to the Recycle Bin, as no files are left.',
    );
    expect(sure.said[1]).toMatch(/^&Move to Recycle Bin: /);
  });

  it('goes on deleting in the profile it was asked in, whatever is opened meanwhile', async () => {
    const targets: unknown[] = [];
    const { h } = host();
    h.edit = async (_command, _args, target) => {
      targets.push(target);
      (h as { current: GameView }).current = { game: { id: 'Brin', profile: 'Main' }, entries: [] } as never;
      return null;
    };
    sure.answer = true;
    await new ModListActions(h).delete([mod('Group', { isSeparator: true }), mod('Alpha'), mod('Gamma')]);
    expect(targets).toEqual([
      { game: 'Alba', profile: 'Default' },
      { game: 'Alba', profile: 'Default' },
    ]);
  });

  it('keeps the mods while their game runs, and says so; a separator still goes', async () => {
    const log: string[] = [];
    const { h, list } = host(log);
    const actions = new ModListActions({ ...h, running: true });
    sure.asked = [];
    const [alpha, group] = list;
    expect(labels(actions.menu(alpha, [alpha]))).toContain('Delete (off)');
    expect(labels(actions.menu(group, [group]))).toContain('Delete');
    await actions.delete([group, alpha]);
    await actions.cleanUpUnused();
    expect(sure.asked).toEqual([]);
    expect(log).toHaveLength(2);
    expect(log[0]).toContain('is running: its mods can be deleted once it is closed.');
    await actions.delete([group]);
    expect(log[2]).toBe('remove_separators {"labels":["Group"]}');
  });

  it('cleans up the ticked unused mods, outdated ones first and ticked; after an update only when one is unused', async () => {
    const log: string[] = [];
    let items: string[] = [];
    vi.spyOn(picks, 'ask').mockImplementation(async ({ rows }) => {
      items = rows.map((r) => `${r.id}: ${r.description}`);
      return rows.filter((r) => r.picked).map((r) => r.id);
    });
    const { h } = host(log);
    const actions = new ModListActions(h);
    await actions.cleanUpUnused({ Gone: 'Outdated' });
    expect(items).toEqual([]);
    sure.asked = [];
    await actions.cleanUpUnused({ Old: 'Outdated: Night City revision 3 no longer uses it' });
    expect(items).toEqual(['Old: Outdated: Night City revision 3 no longer uses it', 'Spare: undefined']);
    expect(sure.asked).toEqual([]); // (the card said what goes, and where to)
    expect(log).toEqual(['delete_mods {"names":["Old"]}']);
  });

  it("switches a required mod on, and offers it in the mod's menu", () => {
    const log: string[] = [];
    const needs = mod('Needs', {
      requirements: [{ name: 'Beta', state: 'off', installed: 'Beta', optional: false, nexusId: 2 }],
    } as Partial<Entry>);
    const actions = new ModListActions(host(log).h);
    const menu = labels(actions.menu(needs, [needs]));
    expect(menu).toContain('Turn On Beta');
    expect(menu).toContain('Ignore Requirements');
    actions.runRequirement('Needs', needs.requirements![0], 'switch-on');
    actions.runRequirement('Needs', needs.requirements![0], 'ignore');
    expect(log).toEqual([
      'set_mod_enabled {"names":["Beta"],"enabled":true}',
      'ignore_requirement {"name":"Needs","nexusId":2,"ignore":true}',
    ]);
  });
  it('ignores what a page and the files both ask for as one', async () => {
    const both = (state: string, ignored: boolean) => {
      const log: string[] = [];
      const needs = mod('Needs', {
        enabled: true,
        requirements: [{ name: 'Beta', state, installed: 'Beta', optional: false, nexusId: 2 }],
        asks: [{ kind: 'needs', name: 'beta', with: 'Beta', left: false, ignored }],
      } as Partial<Entry>);
      const menu = new ModListActions(host(log).h).menu(needs, [needs]);
      const entry = menu.find((e) => typeof e === 'object' && e.label === 'Ignore Requirements') as {
        submenu: { label: string; checked: boolean; run: () => void }[];
      };
      expect(entry.submenu).toHaveLength(1);
      return { log, ...entry.submenu[0] };
    };
    const page = (ignore: boolean) => `ignore_requirement {"name":"Needs","nexusId":2,"ignore":${ignore}}`;
    const files = (ignore: boolean) => `ignore_relation {"name":"Needs","other":"beta","ignore":${ignore}}`;
    for (const [state, ignored, checked, expected] of [
      ['off', false, false, [page(true), files(true)]],
      ['ignored', false, false, [files(true)]],
      ['off', true, false, [page(true)]],
      ['ignored', true, true, [page(false), files(false)]],
    ] as const) {
      const one = both(state, ignored);
      expect(one.checked).toBe(checked);
      one.run();
      await vi.waitFor(() => expect(one.log).toEqual(expected));
    }
  });
  it('offers what puts right what its author asks for of other mods, and to ignore it (#111)', async () => {
    const log: string[] = [];
    const { h, list } = host(log);
    const ask = (kind: string, other: string | null, ignored = false) => ({
      kind,
      name: `${other ?? 'Gone'}!`,
      with: other,
      left: false,
      ignored,
    });
    const { name } = list[0];
    const other = list.findLast((e) => !e.isSeparator)!.name;
    const asks = [
      ask('needs', other),
      ask('needs', null),
      ask('below', other),
      ask('conflicts', other, true),
    ] as Entry['asks'];
    const menu = new ModListActions(h).menu({ ...list[0], enabled: true, asks }, [list[0]]);
    const shown = labels(menu);
    expect(shown).toContain(`Turn On ${other}`);
    expect(shown).toContain(`Move Below ${other}`);
    expect(shown).not.toContain(`Turn Off ${other}`);
    const ignore = menu.find((e) => typeof e === 'object' && e.label === 'Ignore Requirements') as {
      submenu: { label: string; checked: boolean; run: () => void }[];
    };
    expect(ignore.submenu.map((e) => [e.label, e.checked])).toEqual([
      [`${other}!`, false],
      ['Gone!', false],
    ]);
    ignore.submenu[1].run();
    expect(log).toEqual([`ignore_relation {"name":"${name}","other":"Gone!","ignore":true}`]);
    expect(labels(new ModListActions(h).menu({ ...list[0], enabled: false, asks }, [list[0]]))).not.toContain(
      'Ignore Requirements',
    );
  });
  it('puts a mod marked as a tool among the tools, and takes it out when unmarked (#56)', async () => {
    const log: string[] = [];
    const { h, list } = host(log);
    const actions = new ModListActions(h);
    const run = async (label: string) => {
      const files = entryAt(actions.menu(list[0], [list[0]]), 'Files').submenu!;
      entryAt(entryAt(files, 'Use as a Tool').submenu!, label).run();
      await new Promise((done) => setTimeout(done));
    };
    await run("Run from the Game's Folder");
    expect(log).toEqual(['set_mod_tool {"name":"Alpha","tool":"game"}', 'add tool Alpha']);
    log.length = 0;
    await run("Run from the Game's Folder"); // (it does already)
    expect(log).toEqual([]);
    await run('Not a Tool');
    expect(log).toEqual(['set_mod_tool {"name":"Alpha","tool":null}', 'remove tools Alpha']);
    // (its own folder: its files as its archive has them, before its program is looked for)
    log.length = 0;
    await run('Run from Its Own Folder');
    expect(log).toEqual(['set_mod_tool {"name":"Alpha","tool":"own"}', 'tool files Alpha', 'add tool Alpha']);
  });

  it('offers Undo after a big change only', async () => {
    const log: string[] = [];
    const many = Array.from({ length: 10 }, (_, i) => mod(`M${i}`));
    const actions = new ModListActions(host(log, undefined, many).h);
    actions.setEnabled(many.slice(1), false);
    actions.setEnabled(many, false);
    await vi.waitFor(() => expect(log.at(-1)).toBe('offer undo: Turned off 10 mods.'));
    expect(log).toHaveLength(3);
    await actions.undo();
    expect(log.at(-1)).toBe('undo {"redo":false}');
  });

  it("turns a page's files off together, and on again only those that were on (#146)", () => {
    const log: string[] = [];
    const files = ['A', 'B', 'C'].map((name) => ({ ...mod(name), nexusId: 9, enabled: name !== 'B' }));
    const actions = new ModListActions(host(log, undefined, files).h);
    actions.toggleFiles(files);
    const off = files.map((e) => ({ ...e, enabled: false }));
    actions.toggleFiles(off);
    new ModListActions(host(log, undefined, off).h).toggleFiles(off); // (nothing known of before: all)
    expect(log).toEqual([
      'set_mod_enabled {"names":["A","C"],"enabled":false}',
      'set_mod_enabled {"names":["A","C"],"enabled":true}',
      'set_mod_enabled {"names":["A","B","C"],"enabled":true}',
    ]);
  });

  const TOGETHER = "Bring Page's Files Together";
  it("brings a page's files together where the mod is, and asks first when that changes who wins", async () => {
    const log: string[] = [];
    const files = () => [{ ...mod('A'), nexusId: 9 }, mod('X'), { ...mod('B'), nexusId: 9 }];
    const at = async (name: string, conflicts: ModConflicts[] | null = []) => {
      const { h, list } = host(log, undefined, files());
      const actions = new ModListActions({ ...h, conflicts: async () => conflicts });
      const mine = list.find((e) => e.name === name)!;
      const menu = actions.menu(mine, [mine]);
      if (!labels(menu).includes(TOGETHER)) return 'not offered';
      sure.said.length = 0;
      entryAt(menu, TOGETHER).run();
      await new Promise((done) => setTimeout(done));
      return list.map((e) => e.name).join(' ');
    };
    expect([await at('X'), await at('B'), sure.said]).toEqual(['not offered', 'X A B', []]);
    const loses = [{ path: 'a.txt', mods: ['X'] }];
    expect(await at('B', [{ name: 'A', wins: [], loses, overridden: false }])).toBe('X A B');
    expect(sure.said).toEqual([expect.stringContaining("'A' wins over 'X' (1 file)")]);
    await at('B', null);
    expect(sure.said).toEqual([expect.stringContaining("the conflicts couldn't be read")]);
  });

  it("has a menu for a page's files together", () => {
    const files = ['A', 'B'].map((name) => ({ ...mod(name), nexusId: 9 }));
    const actions = new ModListActions(host([], undefined, files).h);
    const menu = labels(actions.filesMenu({ id: 9, key: 'n:9', name: 'Page', first: 0, end: 2, files }));
    expect(menu).toEqual(expect.arrayContaining(['Open', 'Turn Off All', 'Move To', 'Copy Names', 'Delete']));
    expect(menu).not.toContain('Rename...');
  });

  it('moves a mod right below the one it loses to', async () => {
    const { h, list } = host();
    const actions = new ModListActions(h);
    await actions.moveBelow('Alpha', 'Beta');
    expect(list.map((e) => e.name)).toEqual(['Group', 'Beta', 'Alpha', 'Gamma']);
    await actions.moveBelow('Gone', 'Beta');
    expect(list).toHaveLength(4);
  });

  it('installs another version in the place of a mod, and Auto Update leaves it then', async () => {
    const log: string[] = [];
    let items: PickItem[] = [];
    const list = [mod('Alpha', { nexusId: 5, updates: 'auto' })];
    const { h } = host(log, (request) => ((items = request.items!), request.onpick?.(items[1])), list);
    const file = (fileId: number, version: string, more = {}) => ({
      fileId,
      version,
      name: 'Alpha',
      date: fileId,
      ...more,
    });
    const archives = [
      { file: 'a2.zip', title: 'Alpha', version: '2.0', fileId: 20, modified: 2, installed: ['Alpha'] },
      { file: 'a1.zip', title: 'Alpha', version: '1.0', fileId: 10, modified: 1, installed: [] },
    ];
    Object.assign(h.downloads, {
      holding: () => ({ archives, installed: [] }),
      archive: (name: string) => `D:\\dl\\${name}`,
      pageEntries: () => [],
      openPlace: () => ({}),
      readFiles: async () => {},
      filesOf: () => ({ state: 'there' }),
      files: {
        5: [
          file(30, '9', { groupId: 2 }),
          file(20, '2.0', { groupId: 1 }),
          file(15, '1.5', { groupId: 1 }),
          file(10, '1.0', { groupId: 1 }),
          file(5, '0.5', { groupId: 1, category: 'REMOVED' }),
        ],
      },
    });
    h.installing.install = async (files, options) => {
      log.push(`install ${files} over ${options?.replace}`);
      return { installed: [{ name: 'Alpha' }], failed: [] } as never;
    };
    const actions = new ModListActions(h);
    expect(labels(entryAt(actions.menu(list[0], [list[0]]), 'Files').submenu!)).toEqual(
      expect.arrayContaining(['Reinstall', 'Install Another Version...']),
    );
    actions.versionEntry(list[0])[0].run();
    await vi.waitFor(() => expect(log).toHaveLength(3));
    expect(items.map((i) => [i.label, !!i.checked, i.separator])).toEqual([
      ['2.0', true, 'downloaded'],
      ['1.0', false, undefined],
      ['1.5', false, 'on Nexus Mods, from its page'],
      ['9', false, undefined],
    ]);
    expect(log[0]).toBe('install D:\\dl\\a1.zip over Alpha');
    expect(log[1]).toBe('set_mod_updates {"names":["Alpha"],"updates":null}');
  });
});

it('what a tool made with other mods can be made again, or left as it is', () => {
  const log: string[] = [];
  const { h, list } = host(log);
  const actions = new ModListActions(h);
  const [alpha, , , gamma] = list;
  const menu = actions.menu(gamma, [gamma]);
  for (const label of ['Run Builder Again', 'Dismiss Outdated Note']) {
    const entry = menu.find((e) => typeof e === 'object' && e.label === label);
    if (typeof entry === 'object') entry.run();
  }
  expect(log).toEqual(['run 0', 'dismiss Gamma']);
  expect(labels(actions.menu(alpha, [alpha]))).not.toContain('Dismiss Outdated Note');
});
