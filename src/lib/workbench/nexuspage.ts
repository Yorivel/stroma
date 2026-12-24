/*
 * Choose Nexus Page...: a mod Stroma couldn't match with Nexus Mods (a folder put into Mods by hand, a list from another
 * manager) is given its page, and which of the page's files it is, which updates go by. Two picks one after the other,
 * as VS Code's multi-step input (quickInput's steps): the page, by a search of the catalogue or a pasted link, then the
 * file.
 */
import { shortDate } from '#lib/format.ts';
import type { Entry, GameView, ModFile, NexusCard, PickItem } from '#lib/types.ts';
import { targetOf, type Target, type Workbench } from './context';

export interface NexusPageHost extends Workbench {
  /** The open game's name on Nexus Mods. */
  readonly nexusDomain: string | null;
  /** Its catalogue as last scanned; null: not read. */
  cards(): NexusCard[] | null;
  /** Reads the catalogue, and scans it when it is stale. */
  readCards(): Promise<void>;
  /** A page's files (null: they couldn't be read). */
  filesOf(modId: number): Promise<ModFile[] | null>;
  edit(command: string, args: Record<string, unknown>, target?: Target | null): Promise<GameView | null>;
  /** The mods' pages changed: their downloads and updates are read again. */
  changed(game: string): Promise<void>;
}

/** How many mods the search shows. */
const SHOWN = 50;

/** The page a pasted link or number names; null: it is neither, or another game's link. */
export function pageIn(typed: string, domain: string): number | null {
  const [, of, id] = /nexusmods\.com\/(?:games\/)?([^/?#]+)\/mods\/(\d+)/i.exec(typed) ?? [];
  if (id) return of.toLowerCase() === domain.toLowerCase() ? Number(id) : null;
  return /^\s*\d+\s*$/.test(typed) ? Number(typed) || null : null;
}

/** The mods whose name or author has every word of `typed`, the most endorsed first. */
export function search(cards: NexusCard[], typed: string): NexusCard[] {
  const words = typed.toLowerCase().split(/\s+/).filter(Boolean);
  const found = cards.filter((c) => {
    const text = `${c.name} ${c.author ?? ''}`.toLowerCase();
    return words.every((w) => text.includes(w));
  });
  return found.sort((a, b) => b.endorsements - a.endorsements).slice(0, SHOWN);
}

export async function choosePage(host: NexusPageHost, mod: Entry): Promise<void> {
  const { nexusDomain: domain } = host;
  const target = targetOf(host.current);
  if (!domain || !target) return;
  if (!host.cards()) void host.readCards();
  const nameOf = (id: number) => host.cards()?.find((c) => c.modId === id);
  host.ask({
    title: `Nexus Page of ${mod.name} (1/2)`,
    placeholder: "Search by name, or paste the page's link",
    value: mod.name,
    noMatches: 'No matching mods. Paste the link of its page',
    find: (typed): PickItem[] => {
      const id = pageIn(typed, domain);
      const cards = id === null ? search(host.cards() ?? [], typed) : [nameOf(id)];
      return cards.map((c) => ({
        id: `${c?.modId ?? id}`,
        label: c?.name ?? `Mod ${id}`,
        description: [c?.author, `${c?.modId ?? id}`].filter(Boolean).join(', '),
        checked: (c?.modId ?? id) === mod.nexusId,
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
