/**
 * What LOOT's masterlist says of the plugins that are on (core: loot/mod.rs): in words for the Plugins view, and as the
 * blocks of the LOOT's Messages tab (LootMessages.svelte, Markdown.svelte). Pure functions (loot.test.ts).
 */
import { plural } from './format.ts';
import { inline, plainText, type Block, type Inline } from './markdown.ts';

/** Something said, in Markdown; how much it matters is the list's. */
export interface LootMessage {
  kind: 'error' | 'warn' | 'say';
  text: string;
}

/** Core: commands/plugin_list.rs `AdviceView`. */
export interface LootAdvice {
  /** Of the whole setup. */
  general: LootMessage[];
  /** Of each plugin there is something to say about, in their order; what matters most comes first. */
  plugins: [string, LootMessage[]][];
  /** When the list last changed here, in seconds since 1970. */
  since: number | null;
  /** Why a newer list couldn't be fetched: this is the last one that came. */
  failed: string | null;
}

/** Where a link of the tab goes. */
export type LootLink = { to: 'plugin' | 'mod'; name: string } | { to: 'again' };
const address = (link: LootLink) => JSON.stringify(link);
export const linkOf = (href: string) => JSON.parse(href) as LootLink;

const matters = (m: LootMessage) => m.kind !== 'say';
/** The messages that ask for something to be done, as plain text. */
export const toDo = (messages: LootMessage[] = []): string[] =>
  messages.filter(matters).map((m) => plainText(inline(m.text)));

/** What the Plugins view says of it; null: nothing. */
export function inShort({ general, plugins }: LootAdvice): string | null {
  const look = plugins.filter(([, messages]) => messages.some(matters)).length;
  if (look) return `LOOT: ${plural(look, 'plugin')} ${look === 1 ? 'needs' : 'need'} a look`;
  const notes = plugins.reduce((sum, [, messages]) => sum + messages.length, general.length);
  return notes ? `LOOT: ${plural(notes, 'message')}` : null;
}

const text = (text: string): Inline => ({ kind: 'text', text });
const link = (label: string, to: LootLink): Inline => ({ kind: 'page', text: label, href: address(to) });
const WORDS = { error: 'Error', warn: 'Warning' };

const said = (messages: LootMessage[]): Block => ({
  kind: 'list',
  items: messages.map(({ kind, text: markdown }) => ({
    text:
      kind === 'say'
        ? inline(markdown)
        : [{ kind: 'bold', text: [text(WORDS[kind])] }, text(': '), ...inline(markdown)],
    items: [],
  })),
});

/** The tab's blocks for the plugins of `profile`; `ownerOf`: the mod a plugin is of, when it can be shown; `checking`: a
 *  newer list is being asked for. */
export function lootBlocks(
  { general, plugins, since, failed }: LootAdvice,
  profile: string,
  ownerOf: (plugin: string) => string | null,
  checking = false,
): Block[] {
  const of = (some: [string, LootMessage[]][]) =>
    some.flatMap(([name, messages]): Block[] => {
      const owner = ownerOf(name);
      return [
        {
          kind: 'heading',
          level: 3,
          text: [
            link(name, { to: 'plugin', name }),
            ...(owner ? [text(' of '), link(owner, { to: 'mod', name: owner })] : []),
          ],
        },
        said(messages),
      ];
    });
  const under = (label: string, blocks: Block[]): Block[] =>
    blocks.length ? [{ kind: 'heading', level: 2, text: [text(label)] }, ...blocks] : [];
  const look = plugins.filter(([, messages]) => messages.some(matters));
  const notes = plugins.filter(([, messages]) => !messages.some(matters));
  const from = since ? ` Its list is from ${new Date(since * 1000).toLocaleString()}.` : '';
  return [
    {
      kind: 'paragraph',
      text: [
        text(`What LOOT's team knows of the plugins that are on in '${profile}'.${from} `),
        checking ? text('Checking for a newer one...') : link('Check for a Newer List', { to: 'again' }),
      ],
    },
    ...(failed
      ? [
          {
            kind: 'hint' as const,
            style: 'warning',
            blocks: [
              {
                kind: 'paragraph' as const,
                text: [text(`A newer list couldn't be fetched, so this is the last one that came: ${failed}`)],
              },
            ],
          },
        ]
      : []),
    ...under('Needs a Look', of(look)),
    ...under('For All Plugins', general.length ? [said(general)] : []),
    ...under('Good to Know', of(notes)),
    ...(general.length || plugins.length
      ? []
      : [{ kind: 'paragraph' as const, text: [text('It has nothing to say of them.')] }]),
  ];
}
