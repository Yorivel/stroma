/*
 * Choose Nexus Page...: a mod Stroma couldn't match with Nexus Mods (a folder put into Mods by hand, a list from another
 * manager) is given its page, and which of the page's files it is, which updates go by. Two picks one after the other,
 * as VS Code's multi-step input (quickInput's steps): the page, by a search on Nexus Mods or a pasted link, then the
 * file.
 */
import { shortDate } from '#lib/format.ts';
import { NEXUS_PAGE } from '#lib/pages.ts';
import type { Entry, GameView, ModFile, PickItem } from '#lib/types.ts';
import { tooShort, wordsOf } from './browse.svelte';
import { targetOf, type Target, type Workbench } from './context';
import { cardsOf, type NexusLists, type Question } from './nexuslists.svelte';

export interface NexusPageHost extends Workbench {
  /** The open game's name on Nexus Mods. */
  readonly nexusDomain: string | null;
  /** The mods as Nexus Mods answers, a list for each search. */
  readonly lists: NexusLists;
  /** Whether the account shows adult content. */
  readonly adultShown: boolean;
  /** A page's files (null: they couldn't be read). */
  filesOf(modId: number): Promise<ModFile[] | null>;
  edit(command: string, args: Record<string, unknown>, target?: Target | null): Promise<GameView | null>;
  /** The mods' pages changed: their downloads and updates are read again. */
  changed(game: string): Promise<void>;
}

/** How many mods the search shows. */
const SHOWN = 50;
/** Nexus Mods is asked once the typing stops for this long (ms). */
const PAUSE = 300;

/** The page a pasted link or number names; null: it is neither, or another game's link. */
export function pageIn(typed: string, domain: string): number | null {
  const [, of, id] = /nexusmods\.com\/(?:games\/)?([^/?#]+)\/mods\/(\d+)/i.exec(typed) ?? [];
  if (id) return of.toLowerCase() === domain.toLowerCase() ? Number(id) : null;
  return /^\s*\d+\s*$/.test(typed) ? Number(typed) || null : null;
}

/** What Nexus Mods is asked for `typed`: the page of that number or link, else the mods with its words, the most endorsed
 *  first. */
function questionFor(host: NexusPageHost, typed: string, domain: string): Question {
  const id = pageIn(typed, domain);
  if (id !== null) return { only: [id], sort: 'endorsements' };
  return { search: wordsOf(typed).join(' '), hideAdult: !host.adultShown, sort: 'endorsements' };
}

export async function choosePage(host: NexusPageHost, mod: Entry): Promise<void> {
  const { nexusDomain: domain } = host;
  const target = targetOf(host.current);
  if (!domain || !target) return;
  const { game } = target;
  const keyOf = (question: Question) => `page|${JSON.stringify(question)}`;
  const listFor = (typed: string) => host.lists.of(game, keyOf(questionFor(host, typed, domain)));
  /** Asks for the mods of what is typed. */
  const look = (typed: string) => {
    const question = questionFor(host, typed, domain);
    if (!tooShort(typed) || question.only) host.lists.need(game, keyOf(question), () => question, 0, NEXUS_PAGE, true);
  };
  let typing: ReturnType<typeof setTimeout> | undefined;
  /** What is typed now, as the list below goes by it. */
  let now = mod.name;
  look(now);
  const isReading = () => {
    const list = listFor(now);
    return !tooShort(now) && (!list || list.reading.length > 0);
  };
  host.ask({
    title: `Nexus Page of ${mod.name} (1/2)`,
    placeholder: "Search by name, or paste the page's link",
    value: mod.name,
    ontype: (typed) => {
      clearTimeout(typing);
      typing = setTimeout(() => look(typed), PAUSE);
    },
    noMatches: () => {
      const link = 'Paste the link of its page';
      if (tooShort(now)) return `Type at least two letters of a word. ${link}`;
      if (listFor(now)?.failed) return `Nexus Mods couldn't be asked: ${listFor(now)!.failed}. ${link}`;
      return isReading() ? 'Looking on Nexus Mods...' : `No matching mods. ${link}`;
    },
    busy: isReading,
    find: (typed): PickItem[] => {
      now = typed;
      const id = pageIn(typed, domain);
      const found = cardsOf(listFor(typed), 0, SHOWN);
      // (a page that isn't listed, or isn't read yet, can be picked by its number)
      if (id !== null && !found.length)
        return [{ id: `${id}`, label: `Mod ${id}`, description: `${id}`, checked: id === mod.nexusId }];
      return found.map((c) => ({
        id: `${c.modId}`,
        label: c.name,
        description: [c.author, `${c.modId}`].filter(Boolean).join(', '),
        checked: c.modId === mod.nexusId,
      }));
    },
    onpick: (page) => void chooseFile(host, mod, target, { id: Number(page.id), name: page.label }),
  });
}

async function chooseFile(host: NexusPageHost, mod: Entry, target: Target, page: { id: number; name: string }) {
  const set = async (file?: ModFile) => {
    const args = { name: mod.name, nexusId: page.id, fileId: file?.fileId ?? null, version: file?.version ?? null };
    if (!(await host.edit('set_nexus_page', args, target))) return;
    host.notify(
      'info',
      `'${mod.name}' is '${page.name}' on Nexus Mods now.${file ? '' : ' Its updates show once its file is known.'}`,
    );
    await host.changed(target.game);
  };
  const files = (await host.filesOf(page.id))?.filter((f) => !['REMOVED', 'DELETED'].includes(f.category)) ?? [];
  if (!files.length) return set();
  // (the version it is said to have: most likely that file)
  const likely = files.find((f) => mod.version !== null && f.version === mod.version);
  const sorted = files.sort((a, b) => b.date - a.date);
  host.ask({
    title: `Nexus Page of ${mod.name} (2/2)`,
    placeholder: `Which file of ${page.name} is installed?`,
    noMatches: 'No matching files',
    matchOnDescription: true,
    active: `${(likely ?? sorted[0]).fileId}`,
    items: [
      ...sorted.map((f) => ({
        id: `${f.fileId}`,
        label: f.name,
        description: [f.version, shortDate(f.date)].filter(Boolean).join(', '),
      })),
      { id: '', label: "I Don't Know", description: 'Its updates are not shown', separator: '' },
    ],
    onpick: ({ id }) => void set(files.find((f) => `${f.fileId}` === id)),
  });
}
