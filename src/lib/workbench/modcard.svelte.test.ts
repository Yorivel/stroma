import { describe, expect, it, vi } from 'vitest';

const asked = vi.hoisted(() => ({ choice: null as number | null }));
vi.mock('#lib/tauri.ts', () => ({ choose: async () => asked.choice, confirm: async () => true }));
vi.mock('@tauri-apps/api/core', () => ({ invoke: async () => null }));
vi.mock('#lib/dom.ts', () => ({ copyText: async () => {} }));

import { ModCard, type ModCardHost } from './modcard.svelte';
import { FileClip } from './modwindow.svelte';
import type { Tools } from './tools.svelte';
import { READING, there } from '#lib/loaded.ts';
import type { Entry, GameView } from '#lib/types.ts';

const mod = (name: string, nexusId?: number) =>
  ({ name, nexusId, isSeparator: false, enabled: true }) as unknown as Entry;
const [alpha, beta] = [mod('Alpha', 1), mod('Beta')];
const game = (id: string, ...entries: Entry[]) =>
  ({ game: { id, profile: 'Default' }, entries }) as unknown as GameView;

function card(visible = false) {
  const state = $state({ visible, current: game('lib/Alba', alpha, beta) });
  const host: ModCardHost = {
    call: async <T>() => null as T,
    notify: () => {},
    get current() {
      return state.current;
    },
    ask: () => {},
    get visible() {
      return state.visible;
    },
    open: async () => void ((state.visible = true), (c.opened = true)),
    running: false,
    edit: async () => null,
    unsavedTab: () => false,
    lock: {} as ModCardHost['lock'],
    tools: {} as Tools,
    opened: () => {},
    openText: () => {},
    hasPage: (key) => key !== 'gone',
    went: (e) => void went.push(e.name),
  };
  const went: string[] = [];
  const c: ModCard = new ModCard(host, new FileClip());
  /** What the workbench's effect does. */
  const show = async (e: Entry) => (await c.show(e), c.turn());
  return { c, state, show, went };
}

