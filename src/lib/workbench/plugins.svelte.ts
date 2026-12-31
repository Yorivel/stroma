/*
 * The Plugins view's area: the open profile's plugin files (core: commands/plugin_list.rs), read with its view as its
 * conflicts are, and what can be done to them. Only games that have some have the view.
 */
import { invoke } from '@tauri-apps/api/core';
import { load, READING, valueOf, type Loaded } from '#lib/loaded.ts';
import { belowPlugin, movable, stepPlugins, type PluginRow } from '#lib/plugins.ts';
import type { MenuEntry, PluginFile, PluginsList } from '#lib/types.ts';
import type PluginsView from '#lib/components/PluginsView.svelte';
import { targetOf, type Target, type Workbench } from './context';

export interface PluginsHost extends Workbench {
  /** Changes the open profile through the core, its view shown after. */
  edit(command: string, args: Record<string, unknown>): Promise<unknown>;
  /** Why nothing can be changed now. */
  readonly locked: string | undefined;
  /** The mod's row in the mod list. */
  /** Shows a mod: beside the open tab, or in the mod list when that is the open tab. */
  showMod(name: string): void;
  /** The menu entries that show a mod: beside the open tab, and in the mod list (`key`: the first's shortcut). */
  showEntries(name: string, key?: string): MenuEntry[];
  copyText(text: string): void;
  /** Whether a mod of that name can be shown there (Game Output can't). */
  isMod(name: string): boolean;
  /** What opens LOOT's messages at the plugin; undefined: they say nothing of it. */
  messagesOf(plugin: string): (() => void) | undefined;
  /** The key a press is, as the keybindings write it. */
  pressOf(e: KeyboardEvent): string | null;
  /** Takes the profile's last change back, or makes it again: its plugins' too. */
  undo(redo: boolean): void;
}

export class Plugins {
  read = $state.raw<Loaded<PluginsList | null>>(READING);
  /** The view, once shown. */
  view = $state<PluginsView>();
  /** Whose plugins are read: its game's, and its profile's. */
  #of: Target | null = null;
  #host: PluginsHost;

  constructor(host: PluginsHost) {
    this.#host = host;
  }

  /** What is typed in the view's search. */
  search = $state('');

  get list(): PluginsList | null {
    return valueOf(this.read);
  }

  /** The open game has plugins (or they couldn't be read: the view says why). */
  get present(): boolean {
    return !!this.#host.current && (this.read.state === 'failed' || !!this.list);
  }

