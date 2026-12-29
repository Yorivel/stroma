/*
 * Downloads and installs that failed on their way into a mod list (#125): each keeps a row where the mod would be, with
 * why, until it is tried again or removed there. Its notification says the same, but goes away. Kept until Stroma
 * closes. An update has none (its mod has a row), nor has a collection's file (the collection says it).
 */
import type { ListPlace } from '#lib/types.ts';
import type { Target } from './context';
import type { About } from './operations.svelte';

export interface Failure {
  key: string;
  target: Target;
  name: string;
  /** Where in the list it was to go: the end unless given. */
  place?: ListPlace;
  /** "Couldn't download: the server doesn't answer". */
  why: string;
  /** What it is, for the attempt that takes the row's place. */
  files: string[];
  modIds: number[];
  fileIds: number[];
  retry?: () => void;
}

const shares = <T>(a: T[], b: T[] = []) => a.some((one) => b.includes(one));

export class Failures {
  all = $state.raw<Failure[]>([]);
  #count = 0;

  add(failure: Omit<Failure, 'key'>) {
    this.begun({ ...failure, game: failure.target.game });
    this.all = [...this.all, { ...failure, key: `failed-${++this.#count}` }];
  }

  /** The same file is downloaded or installed again: that has the row now. */
  begun({ game, files, fileIds }: Pick<About, 'game' | 'files' | 'fileIds'>) {
    this.#drop((f) => f.target.game === game && (shares(f.files, files) || shares(f.fileIds, fileIds)));
  }

  /** The mod's page was opened to download it anew. */
  awaits(game: string, modId: number) {
    this.#drop((f) => f.target.game === game && f.modIds.includes(modId));
  }

  remove = (key: string) => this.#drop((f) => f.key === key);

  /** The game's id or the profile's name is another now, or it is gone: what would be tried again names the old one. */
  forget(game: string, profile?: string) {
    this.#drop((f) => f.target.game === game && (profile === undefined || f.target.profile === profile));
  }

  #drop(which: (f: Failure) => boolean) {
    if (this.all.some(which)) this.all = this.all.filter((f) => !which(f));
  }
}
