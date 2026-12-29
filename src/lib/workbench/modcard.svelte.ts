/*
 * The Mod view (#101, #85): an installed mod beside the open tab, in the right card, so that showing a mod doesn't take the
 * user away from what they are doing. Which mod it shows (one for each game), and its files, which are the mod window's
 * (modwindow.svelte.ts) a second time. It opens only when asked for; while it is open it follows the lists' active row.
 */
import type { Entry, ModWindowTab } from '#lib/types.ts';
import { ModWindowArea, type FileClip, type ModWindowHost } from './modwindow.svelte';

export interface ModCardHost extends Omit<ModWindowHost, 'shown' | 'show' | 'hide' | 'went' | 'openText'> {
  /** The view is on the screen. */
  readonly visible: boolean;
  /** Brings the view to the screen. */
  open(): Promise<void>;
  openText(mod: string, path: string): void;
}

export class ModCard {
  /** The mod's files, and the tab that shows. */
  readonly area: ModWindowArea;
  /** The view was opened: it stays, also while there is nothing to show in it. */
  opened = $state(false);
  /** The mod it shows, by game. */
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
    const shown = () => host.visible && !!this.mod;
    this.area = new ModWindowArea(
      {
        call: host.call,
        notify: host.notify,
        ask: host.ask,
        edit: host.edit,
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
        show: () => {},
        hide: () => {},
        went: () => {},
      },
      clipboard,
    );
  }

  /** The name of the open game's mod in it. */
  get name(): string | undefined {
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
  /** What the history keeps of it ('': no mod). */
  get place(): string {
    const { name } = this;
    return name === undefined ? '' : `${this.#host.current?.game.id}|${name}`;
  }

  get tab(): ModWindowTab {
    return this.area.open.tab;
  }
  set tab(tab) {
    this.#tab = tab;
    this.area.open.tab = tab;
  }

  /** Opens the view at `mod`. */
  async show(mod: Entry) {
    await this.#host.open();
    await this.#turn(mod, false);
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

  /** Whether the mod of a {@link place} can still be shown. */
  has(place: string): boolean {
    const bar = place.lastIndexOf('|');
    const { current } = this.#host;
    if (place.slice(0, bar) !== current?.game.id) return true; // (found out as its game opens)
    return current.entries.some((e) => !e.isSeparator && e.name === place.slice(bar + 1));
  }

  /** A mod of `game` goes by another name. */
  rename(game: string, old: string, now: string) {
    if (this.#names[game] === old) this.#names = { ...this.#names, [game]: now };
  }

  /** The files follow the mod shown (also an effect's body, of its name and of the game: it can change without `put`). */
  turn() {
    const { mod, place } = this;
    if (mod && place === this.#turned) return;
    this.#turned = mod && place;
    if (!mod) return;
    const tab = this.#tab === 'nexus' && mod.nexusId == null ? 'conflicts' : this.#tab;
    this.area.turnTo(mod, tab);
    void this.area.lookAtClipboard();
  }
}
