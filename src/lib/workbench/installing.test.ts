import { ListLock } from './listlock';
import { describe, expect, it, vi } from 'vitest';

vi.mock('@tauri-apps/api/core', () => ({ Channel: class {} }));
vi.mock('#lib/log.ts', () => ({ log: { info: () => {} } }));

import { Installing, type InstallingHost } from './installing.svelte';
import type { Downloads } from './downloads.svelte';
import type { NeededMods } from './needed';
import type { Tools } from './tools.svelte';
import { Operations } from './operations.svelte';
import { NotificationsModel } from '#lib/notifications.svelte.ts';
import type { Entry, GameView, InstallReport, PartsView, PendingInstall, Profile } from '#lib/types.ts';

const view = { game: { id: 'Alba', name: 'Alba', profile: 'Default' }, entries: [] } as unknown as GameView;
const report = (names: string[], pending: PendingInstall[] = [], unhidden = {}, renames = {}) =>
  ({
    view,
    installed: names.map((name) => ({ name, new: true })),
    pending,
    failed: [],
    unhidden,
    renames,
    tools: [] as string[],
    saves: [] as string[],
    savesThere: [] as string[],
    beside: [],
    locked: [] as string[],
  }) as InstallReport;
const parts = { groups: [] } as unknown as PartsView;

/** Alba's Default profile open; `answers` gives each core command's answer (a function of its args, or a value). */
function host(answers: Record<string, unknown> = {}, running = false, profiles: Profile[] = []) {
  const [calls, log] = [[] as [string, Record<string, unknown> | undefined][], [] as string[]];
  const downloads = {
    view: { downloads: [{ archives: [{ file: 'new.zip', fileId: 7 }] }] },
    updates: [{ modName: 'Old Name', file: { fileId: 7 } }],
    updatesGame: 'Alba',
    subjectOf: () => undefined,
    changed: async (game: string) => void log.push(`downloads ${game}`),
  } as unknown as Downloads;
  const core = async <T>(command: string, args?: Record<string, unknown>) => {
    calls.push([command, args]);
    const a = answers[command];
    return (typeof a === 'function' ? a(args) : (a ?? null)) as T;
  };
  const notifications = new NotificationsModel();
  const h: InstallingHost = {
    call: core,
    core,
    operations: new Operations({
      notifications,
      notify: (_severity, message) => void log.push(`error: ${message}`),
      showOutput: () => {},
      showDownloads: () => {},
    }),
    showInstalled: (t, names) => ({
      label: 'Show Mod',
      run: () => void log.push(`show ${t.game}|${t.profile} ${names.join(', ')}`),
    }),
    showSaves: (t) => void log.push(`saves of ${t.profile}`),
    newMods: (names) => void log.push(`new ${names.join(', ')}`),
    notify: (severity, message) => void log.push(`${severity}: ${message}`),
    current: view,
    ask: () => {},
    downloads,
    needed: {} as NeededMods,
    tools: {
      addModTool: async (mod: string) => void log.push(`add tool ${mod}`),
      added: (_game: string, names: string[]) => void log.push(`tools ${names.join(', ')}`),
    } as unknown as Tools,
    showTools: () => {},
    running,
    takeView: async (v) => void log.push(`view ${v.game.id}`),
    keepProfileTab: (t) => void log.push(`keep ${t.game}|${t.profile}`),
    installed: async () => {},
    lock: new ListLock({
      call: core,
      profiles: () => profiles,
      notifications,
      takeView: async () => {},
      duplicate: () => {},
    }),
    refresh: async () => void log.push('refresh'),
    edit: async (command, args, t) => (log.push(`${t.game}|${t.profile} ${command} ${JSON.stringify(args)}`), view),
  };
  return { h, calls, log, notifications };
}
const target = { game: 'Alba', profile: 'Default' };
const lockedHere = [{ name: 'Default', locked: true }] as Profile[];
const tick = () => new Promise((r) => setTimeout(r));

