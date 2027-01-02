/*
 * The Mod view (#101, #85): an installed mod beside the open tab, in the right card, so that showing a mod doesn't take the
 * user away from what they are doing. Which mod it shows (one for each game), and its files, which are the mod window's
 * (modwindow.svelte.ts) a second time. A download that isn't installed has its page in it as well, and Game Output (#130). It opens only when asked for; while it is open it follows the lists' active row.
 */
import type { Entry, ModWindowTab } from '#lib/types.ts';
import { ModWindowArea, type FileClip, type ModWindowHost } from './modwindow.svelte';

export interface ModCardHost extends Omit<ModWindowHost, 'shown'> {
  /** The view is on the screen. */
  readonly visible: boolean;
  /** Brings the view to the screen. */
  open(): Promise<void>;
  /** Whether the download or page with this key is still known. */
  hasPage(key: string): boolean;
  /** Previous or Next went to a mod: the list follows. */
  went(mod: Entry): void;
}

/** Before the key of a download that isn't installed, where a mod's name stands (no name has a colon). */
const PAGE = 'page:';
/** What stands there for Game Output's page. */
const OUTPUT = 'output:';

export class ModCard {
  /** The mod's files, and the tab that shows. */
  readonly area: ModWindowArea;
  /** The view was opened: it stays, also while there is nothing to show in it. */
  opened = $state(false);
  /** The mod it shows, or the page ({@link PAGE}), by game. */
  #names = $state<Record<string, string>>({});
  /** The tab the user chose, kept from mod to mod. */
  #tab: ModWindowTab = 'conflicts';
  /** The mod shows only because the selection went to it. */
  passing = false;
  /** The {@link place} the files are of. */
  #turned: string | undefined;
  #host: ModCardHost;

  constructor(host: ModCardHost, clipboard: FileClip) {
    this.#host = host;
    const shown = () => host.visible && (!!this.mod || this.output);
    this.area = new ModWindowArea(
      {
        call: host.call,
        notify: host.notify,
        ask: host.ask,
        edit: host.edit,
        lock: host.lock,
        unsavedTab: host.unsavedTab,
        opened: host.opened,
        openText: host.openText,
        get current() {
          return host.current;
        },
        get running() {
          return host.running;
        },
        get tools() {
          return host.tools;
        },
        get shown() {
          return shown();
        },
      },
      clipboard,
    );
  }