describe('ModCard', () => {
  it('opens only when asked for, then follows the selection', async () => {
    const { c, show } = card();
    await c.follow(alpha);
    expect(c.mod).toBeUndefined();
    await show(alpha);
    expect([c.mod?.name, c.passing]).toEqual(['Alpha', false]);
    await c.follow(beta);
    expect([c.mod?.name, c.passing]).toEqual(['Beta', true]);
  });

  it("goes on as the mod's page, at Nexus Mods, when the download it shows is installed", async () => {
    const { c, show } = card();
    await show(beta);
    c.tab = 'files';
    c.installed(alpha); // (no download's page shows: nothing moves)
    expect(c.name).toBe('Beta');
    await c.showPage('1');
    c.installed(alpha);
    expect([c.page, c.mod?.name, c.tab]).toEqual([undefined, 'Alpha', 'nexus']);
    await show(beta);
    expect(c.tab).toBe('files'); // (the tab the user chose is still the one for the next mod)
  });

  it("shows a download's page in a mod's place, and goes back to the mod", async () => {
    const { c, show } = card();
    expect(await c.showPage('1', true)).toBe(false); // (not open: looking at one doesn't open it)
    await show(alpha);
    expect(await c.showPage('1', true)).toBe(true);
    expect([c.page, c.name, c.mod, c.place]).toEqual(['1', undefined, undefined, 'lib/Alba|page:1']);
    expect([c.has('lib/Alba|page:1'), c.has('lib/Alba|page:gone')]).toEqual([true, false]);
    await c.follow(alpha);
    expect([c.page, c.mod?.name, c.area.open.name]).toEqual([undefined, 'Alpha', 'Alpha']);
  });

  it("shows Game Output's page like a mod's: asked for, then following the selection", async () => {
    const { c, show } = card();
    expect(await c.showOutput(true)).toBe(false);
    expect(await c.showOutput()).toBe(true);
    expect([c.output, c.name, c.mod, c.place]).toEqual([true, undefined, undefined, 'lib/Alba|output:']);
    expect([c.area.open.name, c.area.shown, c.has('lib/Alba|output:')]).toEqual([null, true, true]);
    await show(alpha);
    expect([c.output, c.area.open.name]).toEqual([false, 'Alpha']);
    expect(await c.showOutput(true)).toBe(true);
    expect([c.output, c.area.open]).toEqual([true, { name: null, tab: 'files' }]);
  });

  it('keeps a mod for each game, and its name when it is renamed', async () => {
    const { c, state, show } = card();
    await show(alpha);
    state.current = game('lib/Other', mod('Alpha'));
    expect([c.name, c.place]).toEqual([undefined, '']);
    state.current = game('lib/Alba', mod('Omega'));
    expect([c.name, c.mod]).toEqual(['Alpha', undefined]);
    c.rename('lib/Other', 'Alpha', 'Omega');
    expect(c.mod).toBeUndefined();
    c.renaming = { old: 'Alpha', now: 'Omega' }; // (the list has the new name first)
    expect([c.name, c.mod?.name]).toEqual(['Alpha', 'Omega']);
    c.rename('lib/Alba', 'Alpha', 'Omega');
    expect(c.mod?.name).toBe('Omega');
  });

  it('changes the mod and its files in one step, and only once', async () => {
    const { c, show } = card();
    await show(alpha);
    c.area.files = there([]);
    await c.follow(beta); // (without the workbench's effect)
    expect([c.area.open.name, c.area.files]).toEqual(['Beta', READING]);
    c.area.files = there([]);
    c.turn();
    expect(c.area.files).not.toBe(READING);
  });

  it('opens at the tab asked for, and only this time', async () => {
    const { c } = card();
    expect(await c.show(alpha, 'notes')).toBe(true);
    expect(c.tab).toBe('notes');
    await c.follow(beta);
    expect(c.tab).toBe('conflicts');
  });

  it('goes through the mods as the list shows them', async () => {
    const { c, state, went } = card();
    const gamma = mod('Gamma');
    state.current = game('lib/Alba', alpha, beta, gamma);
    expect(c.navigation([alpha])).toBeUndefined();
    await c.show(alpha);
    const shown = c.navigation([gamma, alpha]);
    expect([shown?.current, shown?.total]).toEqual([1, 2]);
    shown?.go(0);
    await vi.waitFor(() => expect(went).toEqual(['Gamma']));
    expect(c.mod?.name).toBe('Gamma');
    expect(c.navigation([alpha])).toMatchObject({ current: 2, total: 3 }); // (hidden there: all of the profile's)
  });

  it('keeps the tab chosen, also past a mod that has no such tab', async () => {
    const { c, show } = card();
    await show(alpha);
    c.tab = 'nexus';
    await show(beta);
    expect(c.tab).toBe('conflicts');
    await show(alpha);
    expect(c.tab).toBe('nexus');
  });

  it('stays at a mod whose notes could not be saved until the user gives them up', async () => {
    const { c, show } = card();
    await show(alpha);
    c.area.view = {
      saveNotes: async () => false,
      dropNotes: () => {},
      renameTitle: () => {},
      focusNotes: () => {},
    };
    asked.choice = null;
    await c.follow(beta);
    expect(c.mod?.name).toBe('Alpha');
    asked.choice = 1;
    await c.follow(beta);
    expect(c.mod?.name).toBe('Beta');
  });

  it('goes back to a place of the history, and knows when its mod is gone', async () => {
    const { c, show } = card();
    await show(alpha);
    const { place } = c;
    await show(beta);
    c.put(place);
    expect(c.mod?.name).toBe('Alpha');
    expect([c.has(place), c.has('lib/Alba|Gone'), c.has('lib/Other|X')]).toEqual([true, false, true]);
    c.put('');
    expect(c.name).toBeUndefined();
  });
});
