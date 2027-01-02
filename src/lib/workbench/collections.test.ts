import { describe, expect, it, vi } from 'vitest';

const asked = vi.hoisted(() => ({ texts: [] as string[], chosen: null as number | null }));
vi.mock('#lib/tauri.ts', () => ({
  choose: async (message: string, detail: string) => (asked.texts.push(`${message}\n${detail}`), asked.chosen),
}));
vi.mock('#lib/dom.ts', () => ({ copyText: async () => {} }));
vi.mock('#lib/log.ts', () => ({ log: { info: () => {}, warn: () => {}, error: (m: string) => console.error(m) } }));

import { Collections, tabId, type CollectionsHost } from './collections.svelte';
import type { Downloads } from './downloads.svelte';
import type { Target } from './context';
import { Operations } from './operations.svelte';
import { NotificationsModel } from '#lib/notifications.svelte.ts';
import { picks } from '#lib/picks.svelte.ts';
import type {
  CollectionCard,
  AccountView,
  CollectionDetails,
  CollectionMember,
  CollectionPlan,
  Download,
  Game,
  GameView,
  InstalledCollection,
} from '#lib/types.ts';

const member = (modId: number, fileId: number, optional = false) =>
  ({ modId, fileId, name: `Mod ${modId}`, author: 'A', size: 1, optional }) as CollectionMember;
const details = (revision: number, members: CollectionMember[]) =>
  ({ slug: 'abc', name: 'Night City', revision, members }) as CollectionDetails;

/** Alba's Default profile open; mod 1 installed (file 10), mod 2 downloaded (file 20), mod 3 with another file in.
 *  The card answers each question with the next of `answers` (an id, or null to cancel). Installing puts a
 *  file's mod in, as the core does; `account` is the Nexus Mods account's (null: signed out), `plan` the collection's,
 *  `failing` file ids can't be got. */
function host({
  answers = [] as (string | null)[],
  account = null as { premium: boolean } | null,
  plan = null as CollectionPlan | null,
  records = [] as InstalledCollection[],
  revisions = {} as Record<number, CollectionMember[]>,
  failing = [] as number[],
  locked = false,
  off = [] as string[],
} = {}) {
  const log: string[] = [];
  const view = {
    folder: 'D:\\dl',
    downloads: [
      { modId: 1, installed: [{ fileId: 10, name: 'One', version: '1' }], archives: [] },
      { modId: 2, installed: [], archives: [{ fileId: 20, file: '20.zip' }] },
      { modId: 3, installed: [{ fileId: 31, name: 'Three' }], archives: [] },
    ] as unknown as Download[],
  };
  const downloads = { game: 'Alba', view, archive: (file: string) => `D:\\dl\\${file}` } as unknown as Downloads;
  const calls: [string, Record<string, unknown> | undefined][] = [];
  const put = async (fileId: number, target: Target) => {
    view.downloads.push({ modId: 0, installed: [{ fileId, name: `F${fileId}` }], archives: [] } as unknown as Download);
    await collections.settle(target);
  };
  const at = (t: Target) => `${t.game}|${t.profile}`;
  const h: CollectionsHost = {
    isLocked: () => locked,
    duplicate: (target) => void log.push(`copy of ${target.profile}`),
    call: async <T>(command: string, args?: Record<string, unknown>) => {
      calls.push([command, args]);
      if (command === 'installed_collections') return structuredClone(records) as T;
      if (command === 'downloads') return view as T;
      if (command === 'game_view')
        return { entries: ['One', 'Three'].map((name) => ({ name, enabled: !off.includes(name) })) } as T;
      if (command === 'collection_plan') return plan as T;
      if (command === 'collection_revision') return (revisions[args!.revision as number] ?? null) as T;
      if (command !== 'record_collection') return null as T;
      const {
        game: _,
        lock,
        ...record
      } = structuredClone(args) as unknown as InstalledCollection & { game: string; lock: boolean };
      if (lock) log.push(`${record.profile} locked`);
      const i = records.findIndex((r) => r.slug === record.slug && r.profile === record.profile);
      records.splice(i < 0 ? records.length : i, 1, { ...record, latest: null });
      return true as T;
    },
    ask: () => {},
    notify: (severity, message) => void log.push(`${severity}: ${message}`),
    current: open('Alba', 'Default'),
    games: [{ id: 'Alba', nexusDomain: 'alba', profile: 'Default' } as Game],
    account: account && ({ account } as AccountView),
    downloads,
    operations: new Operations({
      notifications: new NotificationsModel(),
      notify: (_, message) => void log.push(`error: ${message}`),
      showOutput: () => {},
      showDownloads: () => {},
    }),
    openTab: (tab) => void log.push(`tab ${tab.id}`),
    openProfile: (game, profile) => void log.push(`profile ${game}:${profile}`),
    edit: async (command, args, target) => (
      log.push(`${at(target)} ${command} ${JSON.stringify(args)}`),
      open('Alba', 'Default')
    ),
    createProfile: async (name) => (log.push(`new profile ${name}`), name),
    installMods: async (files, { answers: given = {}, target: to }) => {
      const target = to!;
      log.push(`${at(target)} install ${files.join(',')}${Object.keys(given).length ? ' with its choices' : ''}`);
      for (const f of files) await put(Number(/(\d+)\.zip$/.exec(f)![1]), target);
      return { installed: [], failed: [] };
    },
    signInFor: async () => true,
    getFile: async (modId, fileId, { answers: given, into }) => {
      const { target } = into!;
      log.push(`${at(target)} get ${modId}/${fileId}${given ? ' with its choices' : ''}`);
      if (failing.includes(fileId)) throw 'no connection';
      if (account?.premium) await put(fileId, target);
      return null;
    },
    tellLeft: (_, message, first) => void (first && log.push(`info: ${message}`)),
    showAgain: async () => {},
    cleanUpUnusedMods: async (outdated, target) =>
      void log.push(`${at(target)} clean ${Object.keys(outdated).join(',')}`),
  };
  vi.spyOn(picks, 'ask').mockImplementation(async () => answers.shift()?.split(',') ?? null);
  const collections = new Collections(h);
  return { h, calls, log, records, collections };
}
const open = (game: string, profile: string) =>
  ({ game: { id: game, profile }, profiles: [{ name: 'Default' }, { name: 'Night City' }] }) as unknown as GameView;