  /** The name of the open game's mod in it. */
  get name(): string | undefined {
    return this.page === undefined && !this.output ? this.#shown : undefined;
  }
  /** It shows Game Output's page. */
  get output(): boolean {
    return this.#shown === OUTPUT;
  }
  /** The key of the download whose page it shows instead. */
  get page(): string | undefined {
    const shown = this.#shown;
    return shown?.startsWith(PAGE) ? shown.slice(PAGE.length) : undefined;
  }
  get #shown(): string | undefined {
    const game = this.#host.current?.game.id;
    return game === undefined ? undefined : this.#names[game];
  }
  /** That mod as the list has it; undefined: none, or it is gone. */
  mod = $derived.by((): Entry | undefined => {
    const { name } = this;
    const named = (is: string) => this.#host.current?.entries.find((e) => !e.isSeparator && e.name === is);
    if (name === undefined) return undefined;
    return named(name) ?? (this.renaming?.old === name ? named(this.renaming.now) : undefined);
  });
  /** A mod's new name while it is being given: the list has it a moment before `rename`, and the view stays meanwhile. */
  renaming = $state.raw<{ old: string; now: string } | null>(null);
  /** What the history keeps of it ('': nothing). */
  get place(): string {
    const shown = this.#shown;
    return shown === undefined ? '' : `${this.#host.current?.game.id}|${shown}`;
  }

  get tab(): ModWindowTab {
    return this.area.open.tab;
  }
  set tab(tab) {
    // (the one tab that only one mod has)
    if (tab !== 'reshade') this.#tab = tab;
    this.area.open.tab = tab;
  }

  /** Opens the view at `mod`, at a tab when one is asked for (the user's own choice stays for the next mod); whether it
   *  shows: text that isn't saved can keep the one before. */
  async show(mod: Entry, tab?: ModWindowTab): Promise<boolean> {
    await this.#host.open();
    await this.#turn(mod, false);
    if (mod.name !== this.name) return false;
    if (tab) this.area.open.tab = tab;
    return true;
  }

  /** Where its mod is among `shown`, the mods as the list shows them (those of the profile when it isn't in there), for
   *  Previous and Next while the page has the list's place. */
  navigation(shown: Entry[]): { current: number; total: number; go: (to: number) => void } | undefined {
    const { mod } = this;
    if (!mod) return undefined;
    const at = (list: Entry[]) => list.findIndex((e) => e.name === mod.name);
    const mods = at(shown) >= 0 ? shown : (this.#host.current?.entries.filter((e) => !e.isSeparator) ?? []);
    const go = async (to: Entry) => {
      await this.#turn(to, false);
      if (this.name === to.name) this.#host.went(to);
    };
    return { current: at(mods), total: mods.length, go: (to) => mods[to] && void go(mods[to]) };
  }

  /** Shows the page of a download that isn't installed; `passing`: the selection went to it, and only an open view follows.
   *  Whether it shows. */
  async showPage(key: string, passing = false): Promise<boolean> {
    if (!passing) await this.#host.open();
    else if (!this.opened || !this.#host.visible) return false;
    const game = this.#host.current?.game.id;
    if (!game) return false;
    if (key === this.page) return true;
    if (!(await this.area.canLeave()) || game !== this.#host.current?.game.id) return false;
    this.passing = passing;
    this.put(`${game}|${PAGE}${key}`);
    return true;
  }

  /** The mod of the page it shows was installed: the page goes on as the mod's, still at Nexus Mods (#144). */
  installed(mod: Entry) {
    const game = this.#host.current?.game.id;
    if (!game || this.page === undefined) return;
    this.put(`${game}|${mod.name}`);
    if (mod.nexusId != null) this.area.open.tab = 'nexus';
  }

  /** Opens Game Output's page, or an open view follows the selection to it (`passing`); whether it shows. */
  async showOutput(passing = false, tab?: ModWindowTab): Promise<boolean> {
    if (!passing) await this.#host.open();
    else if (!this.opened || !this.#host.visible) return false;
    const game = this.#host.current?.game.id;
    if (!game) return false;
    if (!this.output) {
      if (!(await this.area.canLeave()) || game !== this.#host.current?.game.id) return false;
      this.passing = passing;
      this.put(`${game}|${OUTPUT}`);
    }
    if (tab) this.area.open.tab = tab;
    return true;
  }

  /** The selection went to `mod`: an open view follows. */
  async follow(mod: Entry | undefined) {
    if (mod && this.opened && this.#host.visible && mod.name !== this.name) await this.#turn(mod, true);
  }

  async #turn(mod: Entry, passing: boolean) {
    const game = this.#host.current?.game.id;
    if (!game || (mod.name === this.name && this.area.open.name === mod.name)) return;
    // (notes just typed are saved first)
    if (!(await this.area.canLeave()) || game !== this.#host.current?.game.id) return;
    this.passing = passing;
    this.put(`${game}|${mod.name}`);
  }

  /** Shows what {@link place} said ('': no mod any more); what was open has been left. */
  put(place: string) {
    const bar = place.lastIndexOf('|');
    const game = bar < 0 ? this.#host.current?.game.id : place.slice(0, bar);
    if (game === undefined) return;
    const { [game]: _, ...others } = this.#names;
    this.#names = place ? { ...others, [game]: place.slice(bar + 1) } : others;
    // (its files in the same step: the view would come up with those of the mod before, and break as they go)
    this.turn();
  }

  /** Whether what a {@link place} says can still be shown. */
  has(place: string): boolean {
    const bar = place.lastIndexOf('|');
    const { current } = this.#host;
    if (place.slice(0, bar) !== current?.game.id) return true; // (found out as its game opens)
    const shown = place.slice(bar + 1);
    if (shown === OUTPUT) return true;
    if (shown.startsWith(PAGE)) return this.#host.hasPage(shown.slice(PAGE.length));
    return current.entries.some((e) => !e.isSeparator && e.name === shown);
  }

  /** A mod of `game` goes by another name. */
  rename(game: string, old: string, now: string) {
    if (this.#names[game] === old) this.#names = { ...this.#names, [game]: now };
  }

  /** The files follow the mod shown (also an effect's body, of its name and of the game: it can change without `put`). */
  turn() {
    const { mod, output, place } = this;
    if ((mod || output) && place === this.#turned) return;
    this.#turned = mod || output ? place : undefined;
    if (output) return this.area.turnTo(null, 'files');
    if (!mod) return;
    const tab = this.#tab === 'nexus' && mod.nexusId == null ? 'conflicts' : this.#tab;
    this.area.turnTo(mod, mod.reshade ? 'reshade' : tab);
    void this.area.lookAtClipboard();
  }
}