  /** Reads the plugins of `of`, unless the view has moved on meanwhile (`wanted` false). */
  async load(of: Target, wanted: () => boolean) {
    // (another game's don't show meanwhile; the same one's stay until the answer)
    if (of.game !== this.#of?.game || this.read.state === 'failed') this.read = READING;
    this.#of = of;
    const read = await load(
      `plugins of ${of.game}`,
      () => invoke<PluginsList | null>('plugin_files', { ...of }),
      () => {
        const now = targetOf(this.#host.current);
        if (now) void this.load(now, () => this.#of === now);
      },
    );
    if (wanted()) this.read = read;
  }

  /** The plugins of the mod `name`. */
  ofMod = (name: string): PluginFile[] => this.list?.plugins.filter((p) => p.owner === name) ?? [];

  toggle = (names: string[], enabled: boolean) => {
    if (names.length) void this.#host.edit('set_plugins_enabled', { names, enabled });
  };

  move = (names: string[], above: string | null) => {
    if (names.length) void this.#host.edit('move_plugins', { names, above });
  };

  /** One place up or down with the ones selected; whether they can go. */
  #step(names: string[], by: -1 | 1): (() => void) | null {
    const above = this.list ? stepPlugins(this.list, names, by) : undefined;
    return above === undefined ? null : () => this.move(names, above);
  }

  open = (row: PluginRow) => {
    const owner = row.plugin?.owner;
    if (owner && this.#host.isMod(owner)) this.#host.showMod(owner);
  };

  /** Those that are a mod's, in File Explorer. */
  #reveal(rows: PluginRow[]) {
    const of = targetOf(this.#host.current);
    const files = rows.flatMap(({ plugin }) =>
      plugin?.owner ? [{ name: plugin.owner, path: `${this.list?.folder}\\${plugin.name}` }] : [],
    );
    if (of && files.length) void this.#host.call('reveal_conflicts', { ...of, files });
  }

  key = (e: KeyboardEvent, row: PluginRow, picked: PluginRow[]): boolean => {
    const { plugin } = row;
    const press = this.#host.pressOf(e);
    if (press === 'ctrl+z' || press === 'ctrl+y' || press === 'ctrl+shift+z') {
      this.#host.undo(press !== 'ctrl+z');
      return true;
    }
    if (!plugin) return false;
    if (press === 'shift+alt+r') this.#reveal(picked);
    else if (press === 'alt+up' || press === 'alt+down') {
      if (!this.#host.locked) this.#step(mine(picked), press === 'alt+up' ? -1 : 1)?.();
    } else return false;
    return true;
  };

  /** What puts right what is wrong with `plugin`. */
  #fixes({ name, troubles }: PluginFile): MenuEntry[] {
    const { locked } = this.#host;
    const fixes = troubles.flatMap((trouble): MenuEntry[] => {
      if (trouble.kind === 'off')
        return [
          {
            label: `Turn On ${trouble.masters.map((m) => `'${m}'`).join(' and ')}`,
            disabled: !!locked,
            run: () => this.toggle(trouble.masters, true),
          },
        ];
      if (trouble.kind === 'late') {
        // (below the last of those it needs)
        const all = movable(this.list!).map((p) => p.name.toLowerCase());
        const last = trouble.masters.toSorted((a, b) => all.indexOf(a.toLowerCase()) - all.indexOf(b.toLowerCase()));
        const after = last[last.length - 1];
        return [
          {
            label: `Move Below '${after}'`,
            disabled: !!locked,
            run: () => this.move([name], belowPlugin(this.list!, after)),
          },
        ];
      }
      if (trouble.kind !== 'missing') return [];
      const mods = [...new Set(trouble.masters.flatMap((m) => this.list!.offered[m] ?? []))];
      return mods.map((mod) => ({
        label: `Turn On the Mod '${mod}'`,
        disabled: !!locked,
        run: () => void this.#host.edit('set_mod_enabled', { names: [mod], enabled: true }),
      }));
    });
    return fixes.length ? [...fixes, 'separator'] : [];
  }

  menu = (row: PluginRow, picked: PluginRow[]): MenuEntry[] | null => {
    const { plugin } = row;
    if (!plugin) return null;
    const { locked } = this.#host;
    const copied = picked.flatMap((r) => r.plugin?.name ?? []);
    const copy: MenuEntry = {
      label: copied.length > 1 ? 'Copy Names' : 'Copy Name',
      keybinding: 'Ctrl+C',
      run: () => this.#host.copyText(copied.join('\r\n')),
    };
    const names = mine(picked);
    const messages = picked.length > 1 ? undefined : this.#host.messagesOf(plugin.name);
    const said: MenuEntry[] = messages ? [{ label: "Show LOOT's Messages", run: messages }] : [];
    if (!names.length) return [...said, copy];
    const [up, down] = [this.#step(names, -1), this.#step(names, 1)];
    const first = movable(this.list!).find((p) => !names.includes(p.name));
    const all = names.length > 1;
    const owner = plugin.owner;
    return [
      ...(all ? [] : this.#fixes(plugin)),
      {
        label: all ? 'Turn On All' : 'Turn On',
        disabled: !!locked || (!all && plugin.enabled),
        run: () => this.toggle(names, true),
      },
      {
        label: all ? 'Turn Off All' : 'Turn Off',
        disabled: !!locked || (!all && !plugin.enabled),
        run: () => this.toggle(names, false),
      },
      'separator',
      { label: 'Move Up', keybinding: 'Alt+UpArrow', disabled: !!locked || !up, run: () => up?.() },
      { label: 'Move Down', keybinding: 'Alt+DownArrow', disabled: !!locked || !down, run: () => down?.() },
      { label: 'Move to Top', disabled: !!locked || !up, run: () => this.move(names, first?.name ?? null) },
      { label: 'Move to Bottom', disabled: !!locked || !down, run: () => this.move(names, null) },
      'separator',
      ...(!all && owner && this.#host.isMod(owner) ? this.#host.showEntries(owner, 'Enter') : []),
      ...(picked.some((r) => r.plugin?.owner)
        ? [{ label: 'Reveal in File Explorer', keybinding: 'Shift+Alt+R', run: () => this.#reveal(picked) }]
        : []),
      ...said,
      copy,
    ];
  };
}

/** The names of those that are the user's to change. */
const mine = (rows: PluginRow[]) => rows.flatMap((r) => (r.plugin && !r.plugin.fixed ? [r.plugin.name] : []));
