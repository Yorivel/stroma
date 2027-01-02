import { describe, expect, it, vi } from 'vitest';

const core = vi.hoisted(() => ({ calls: [] as unknown[], parts: ['setup', 'log'], number: 0 }));
vi.mock('@tauri-apps/api/core', () => ({
  invoke: async (command: string, args: unknown) => {
    core.calls.push([command, args]);
    return command === 'problem_report'
      ? { number: ++core.number, parts: core.parts.map((id) => ({ id, file: `${id}.txt`, text: id })) }
      : 'Stroma report.zip';
  },
}));

import { bugForm, ProblemReport } from './problemreport.svelte';

describe('a problem report', () => {
  it('packs what is chosen, and is made again once that or its game changes', async () => {
    const report = new ProblemReport();
    expect(report.isRead).toBe(false);
    core.parts = ['setup', 'log', 'mods'];
    await report.read('l/Skyrim');
    report.shown = 'mods';
    report.toggle('log');
    await report.make();
    expect(core.calls.at(-1)).toEqual(['save_problem_report', { number: 1, ids: ['setup', 'mods'] }]);
    expect(report.pack).toBe('Stroma report.zip');
    report.toggle('mods');
    expect(report.pack).toBeNull();

    core.parts = ['setup', 'log'];
    await report.read('');
    expect(core.calls.at(-1)).toEqual(['problem_report', { game: null }]);
    expect(report.chosen).toEqual(['setup']); // (what was left out stays out)
    expect(report.shown).toBe('setup');
  });

  it('takes the last one asked for', async () => {
    const report = new ProblemReport();
    await Promise.all([report.read('a'), report.read('b')]);
    expect(report.game).toBe('b');
  });

  it('fills in the form', () => {
    expect(bugForm('0.67.0', 'Skyrim & Co')).toBe(
      'https://github.com/Yorivel/stroma/issues/new?template=bug.yml&version=0.67.0&game=Skyrim%20%26%20Co',
    );
    expect(bugForm('0.67.0')).not.toContain('game');
  });
});
