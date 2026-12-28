/*
 * The Tools view's area (#65, #56; core: library/tools.rs): the game, then the programs the user runs for it, read
 * with its view as its conflicts are; which one the ▷ runs (the Tools view's and the editor title's), and running,
 * adding and changing them. The first area out of Workbench.svelte (#66).
 */
import { picks } from '#lib/picks.svelte.ts';
import { invoke } from '@tauri-apps/api/core';
import { load, READING, there, valueOf, type Loaded } from '#lib/loaded.ts';
import { tick } from 'svelte';
import { launchProblem } from '#lib/home.ts';
import type { FileView, Game, GameView, MenuEntry, PickedTool, RunningGame, Tool, ToolsList } from '#lib/types.ts';
import { baseName } from '#lib/tree.ts';
import type ToolsView from '#lib/components/ToolsView.svelte';
import { nameProblem, plural } from '#lib/format.ts';
import { targetOf, type Target, type Workbench } from './context';

/** What the Tools area needs of the workbench besides the shared context. */
export interface ToolsHost extends Workbench {
  /** The games starting or running now (a tool that sees the mods waits for its game). */
  readonly runs: RunningGame[];
  launchGame(game: Game): void;
  /** An edit of the open profile's list (its command, with the game and profile added). */
  edit(command: string, args: Record<string, unknown>, target?: Target | null): Promise<GameView | null>;
  /** Opens the Output view (a tool's notes say more there). */
  showOutput(): void;
  /** The mod open in the mod window: its programs can run or join the tools. */
  readonly openModName: string | null;
  /** Closes the mod window; whether it closed. */
  closeMod(): Promise<boolean>;
  /** Shows the Tools view. */
  showTools(): void;
}

/** `problem`'s index for a mod's program (which sees the mods); -1 is the game. */
export const MOD_PROGRAM = -2;
/** A file that is a program a tool can be. */
export const PROGRAM = /\.(exe|bat|cmd)$/i;

/** Choose Output Mod...'s entry that makes one (no mod's name has a colon). */
const NEW_MOD = ':new';

export class Tools {
  /** The open game's exe and tools. */
  list = $state<ToolsList>({ gameExe: null, tools: [], missing: [], made: [], madeInto: {} });
  /** How the reading of it stands. */
  read = $state.raw<Loaded<unknown>>(READING);
  /** What the ▷ runs: -1 the game, else a tool's index. */
  chosen = $state(-1);
  /** The view, once shown (focus, renaming a new tool in its row). */
  view = $state<ToolsView>();
  /** The editor title's chevron menu is open. */
  choicesOpen = $state(false);
  /** Whose tools `list` holds. */
  #game = '';
  /** Saves made: a read begun before one answers with the list as it was, and gives way to it. */
  #saves = 0;
  #host: ToolsHost;

  constructor(host: ToolsHost) {
    this.#host = host;
  }