describe('Installing', () => {
  it("says what a locked list left out, and where a new version went that one doesn't take", async () => {
    const out = { ...report([]), locked: ['D:\\dl\\new.zip'] };
    const { h, notifications } = host({ install_mods: out }, false, lockedHere);
    await new Installing(h).install(['D:\\dl\\new.zip']);
    expect(notifications.all.map((n) => [n.message, n.actions?.map((a) => a.label)])).toEqual([
      [
        "'new.zip' wasn't installed. The mod list of 'Default' is locked, so that it stays as it was made.",
        ['Edit This List', 'Make a Copy...'],
      ],
    ]);

    const beside = [{ name: 'Lamp (2)', old: 'Lamp', profiles: ['Theirs'] }];
    const other = host({ install_mods: { ...report([]), beside } });
    await new Installing(other.h).install(['D:\\dl\\new.zip']);
    expect(other.log).toContain(
      "info: The new version is installed as 'Lamp (2)', as the locked list 'Theirs' keeps 'Lamp'.",
    );
  });

  it('installs an archive in the place of the mod it updates, and says so', async () => {
    const { h, calls, log } = host({ install_mods: report(['Mod']) });
    await new Installing(h).install(['D:\\dl\\new.zip']);
    expect(calls[0][0]).toBe('install_mods');
    expect(calls[0][1]).toMatchObject({ ...target, files: ['D:\\dl\\new.zip'], replace: 'Old Name' });
    expect(log).toEqual([
      'keep Alba|Default',
      'view Alba',
      'new Mod',
      "info: Completed installing 'Mod'.",
      'downloads Alba',
    ]);
  });

  it('keeps a row for each archive that failed, but for an update', async () => {
    const failed = [
      { file: 'D:\\dl\\a.zip', reason: 'it is empty', replaces: null },
      { file: 'D:\\dl\\b.zip', reason: 'it is empty', replaces: 'Mod' },
    ];
    const place = { above: null, group: null };
    const { h, calls } = host({ install_mods: { ...report([]), failed } });
    await new Installing(h).install(['D:\\dl\\a.zip', 'D:\\dl\\b.zip'], { target, place });
    const [row, ...others] = h.operations.failures.all;
    expect(others).toEqual([]);
    expect(row).toMatchObject({ target, name: 'a.zip', place, why: "Couldn't install: it is empty" });
    row.retry!();
    expect(h.operations.failures.all).toEqual([]);
    await vi.waitFor(() => expect(calls.at(-1)![1]).toMatchObject({ ...target, files: ['D:\\dl\\a.zip'], place }));
  });

  it("says which saved games went into the profile's own saves", async () => {
    const added = { ...report([]), saves: ['slot101'] };
    const one = host({ install_mods: added });
    await new Installing(one.h).install(['D:\\dl\\save.zip']);
    expect(one.log).toContain("info: Added 'slot101' to Default's own saves.");
    expect(one.log.some((l) => l.startsWith('info: Completed'))).toBe(false);
    const again = host({ install_mods: { ...report([]), savesThere: ['a', 'b'] } });
    await new Installing(again.h).install(['D:\\dl\\save.zip']);
    expect(again.log).toContain("info: 2 saved games are already in Default's own saves.");
  });

  it('installs an archive with a program and nothing for the game as a tool, when asked to', async () => {
    const pending = { id: 3, title: 'Checker', archive: 'c.zip', parts: null, fomod: null, sort: {}, program: true };
    const waiting = { ...report([]), pending: [pending as unknown as PendingInstall] };
    const { h, calls, log } = host({ install_mods: waiting, finish_install: report(['Checker']) });
    const installing = new Installing(h);
    const done = installing.install(['D:\\dl\\c.zip']);
    while (!installing.sorting) await tick();
    installing.sorting.answer({ parts: null, tool: true });
    await done;
    expect(calls.find(([c]) => c === 'finish_install')?.[1]).toMatchObject({ id: 3, asTool: true });
    expect(log).toContain('add tool Checker');
    // (one that is known joined the tools in the core)
    const known = host({ install_mods: { ...report(['LOOT']), tools: ['LOOT'] } });
    await new Installing(known.h).install(['D:\\dl\\l.zip']);
    expect(known.log).toContain('tools LOOT');
  });

  it('installs an archive once however often Install is clicked, and shows it is at it', async () => {
    let end = (_: InstallReport) => {};
    const { h, calls } = host({ install_mods: () => new Promise<InstallReport>((r) => (end = r)) });
    const installing = new Installing(h);
    const first = installing.install(['D:\\dl\\a.zip']);
    expect(await installing.install(['D:\\dl\\a.zip'])).toBeNull();
    expect(h.operations.all.map((o) => o.title)).toEqual(["Installing 'a.zip'"]);
    expect(h.operations.on('Alba', { files: ['a.zip'] })).toEqual({ label: 'Installing' });
    while (!calls.length) await tick();
    end(report(['A']));
    expect((await first)?.installed).toEqual([{ name: 'A', new: true }]);
    expect(calls.filter(([c]) => c === 'install_mods')).toHaveLength(1);
    expect(h.operations.all).toEqual([]);
  });

  it('offers to turn on the new mods that start off, and shows them', async () => {
    const entry = (name: string, enabled: boolean) => ({ name, enabled, isSeparator: false }) as Entry;
    const done = { ...report(['A', 'B', 'C']), view: { ...view, entries: [entry('A', false), entry('B', true)] } };
    done.installed[2].new = false;
    const { h, log } = host({ install_mods: done });
    const buttons: { label: string; run: () => void }[] = [];
    h.notify = (_severity, _message, _suggestion, actions) => void buttons.push(...[actions ?? []].flat());
    await new Installing(h).install(['a.zip', 'b.zip', 'c.zip']);
    expect(log).toContain('new A, B'); // (C took its old version's place)
    expect(buttons.map((b) => b.label)).toEqual(["Turn On 'A'", 'Show Mod']);
    for (const b of buttons) b.run();
    expect(log.slice(-2)).toEqual([
      'Alba|Default set_mod_enabled {"names":["A"],"enabled":true}',
      'show Alba|Default A, B, C',
    ]);
  });

  it('finds the mod an archive updates in a game that is not shown too', async () => {
    const { h, calls } = host({
      install_mods: report(['Mod']),
      downloads: { downloads: [{ archives: [{ file: 'brin.zip', fileId: 9 }] }] },
      download_updates: [{ modName: 'Of Brin', file: { fileId: 9 } }],
    });
    const target = { game: 'Brin', profile: 'Main' };
    await new Installing(h).install(['D:\\dl\\brin.zip'], { target });
    expect(calls.find(([c]) => c === 'install_mods')?.[1]).toMatchObject({ ...target, replace: 'Of Brin' });
  });

  it("asks the core for the updates while the shown game's aren't known", async () => {
    const { h, calls } = host({
      install_mods: report(['Mod']),
      downloads: { downloads: [{ archives: [{ file: 'new.zip', fileId: 7 }] }] },
      download_updates: [{ modName: 'Old Name', file: { fileId: 7 } }],
    });
    Object.assign(h.downloads, { view: null, updates: [], updatesGame: null });
    await new Installing(h).install(['D:\\dl\\new.zip']);
    expect(calls.find(([c]) => c === 'install_mods')?.[1]).toMatchObject({ game: 'Alba', replace: 'Old Name' });
  });

  it("offers the new name of an update's renamed file, in its notification and the mod's menu, until taken", async () => {
    const { h, log } = host({ install_mods: report(['Mod'], [], {}, { 'Old Name': 'New Name' }) });
    const installing = new Installing(h);
    await installing.install(['D:\\dl\\new.zip']);
    expect(log).toContain("info: The file of Old Name is now called 'New Name' on Nexus Mods.");
    const [entry] = installing.renameEntries({ name: 'Old Name' } as Entry);
    expect(entry !== 'separator' && entry.label).toBe("Rename to 'New Name'");
    await installing.takeRename('Old Name');
    expect(log.at(-1)).toBe('Alba|Default rename_mod {"old":"Old Name","new":"New Name"}');
    expect(installing.renameEntries({ name: 'Old Name' } as Entry)).toEqual([]);
  });

  it('tries every archive, says at the end which failed and why, and Retry installs those', async () => {
    const pending = [1, 2, 3].map((id) => ({
      id,
      title: `Mod ${id}`,
      archive: 'D:\\dl\\m.zip',
      parts,
    })) as unknown as PendingInstall[];
    const first = {
      ...report(['Mod'], pending),
      failed: [{ file: 'D:\\broken.zip', reason: "it isn't a zip archive.", replaces: null }],
    };
    let asked = 0;
    const { h, calls, log, notifications } = host({
      install_mods: () => (asked++ ? report(['Mod', 'Two']) : first),
      finish_install: (args: { id: number }) =>
        args.id === 1
          ? { ...report([]), failed: [{ file: 'D:\\one.zip', reason: 'the disk is full.', replaces: 'One' }] }
          : report(['Mod']),
    });
    const installing = new Installing(h);
    const done = installing.install(['a.zip', 'b.zip']);
    for (const p of pending) {
      while (installing.dialog?.title !== p.title) await tick();
      installing.dialog.answer({ chosen: [] } as never);
    }
    await done;
    // (in one notification, #143)
    const [told] = notifications.all;
    expect(notifications.all).toHaveLength(1);
    expect(told.message).toBe('3 installed, 2 failed');
    expect(told.rows?.slice(-2).map((r) => `${r.name}: ${r.detail}`)).toEqual([
      "broken.zip: It isn't a zip archive.",
      'one.zip: The disk is full.',
    ]);
    expect(log).toContain('new Mod, Mod, Mod');
    calls.length = 0;
    told.actions!.find((a) => a.label === 'Retry')!.run();
    while (calls.filter(([c]) => c === 'install_mods').length < 2) await tick();
    const again = calls.filter(([c]) => c === 'install_mods').map(([, args]) => [args?.files, args?.replace]);
    expect(again).toHaveLength(2); // (in no order: each is an install of its own)
    expect(again).toContainEqual([['D:\\broken.zip'], undefined]);
    expect(again).toContainEqual([['D:\\one.zip'], 'One']);
  });

  it('asks one question at a time: a second install waits until the first is answered', async () => {
    const { h, calls } = host({
      install_mods: ({ files }: { files: string[] }) =>
        report([], [{ id: files[0], title: files[0], archive: 'D:\\dl\\m.zip', parts } as unknown as PendingInstall]),
      finish_install: report(['Mod']),
    });
    const installing = new Installing(h);
    const [first, second] = [installing.install(['four.zip']), installing.install(['five.zip'])];
    while (!installing.dialog) await tick();
    await tick();
    expect(installing.dialog.title).toBe('four.zip');
    installing.dialog.answer({ chosen: [] } as never);
    await first;
    while (!installing.dialog) await tick();
    expect(installing.dialog.title).toBe('five.zip');
    installing.dialog.answer(null);
    await second;
    const ids = (command: string) => calls.filter(([c]) => c === command).map(([, args]) => args?.id);
    expect([ids('finish_install'), ids('cancel_install')]).toEqual([['four.zip'], ['five.zip']]);
  });

  it('stays with the game it was started for when another is opened meanwhile', async () => {
    const pending = { id: 'p1', title: 'Mod', archive: 'D:\\dl\\m.zip', parts } as unknown as PendingInstall;
    const { h, calls, log } = host({
      install_mods: report(['Mod'], [pending], {}, { Old: 'New' }),
      finish_install: report(['Mod']),
    });
    const installing = new Installing(h);
    const done = installing.install(['m.zip'], { target: { game: 'Alba', profile: 'Hardcore' } });
    while (!installing.dialog) await tick();
    (h as { current: GameView }).current = { game: { id: 'Brin', name: 'Brin', profile: 'Main' } } as GameView;
    installing.dialog.answer({ chosen: [] } as never);
    await done;
    for (const command of ['install_mods', 'finish_install'])
      expect(calls.find(([c]) => c === command)?.[1]).toMatchObject({ game: 'Alba', profile: 'Hardcore' });
    expect(log).toContain('info: Completed installing 2 mods in Alba, Hardcore.');
    expect(log.some((l) => l.startsWith('new '))).toBe(false); // (another list shows)
    expect(log).toContain('downloads Alba');
    // (Brin may have a mod of the same name: the new name is offered in Alba alone, and taken there)
    expect(installing.renameEntries({ name: 'Old' } as Entry)).toEqual([]);
    await installing.takeRename('Old', { game: 'Alba', profile: 'Hardcore' });
    expect(log.at(-1)).toBe('Alba|Hardcore rename_mod {"old":"Old","new":"New"}');
  });

  it('reads everything again when the install fails', async () => {
    const { h, log } = host();
    await new Installing(h).install(['a.zip', 'b.zip']);
    expect(log).toEqual(['keep Alba|Default', 'refresh']);
  });

  it("asks a waiting archive's parts in the dialog, then finishes it; cancelled, its files are dropped", async () => {
    const pending = { id: 'p1', title: 'Mod', archive: 'D:\\dl\\m.zip', parts } as unknown as PendingInstall;
    for (const choice of [{ chosen: [] }, null]) {
      const { h, calls, log } = host({
        install_mods: report([], [pending]),
        nexus_lookup: { modId: 1 },
        finish_install: report(['Mod'], [], { Mod: ['a.dds'] }),
      });
      const installing = new Installing(h);
      const done = installing.install(['m.zip']);
      while (!installing.dialog) await tick();
      expect(installing.dialog.verb).toBe('Install');
      await tick();
      expect(installing.dialog.nexus).toEqual({ modId: 1 }); // (Nexus answers into the open dialog)
      installing.dialog.answer(choice as never);
      await done;
      expect(installing.dialog).toBeNull();
      const commands = calls.map(([c]) => c);
      if (choice) {
        expect(commands).toContain('finish_install');
        expect(log).toContain("info: Completed installing 'Mod'.");
        expect(log.some((l) => l.startsWith('info: Mod no longer has a file you had hidden'))).toBe(true);
      } else {
        expect(commands).toContain('cancel_install');
        expect(commands).not.toContain('finish_install');
      }
    }
  });

  it('asks for the parts of an update only when the mod had none before', async () => {
    for (const hadParts of [false, true]) {
      const pending = { id: 'p3', title: 'M', archive: 'D:\\m.zip', parts, replaces: 'M', hadParts };
      const { h, calls } = host({
        install_mods: report([], [pending as unknown as PendingInstall]),
        finish_install: report(['M']),
      });
      const installing = new Installing(h);
      const done = installing.install(['m.zip'], { replace: 'M' });
      if (!hadParts) {
        while (!installing.dialog) await tick();
        expect(installing.dialog.nexus).toBeUndefined();
        installing.dialog.answer({ chosen: [1] } as never);
      }
      await done;
      const finished = calls.find(([c]) => c === 'finish_install')?.[1];
      expect(finished).toMatchObject({ choice: hadParts ? null : { chosen: [1] } });
    }
  });

  it("gives a FOMOD installer's answers to finish_install", async () => {
    const pending = {
      id: 'p2',
      title: 'F',
      archive: 'D:\\dl\\m.zip',
      fomod: { steps: [] },
      replaces: 'F',
    } as unknown as PendingInstall;
    const { h, calls } = host({ change_options: pending, finish_install: report(['Mod']) });
    const installing = new Installing(h);
    const done = installing.changeOptions({ name: 'F' } as Entry);
    while (!installing.fomod) await tick();
    installing.fomod.answer([{ step: 0 }] as never);
    await done;
    expect(calls.find(([c]) => c === 'finish_install')?.[1]).toMatchObject({ id: 'p2', answers: [{ step: 0 }] });
    expect(calls.map(([c]) => c)).not.toContain('nexus_lookup'); // (a mod installed already is known)
  });

  it('greys out Change Options... while the game runs or its archive is gone, and saves chosen parts', async () => {
    const labels = (running: boolean, options: boolean | null) =>
      new Installing(host({}, running).h)
        .optionsEntries({ options } as Entry)
        .map((e) => (typeof e === 'object' ? `${e.label}${e.disabled ? ' (off)' : ''}` : '-'));
    expect(labels(false, null)).toEqual([]);
    expect(labels(false, true)).toEqual(['Change Options...']);
    expect(labels(true, true)).toEqual(['Change Options... (off)']);
    expect(labels(false, false)).toEqual(['Change Options... (Archive Gone) (off)']);

    const { h, log } = host();
    const installing = new Installing(h);
    const saved = installing.configureParts({ name: 'P', version: '1', parts } as Entry);
    expect(installing.dialog?.verb).toBe('Save');
    installing.dialog!.answer({ chosen: [1] } as never);
    await saved;
    expect(log).toEqual(['Alba|Default choose_parts {"name":"P","choice":{"chosen":[1]}}']);
  });
});