const record = (revision: number | null, installing: InstalledCollection['installing'] = null) =>
  ({ profile: 'Default', slug: 'abc', name: 'Night City', revision, installing, latest: null }) as InstalledCollection;

describe('Collections', () => {
  it('goes on with a game that moved to another library: its open pages are of the new id', () => {
    const c = host().collections;
    const card = { slug: 'abc' } as CollectionCard;
    c.tabs = { [tabId('a/Alba', 'abc')]: { game: 'a/Alba', card }, [tabId('a/Brin', 'abc')]: { game: 'a/Brin', card } };
    c.gameMoved('a/Alba', 'b/Alba');
    expect(c.tabs).toEqual({
      [tabId('b/Alba', 'abc')]: { game: 'b/Alba', card },
      [tabId('a/Brin', 'abc')]: { game: 'a/Brin', card },
    });
  });

  it('gives a tab open at the last start back with its name, and reads it as it first shows', async () => {
    const { collections: c, h } = host();
    const id = tabId('Alba', 'abc');
    expect(c.restored(id, [{ id: 'Brin' }])).toBeNull();
    expect(c.restored('nexus:Alba', h.games)).toBeNull();
    expect(c.restored(id, h.games, 'Night City')).toEqual({ id, label: 'Night City', icon: 'extensions' });
    expect(c.tabs[id].read).toBeUndefined();
    c.shown(tabId('Alba', 'other'));
    c.shown(id);
    expect(c.tabs[id].read?.state).toBe('reading');
  });

  it("tells each mod's state from the game's downloads", () => {
    const c = host().collections;
    expect(c.memberState(member(1, 10))).toEqual({ kind: 'installed', name: 'One', version: '1' });
    expect(c.memberState(member(2, 20))).toEqual({ kind: 'downloaded', file: 'D:\\dl\\20.zip' });
    expect(c.memberState(member(3, 30))).toEqual({ kind: 'other', name: 'Three' });
    expect(c.memberState(member(4, 40))).toEqual({ kind: 'missing' });
  });

  it('installs into a new profile (its name kept free), signed out: what is here goes in, the rest is waited for', async () => {
    const { calls, log, records, collections } = host({ answers: ['new', '40'] });
    await collections.install('Alba', details(2, [member(1, 10), member(2, 20), member(4, 40, true)]));
    expect(calls.map(([command]) => command)).not.toContain('collection_plan');
    const at = 'Alba|Night City (2)';
    expect(log).toEqual([
      'new profile Night City (2)',
      `${at} settle_mods {"names":["One"],"enabled":true}`,
      `${at} install D:\\dl\\20.zip`,
      `${at} settle_mods {"names":["F20"],"enabled":true}`,
      'info: 1 mod of Night City to download from Nexus Mods.',
    ]);
    // (not the whole revision yet: it isn't recorded as installed)
    expect(records).toMatchObject([
      { profile: 'Night City (2)', revision: null, installing: { revision: 2, mods: 3, waiting: [40] } },
    ]);
  });

  it('installs a file it waits for as it arrives: with its choices, turned on and in its place', async () => {
    const plan = { answers: { 40: [{}] }, before: [[40, 10]] } as unknown as CollectionPlan;
    const waiting = record(null, { revision: 2, mods: 2, waiting: [40] });
    const { h, log, records, collections } = host({ account: { premium: false }, plan, records: [waiting] });
    const alba = h.games[0];
    expect(await collections.arrived(alba, 99, 'D:\\dl\\99.zip')).toBe(false);
    expect(log).toEqual([]);
    (h as { current: GameView }).current = open('Brin', 'Main'); // (whatever is open)
    expect(await collections.arrived(alba, 40, 'D:\\dl\\40.zip')).toBe(true);
    expect(log).toEqual([
      'Alba|Default install D:\\dl\\40.zip with its choices',
      'Alba|Default settle_mods {"names":["F40"],"enabled":true}',
      'Alba|Default put_mods_before {"pairs":[["F40","One"]]}',
      'info: All of Night City is installed.',
    ]);
    expect(records).toEqual([record(2)]);
  });

  it('locks the list of a profile made for a collection once all of it is in, and no other', async () => {
    const all = [member(1, 10), member(2, 20)];
    const made = host({ answers: ['new'] });
    await made.collections.install('Alba', details(2, all));
    expect(made.log).toContain('Night City (2) locked');
    const own = host({ answers: ['current'] });
    await own.collections.install('Alba', details(2, all));
    expect(own.log).not.toContain('Default locked');
    // (ended without some of its mods)
    const part = host({ records: [record(null, { revision: 2, mods: 2, waiting: [40], lock: true })] });
    await part.collections.finish('Alba', 'abc');
    expect(part.records[0].installing).toBeNull();
    expect(part.log).not.toContain('Default locked');
  });

  it('says before it starts how many files a free account downloads by hand', async () => {
    const asked = async (account: { premium: boolean }, members: CollectionMember[]) => {
      const { collections } = host({ answers: [null], account });
      await collections.install('Alba', details(2, members));
      return (vi.mocked(picks.ask).mock.lastCall![0] as { detail?: string }).detail;
    };
    const optional = { ...member(6, 60), optional: true };
    const free = { premium: false };
    const says =
      'Where should its mods go? With a free Nexus Mods account, you download them by hand, each on its own page:';
    // (one is installed, one downloaded)
    const all = [member(1, 10), member(2, 20), member(4, 40), member(5, 50)];
    expect(await asked(free, all)).toBe(`${says} 2 files.`);
    expect(await asked(free, [...all, optional])).toBe(`${says} 2 files, and the optional ones you pick.`);
    expect(await asked(free, [member(1, 10), optional])).toBe(`${says} only the optional ones you pick.`);
    expect(await asked(free, [member(1, 10)])).toBe('Where should its mods go?');
    expect(await asked({ premium: true }, all)).toBe('Where should its mods go?');
  });

  it('is one running work that names each mod; Cancel ends it, and no other mod is fetched', async () => {
    const { h, log, records, collections } = host({ answers: ['current'], account: { premium: true } });
    const seen: string[] = [];
    const get = h.getFile;
    h.getFile = async (modId, fileId, options) => {
      options.within?.tell('1 of 2 MB', 0.5);
      seen.push(...h.operations.all.map((o) => `${o.title}: ${o.detail} ${o.progress}`));
      if (fileId === 50) notifications.all[0].actions!.find((a) => a.label === 'Cancel')!.run();
      return get(modId, fileId, options);
    };
    const notifications = new NotificationsModel();
    (h as { operations: Operations }).operations = new Operations({
      notifications,
      notify: (_severity, message) => void log.push(message),
      showOutput: () => {},
      showDownloads: () => {},
    });
    await collections.install('Alba', details(2, [member(2, 20), member(4, 40), member(5, 50), member(6, 60)]));
    expect(seen).toEqual([
      'Installing Night City: Mod 4 (2 of 4) 0.375',
      'Installing Night City: Mod 5 (3 of 4) 0.625',
    ]);
    expect(log.filter((l) => l.includes(' get '))).toEqual(['Alba|Default get 4/40', 'Alba|Default get 5/50']);
    expect(log.some((l) => l.startsWith('warning'))).toBe(false);
    expect(records[0].installing?.waiting).toEqual([60]); // (Continue goes on with it)
    expect(notifications.all).toEqual([]);
  });

  it('stays with the profile it was started in when another is opened meanwhile', async () => {
    const { h, log, collections } = host({ answers: ['current'], account: { premium: true } });
    const get = h.getFile;
    h.getFile = async (...args) => {
      (h as { current: GameView }).current = open('Brin', 'Main');
      return get(...args);
    };
    await collections.install('Alba', details(2, [member(4, 40), member(5, 50)]));
    expect(log).toEqual([
      'Alba|Default get 4/40',
      'Alba|Default settle_mods {"names":["F40"],"enabled":true}',
      'Alba|Default get 5/50',
      'Alba|Default settle_mods {"names":["F50"],"enabled":true}',
      'info: All of Night City is installed.',
    ]);
  });

  it('stops when the profile question or an optional mod is cancelled, or no profile was made', async () => {
    for (const answers of [[null], ['current', null], ['new', '40']]) {
      const { h, calls, log, collections } = host({ answers });
      h.createProfile = async () => null;
      await collections.install('Alba', details(2, [member(1, 10), member(4, 40, true)]));
      expect(log).toEqual([]);
      expect(calls.map(([command]) => command)).not.toContain('record_collection');
    }
  });

  it('updates: an old file stays on until its new one is in, and the mods gone until all are', async () => {
    const old = [member(1, 10), member(3, 31)]; // (Three's new file is 30; One is gone)
    const latest = details(2, [member(3, 30), member(4, 40)]);
    const failing = [40];
    const { calls, log, records, collections } = host({
      account: { premium: true },
      records: [record(1)],
      revisions: { 1: old, 2: latest.members },
      failing,
    });
    await collections.loadInstalled();
    const tab = { game: 'Alba', card: latest, details: latest };
    await collections.readOld(tab);
    await collections.readOld(tab);
    expect(calls.filter(([command]) => command === 'collection_revision')).toHaveLength(1);
    expect(collections.old(tab)).toEqual(old);
    await collections.update('Alba', latest);
    expect(log.splice(0)).toEqual([
      'Alba|Default get 3/30',
      'Alba|Default settle_mods {"names":["F30"],"enabled":true,"instead":[["Three","F30"]]}',
      'Alba|Default settle_mods {"names":["Three"],"enabled":false}',
      'Alba|Default get 4/40',
      "warning: 1 mod of Night City couldn't be installed. Mod 4: no connection",
    ]);
    expect(records).toEqual([record(1, { revision: 2, mods: 2, waiting: [40] })]);

    failing.length = 0;
    await collections.continue('Alba', 'abc');
    expect(log).toEqual([
      'Alba|Default get 4/40',
      'Alba|Default settle_mods {"names":["F40"],"enabled":true}',
      'Alba|Default settle_mods {"names":["Three","One"],"enabled":false}',
      'info: All of Night City is installed.',
      'Alba|Default clean Three,One',
    ]);
    expect(records).toEqual([record(2)]);
  });

  it('says what of the changes to the list an update would undo, and goes on only then', async () => {
    const latest = details(2, [member(1, 10), member(3, 30)]);
    for (const [chosen, then, starts] of [
      [0, [], true],
      [1, ['copy of Default'], false],
      [null, [], false],
    ] as [number | null, string[], boolean][]) {
      asked.texts = [];
      asked.chosen = chosen;
      const revisions = { 1: [member(1, 10), member(3, 31)], 2: latest.members };
      const { log, records, collections } = host({ records: [record(1)], revisions, off: ['Three'] });
      await collections.loadInstalled();
      await collections.readOld({ game: 'Alba', card: latest, details: latest });
      await collections.update('Alba', latest);
      expect(asked.texts).toHaveLength(1);
      expect(asked.texts[0]).toContain(
        "Update 'Night City' to revision 2? It undoes some of your changes to 'Default'.",
      );
      expect(asked.texts[0]).toContain('You turned it off, it comes on again:\nMod 3');
      expect(log.filter((line) => !line.startsWith('info'))).toEqual(then);
      expect(records[0].installing).toEqual(starts ? { revision: 2, mods: 1, waiting: [30] } : null);
    }
  });

  it('offers no place in a locked list', async () => {
    const { log, collections } = host({ answers: [null], locked: true });
    const asked: string[][] = [];
    const one = vi.spyOn(picks, 'one').mockImplementation(async (o) => (asked.push(o.rows.map((r) => r.id)), null));
    await collections.install('Alba', details(1, [member(1, 10)]));
    one.mockRestore();
    expect(asked).toEqual([['new']]);
    expect(log).toEqual([]);
  });

  it('finishes without the mods still to come', async () => {
    const waiting = record(null, { revision: 2, mods: 3, waiting: [40, 50] });
    const { log, records, collections } = host({ records: [waiting] });
    await collections.finish('Alba', 'abc');
    expect(log).toEqual([]);
    expect(records).toEqual([record(2)]);
  });

  it("gives a collection's menu its page's links", () => {
    const c = host().collections;
    const labels = c.menu('Alba', 'abc', () => {}).map((e) => (typeof e === 'object' ? e.label : '-'));
    expect(labels).toEqual(['Open', '-', 'Open on Nexus Mods', 'Copy Link']);
    const unknown = c.menu('Gone', 'abc', () => {});
    expect(unknown.some((e) => typeof e === 'object' && e.label === 'Copy Link' && e.disabled)).toBe(true);
  });
});