  /** Reads `game`'s tools, unless the view has moved on meanwhile (`wanted` false). */
  async load(game: string, wanted: () => boolean) {
    const saves = this.#saves;
    // (another game's tools don't show, or run, meanwhile)
    if (game !== this.#game) {
      this.#game = game;
      this.chosen = -1;
      this.list = { gameExe: null, tools: [], missing: [], made: [], madeInto: {} };
      this.read = READING;
    } else if (this.read.state === 'failed') this.read = READING;
    const read = await load(
      `tools of ${game}`,
      () => invoke<ToolsList>('tools', { game }),
      () => void this.load(game, () => this.#host.current?.game.id === game),
    );
    if (!wanted() || game !== this.#game) return;
    if (saves !== this.#saves) return void (this.read = there(null)); // (what was saved shows)
    this.read = read;
    const found = valueOf(read);
    if (!found) return;
    this.list = found;
    if (this.chosen >= found.tools.length) this.chosen = -1;
  }

  /** Saves the open game's tools as they are now (renamed, reordered, added, removed). */
  async save(tools: Tool[]) {
    const current = this.#host.current;
    if (!current) return;
    const chosen = this.list.tools[this.chosen];
    const before = this.list;
    // (one renamed or given another program is looked at again when the list is next read)
    const same = (t: Tool) => before.tools.some((b) => b.name === t.name && b.exe === t.exe);
    const missing = before.missing.filter((name) => tools.some((t) => t.name === name && same(t)));
    const made = before.made.filter((name) => tools.some((t) => t.name === name && same(t)));
    this.list = { ...this.list, tools, missing, made };
    // (the chosen tool stays chosen where it moved; gone, the game is)
    this.chosen = chosen ? tools.findIndex((t) => t.name === chosen.name) : -1;
    this.#saves += 1;
    const saved = await this.#host.call<boolean>('save_tools', { game: current.game.id, tools });
    // (another game's tools may show by now)
    if (this.#host.current?.game.id !== current.game.id) return;
    if (!saved) this.list = before;
    else if (tools.some((t) => before.tools.find((b) => b.name === t.name)?.output !== t.output))
      await this.load(current.game.id, () => this.#host.current?.game.id === current.game.id); // (madeInto)
  }

  /** Why the game (-1), a tool or a mod's program ({@link MOD_PROGRAM}) can't run now, else null: a tool that sees
   *  the mods waits for the game to end (its mods are prepared again for it). */
  problem = (index: number): string | null => {
    const current = this.#host.current;
    if (!current) return null;
    const game = current.game;
    const runs = this.#host.runs;
    if (index === -1)
      return (
        launchProblem(
          game,
          runs.map((r) => r.game),
        ) ?? null
      );
    if (!game.install) return `${game.name} isn't installed on this PC`;
    const run = runs.find((r) => r.game === game.id);
    if ((index === MOD_PROGRAM || this.list.tools[index]?.seesMods) && run)
      return run.tool
        ? `${run.tool} is running with ${game.name}'s mods: another tool that sees them starts once it has ended`
        : `${game.name} is running: a tool that sees the mods starts once it has ended (or turn off Sees the Mods)`;
    return null;
  };

  name = (index: number) => (index < 0 ? (this.#host.current?.game.name ?? '') : (this.list.tools[index]?.name ?? ''));
  runLabel = (index: number) => `${index < 0 ? 'Launch' : 'Run'} ${this.name(index)}`;

  /** Runs the game (its Launch) or tool `index`, with the mods if it sees them. */
  async run(index: number) {
    const current = this.#host.current;
    if (!current) return;
    if (index < 0) return void this.#host.launchGame(current.game);
    const { game } = current;
    await this.#start(`${game.id}|${index}`, game, this.name(index), 'run_tool', { game: game.id, index });
  }

  /** Runs a program that isn't among the tools (a mod's). */
  async runProgram(tool: Tool) {
    const current = this.#host.current;
    if (!current) return;
    const { game } = current;
    await this.#start(`${game.id}|${tool.exe}`, game, tool.name, 'run_program', { game: game.id, tool });
  }

  /** The tools on their way: a second press meanwhile (a double click) starts none again. */
  #starting = new Set<string>();
  async #start(id: string, game: Game, name: string, command: string, args: Record<string, unknown>) {
    if (this.#starting.has(id)) return;
    this.#starting.add(id);
    try {
      this.#tell(game, name, await this.#host.call<string[]>(command, args));
    } finally {
      this.#starting.delete(id);
    }
  }

  /** What couldn't be used of `game`'s mods, which the tool `name` sees. */
  #tell(game: Game, name: string, notes: string[] | null) {
    if (!notes?.length) return;
    this.#host.notify(
      'warning',
      notes.length === 1
        ? `Not all of ${game.name}'s mods could be used. ${notes[0]}`
        : `${notes.length} things of ${game.name}'s mods couldn't be used. ${name} starts without them.`,
      '',
      { label: 'Show Output', run: () => this.#host.showOutput() },
    );
  }

  /** Add Tool...: one of those known for the game and installed on this PC, or a program picked from the disk. */
  add = async () => {
    const current = this.#host.current;
    if (!current) return;
    const there = (current.game.install && (await this.#installed(current.game.id))) || [];
    if (!there.length) return void this.#pick();
    this.#host.ask({
      title: 'Add Tool',
      placeholder: 'Select a tool installed on this PC, or browse for another',
      items: [
        ...there.map((t, i) => ({ id: String(i), label: t.name, icon: 'tools', description: t.exe })),
        { id: '', label: 'Browse...', icon: 'folder-opened', description: 'Choose any program' },
      ],
      onpick: (item) => void (item.id ? this.#append(there[Number(item.id)]) : this.#pick()),
    });
  };
  /** (asked past `call`: when they can't be told, the file picker has to do) */
  #installed = (game: string) => invoke<Tool[]>('installed_tools', { game }).catch(() => []);

  /** A program picked from the disk; one that isn't known is named after its file, its name then typed in its row. */
  async #pick() {
    const current = this.#host.current;
    if (!current) return;
    const picked = await this.#host.call<PickedTool | null>('pick_tool', { game: current.game.id });
    if (!picked) return;
    await this.#append(picked.tool);
    await tick();
    const index = this.list.tools.length - 1;
    if (picked.known) this.view?.reveal(index);
    else this.view?.rename(index);
  }

  /** `game`'s list of tools changed outside this view: read again when it is the one shown. */
  changed(game: string) {
    if (game === this.#game) void this.load(game, () => this.#host.current?.game.id === game);
  }

  /** An install brought known tools into `game`'s list: says which, and reads them, whichever of its profiles is open
   *  (what is saved starts from the list shown). */
  added(game: string, names: string[]) {
    this.changed(game);
    const which = names.length > 1 ? `${names.slice(0, -1).join(', ')} and ${names.at(-1)}` : names[0];
    this.#host.notify('info', `${which} ${names.length > 1 ? 'are' : 'is'} set up in Tools.`, '', {
      label: 'Show Tools',
      run: () => this.#host.showTools(),
    });
  }

  /** The open game's tools read, when `list` holds none yet or another game's: what is saved starts from them. */
  async #ready() {
    const game = this.#host.current?.game.id;
    if (game && game !== this.#game) await this.load(game, () => this.#host.current?.game.id === game);
    return !!game && game === this.#game;
  }

  /** Adds a tool at the end (its name numbered when taken) and chooses it. */
  async #append(tool: Tool) {
    if (!(await this.#ready())) return;
    const taken = (name: string) => this.list.tools.some((t) => t.name.toLowerCase() === name.toLowerCase());
    let name = tool.name;
    for (let n = 2; taken(name); n++) name = `${tool.name} ${n}`;
    const tools = [...this.list.tools, { ...tool, name }];
    await this.save(tools);
    this.chosen = tools.length - 1;
  }

  /** A program among the open mod's files (`mod`: another mod's): Run (seeing the mods, as a tool) or Add to Tools. */
  async modProgram(path: string, add: boolean, mod = this.#host.openModName) {
    const current = this.#host.current;
    if (!current || mod === null) return;
    const tool = await this.#host.call<Tool>('mod_program', { game: current.game.id, name: mod, path });
    if (!tool) return;
    if (!add) return void this.runProgram(tool);
    await this.#append(tool);
    this.#host.notify('info', `${tool.name} was added to ${current.game.name}'s tools.`, '', {
      label: 'Show Tools',
      run: () => void this.#host.closeMod().then((closed) => void (closed && this.#host.showTools())),
    });
  }

  /** Use as a Tool (#56): the mod's program joins the tools; with several, the one picked. */
  async addModTool(mod: string) {
    const game = this.#host.current?.game.id;
    const files = game && (await this.#host.call<FileView[]>('mod_files', { game, name: mod }));
    const programs = (files || []).filter((f) => !f.dir && !f.hidden && PROGRAM.test(f.path)).map((f) => f.path);
    if (programs.length < 2) {
      if (programs[0]) await this.modProgram(programs[0], true, mod);
      return;
    }
    const program = await picks.one({
      title: `Which program of ${mod} is the tool?`,
      detail: 'It joins the Tools view.',
      rows: programs.map((path) => ({ id: path, label: baseName(path), description: path })),
      accept: 'Add to Tools',
    });
    if (program) await this.modProgram(program, true, mod);
  }

  /** Unmark as Tool: the mod's programs leave the tools. */
  async removeModTools(mod: string) {
    if (!(await this.#ready())) return;
    const inMod = `mods\\${mod.toLowerCase()}\\`;
    const kept = this.list.tools.filter((t) => !t.exe.toLowerCase().startsWith(inMod));
    if (kept.length < this.list.tools.length) await this.save(kept);
  }

  change = (index: number, change: Partial<Tool>) =>
    this.save(this.list.tools.map((t, i) => (i === index ? { ...t, ...change } : t)));

  /** Its program picked again. */
  async changeProgram(index: number) {
    const current = this.#host.current;
    if (!current) return;
    const picked = await this.#host.call<PickedTool | null>('pick_tool', { game: current.game.id });
    if (!picked) return;
    const { exe, arguments: known } = picked.tool;
    // (what the user gave it stays)
    await this.change(index, { exe, arguments: this.list.tools[index].arguments || known });
  }

  /** The tool's arguments or start folder, typed (VS Code's input box). */
  edit(index: number, field: 'arguments' | 'startIn') {
    const tool = this.list.tools[index];
    if (!tool) return;
    this.#host.ask(
      field === 'arguments'
        ? {
            title: `Arguments of ${tool.name}`,
            placeholder: 'Arguments (none)',
            value: tool.arguments,
            prompt:
              "As typed after the program in a command prompt; quotes keep spaces together, %GAME% is the game's folder, %MODS% that of its mods.",
            onsubmit: (value) => void this.change(index, { arguments: value }),
          }
        : {
            title: `Start Folder of ${tool.name}`,
            placeholder: "The program's own folder",
            value: tool.startIn,
            prompt:
              "Where it starts. %GAME%\\... is in the game's folder, a relative path in the game's library folder; empty: the program's own folder.",
            onsubmit: (value) => void this.change(index, { startIn: value }),
          },
    );
  }

  /** Choose Output Mod... (#56): where what the tool writes goes, Game Output, one of the mods, or a new one of its own. */
  chooseOutput = (index: number) => {
    const tool = this.list.tools[index];
    const current = this.#host.current;
    if (!tool || !current) return;
    const mods = current.entries.filter((e) => !e.isSeparator);
    const own = `${tool.name} Output`;
    const target = targetOf(current);
    const fresh =
      !this.#host.runs.some((r) => r.game === current.game.id) &&
      !nameProblem(
        'mod',
        own,
        mods.map((e) => e.name),
      );
    this.#host.ask({
      title: `Output of ${tool.name}`,
      placeholder: 'Select where what it writes goes',
      items: [
        { id: '', label: 'Game Output', description: 'As the game: Stroma collects it there' },
        ...(fresh ? [{ id: NEW_MOD, label: `New Mod: ${own}`, description: 'To turn its work on and off' }] : []),
        ...mods.map((e) => ({ id: e.name, label: e.name })),
      ],
      active: tool.output ?? '',
      onpick: async (item) => {
        if (item.id === NEW_MOD && !(await this.#host.edit('new_mod', { name: own, above: null }, target))) return;
        // (the tools may have changed, or another game be open, by the time the mod is made)
        const at = this.list.tools.findIndex((t) => t.name === tool.name);
        if (at >= 0 && this.#host.current?.game.id === current.game.id)
          await this.change(at, { output: item.id === NEW_MOD ? own : item.id || undefined });
      },
    });
  };

  /** The mod that the finished mod of `tool` becomes, and whether that is there, to be replaced. */
  #madeInto(tool: string) {
    const own = this.list.madeInto[tool] ?? `${tool} Output`;
    const there = this.#host.current?.entries.find((e) => !e.isSeparator && e.name.toLowerCase() === own.toLowerCase());
    return { name: there?.name ?? own, there: !!there };
  }

  /** What puts the finished mod that `tool` of the open game made in its own folder among the mods. */
  madeEntry(tool: string): { label: string; run: () => void } {
    const target = targetOf(this.#host.current);
    const { name, there } = this.#madeInto(tool);
    return {
      label: there ? `Update '${name}'` : 'Make a Mod',
      run: () => void this.#takeMade(tool, name, target),
    };
  }
  async #takeMade(tool: string, name: string, target: Target | null) {
    const view = await this.#host.edit('take_tool_mod', { tool, name }, target);
    if (!target) return;
    await this.load(target.game, () => this.#host.current?.game.id === target.game);
    if (view) this.#host.notify('info', `What ${tool} made is the mod '${name}' now.`, '', undefined, [name]);
  }

  /** A tool ended and left a mod of `files` files in its own folder, where the game never gets it; `without` the file
   *  that only a finished run leaves. */
  toldMade(game: string, tool: string, files: number, without: string | null = null) {
    const here = this.#host.current?.game.id === game;
    const { name, there } = this.#madeInto(tool);
    this.#host.notify(
      without ? 'warning' : 'info',
      without
        ? `${tool} doesn't seem to have finished: ${without} isn't among the ${plural(files, 'file')} it made.`
        : `${tool} made ${plural(files, 'file')}. The game gets them once they are a mod.`,
      without
        ? `Its own log says why. Better run it again ${here && there ? `before they take the place of what is in '${name}'` : 'first'}.`
        : here && there
          ? `They take the place of what is in '${name}'.`
          : '',
      here ? this.madeEntry(tool) : undefined,
    );
  }

  /** Tools: Select and Run...: the game and its tools in the quick pick; the one picked is chosen and runs. */
  selectAndRun() {
    if (!this.#host.current) return;
    this.#host.ask({
      placeholder: 'Select what to run',
      items: [-1, ...this.list.tools.map((_, i) => i)].map((i) => ({
        id: String(i),
        label: this.name(i),
        icon: i < 0 ? 'game' : 'tools',
        description: i < 0 ? (this.list.gameExe ?? undefined) : this.list.tools[i].exe,
      })),
      active: String(this.chosen),
      onpick: (item) => {
        this.chosen = Number(item.id);
        const cannot = this.problem(this.chosen);
        if (!cannot) void this.run(this.chosen);
        else this.#host.notify('info', cannot);
      },
    });
  }

  /** The menu of what to run (the Tools view's dropdown, the editor title's chevron): ticked, the one chosen. */
  choices = (): MenuEntry[] => [
    ...[-1, ...this.list.tools.map((_, i) => i)].map((i): MenuEntry => ({
      label: this.name(i),
      checked: i === this.chosen,
      run: () => (this.chosen = i),
    })),
    'separator',
    { label: 'Add Tool...', run: () => void this.add() },
  ];
}
