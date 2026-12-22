import { describe, expect, it } from 'vitest';

import { Installing, type InstallingHost } from './installing.svelte';
import type { Downloads } from './downloads.svelte';
import type { Entry, GameView, InstallReport, PartsView, PendingInstall } from '#lib/types.ts';

const view = {} as GameView;
const report = (installed: number, pending: PendingInstall[] = [], unhidden = {}, renames = {}) =>
  ({ view, installed, pending, unhidden, renames }) as InstallReport;
const parts = { groups: [] } as unknown as PartsView;

/** Alba's Default profile open; `answers` gives each core command's answer (a function of its args, or a value). */
function host(answers: Record<string, unknown> = {}, running = false) {
  const [calls, log] = [[] as [string, Record<string, unknown> | undefined][], [] as string[]];
  const downloads = {
    view: { downloads: [{ archives: [{ file: 'new.zip', fileId: 7 }] }] },
    updates: { x: { modName: 'Old Name', file: { fileId: 7 } } },
    load: async () => void log.push('downloads'),
  } as unknown as Downloads;
  const h: InstallingHost = {
    call: async <T>(command: string, args?: Record<string, unknown>) => {
      calls.push([command, args]);
      const a = answers[command];
      return (typeof a === 'function' ? a(args) : (a ?? null)) as T;
    },
    notify: (severity, message) => void log.push(`${severity}: ${message}`),
    current: { game: { id: 'Alba', profile: 'Default' } } as unknown as GameView,
    ask: () => {},
    downloads,
    running,
    showView: async () => void log.push('view'),
    keepProfileTab: () => void log.push('keep'),
    refresh: async () => void log.push('refresh'),
    edit: async (command, args) => void log.push(`${command} ${JSON.stringify(args)}`),
  };
  return { h, calls, log };
}
const tick = () => new Promise((r) => setTimeout(r));

describe('Installing', () => {
  it('installs an archive in the place of the mod it updates, and says so', async () => {
    const { h, calls, log } = host({ install_mods: report(1) });
    await new Installing(h).install(['D:\\dl\\new.zip']);
    expect(calls[0]).toEqual([
      'install_mods',
      { game: 'Alba', profile: 'Default', files: ['D:\\dl\\new.zip'], replace: 'Old Name', answers: undefined },
    ]);
    expect(log).toEqual(['keep', 'view', 'info: Completed installing mod.', 'downloads']);
  });

  it("offers the new name of an update's renamed file, in its notification and the mod's menu, until taken", async () => {
    const { h, log } = host({ install_mods: report(1, [], {}, { 'Old Name': 'New Name' }) });
    const installing = new Installing(h);
    await installing.install(['D:\\dl\\new.zip']);
    expect(log).toContain("info: The file of Old Name is now called 'New Name' on Nexus Mods.");
    const [entry] = installing.renameEntries({ name: 'Old Name' } as Entry);
    expect(entry !== 'separator' && entry.label).toBe("Rename to 'New Name'");
    await installing.takeRename('Old Name');
    expect(log.at(-1)).toBe('rename_mod {"old":"Old Name","new":"New Name"}');
    expect(installing.renameEntries({ name: 'Old Name' } as Entry)).toEqual([]);
  });

  it('reads everything again when the install fails', async () => {
    const { h, log } = host();
    await new Installing(h).install(['a.zip', 'b.zip']);
    expect(log).toEqual(['keep', 'refresh']);
  });

  it("asks a waiting archive's parts in the dialog, then finishes it; cancelled, its files are dropped", async () => {
    const pending = { id: 'p1', title: 'Mod', parts } as unknown as PendingInstall;
    for (const choice of [{ chosen: [] }, null]) {
      const { h, calls, log } = host({
        install_mods: report(0, [pending]),
        nexus_lookup: { modId: 1 },
        finish_install: report(1, [], { Mod: ['a.dds'] }),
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
        expect(log).toContain('info: Completed installing mod.');
        expect(log.some((l) => l.startsWith('info: Mod no longer has a file you had hidden'))).toBe(true);
      } else {
        expect(commands).toContain('cancel_install');
        expect(commands).not.toContain('finish_install');
      }
    }
  });

  it("gives a FOMOD installer's answers to finish_install", async () => {
    const pending = { id: 'p2', title: 'F', fomod: { steps: [] }, replaces: 'F' } as unknown as PendingInstall;
    const { h, calls } = host({ change_options: pending, finish_install: report(1) });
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
    expect(log).toEqual(['choose_parts {"name":"P","choice":{"chosen":[1]}}']);
  });
});
