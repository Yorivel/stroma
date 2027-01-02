import { readdirSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import {
  anchorOf,
  findInGuide,
  GUIDE_ROW,
  guideCrumbs,
  guidePage,
  guidePicture,
  linkedPlace,
  placeParts,
  readGuide,
  searchGuide,
} from './guide';
import { parse, plainText, type Block, type Inline } from './markdown';

/**
 * What the guide has in bold that is no name in Stroma: the start of a line that explains itself, a name in a game or another program.
 * A new one that isn't a button, view, menu or setting goes here; one that is has to be called as the program calls it.
 */
const NOT_NAMES = new Set([
  'A .zip dropped here',
  'A drive you plug in',
  'A new PC',
  'BodySlide Output',
  'Check the flags',
  'Exit TexGen',
  "Files in the game's own folder",
  'Find a part',
  'Going back',
  'Green',
  'How to make it happen again',
  'Key Bindings',
  'New Game',
  'Online games',
  "One file of Stroma's may stay in the game's folder",
  'Saves made with mods may not load without them',
  'Static Mesh Improvement Mod',
  'Still on your PC',
  'the lower mod wins',
  'Untick',
  'User Content',
  'Yellow',
  "You add a mod that isn't in it",
  'You update or remove a mod that is in it',
  'Your list stays as it is',
  'Your mods in Stroma always win',
  'Your save or settings',
  'needs the .ucas and the .utoc',
]);

const FILES = {
  'SUMMARY.md':
    '# Table of contents\n\n- [Home](README.md)\n- [Setup](start/setup.md)\n- [Mods](mods/README.md)\n  - [Conflicts](mods/conflicts.md)\n',
  'README.md': '---\ndescription: All of it\n---\n\n# Stroma\n\nHello.\n',
  'start/setup.md':
    "---\ndescription: The first mod\n---\n\n# Setup\n\n## 1. Install it\n\nRun **StromaSetup.exe**.\n\n## What Doesn't Matter\n\nNothing about conflicts.\n",
  'mods/README.md': '# Mods\n\n{% content-ref url="conflicts.md" %}\n[Conflicts](conflicts.md)\n{% endcontent-ref %}\n',
  'mods/conflicts.md':
    '---\ndescription: Who wins\n---\n\n# Conflicts\n\nTwo mods.\n\n## Change Who Wins\n\nMove it below.\n',
};
const parts = readGuide(FILES);
const found = (typed: string) => searchGuide(parts, typed).map((p) => p.section ?? p.page);

describe('the guide', () => {
  it('has its pages and sections in the order of its contents', () => {
    expect(parts.map((p) => p.place)).toEqual([
      'README.md',
      'start/setup.md',
      'start/setup.md#id-1.-install-it',
      'start/setup.md#what-doesnt-matter',
      'mods/README.md',
      'mods/conflicts.md',
      'mods/conflicts.md#change-who-wins',
    ]);
  });

  it('follows links from page to page', () => {
    expect(linkedPlace('play/launch.md', '../mods/install.md#x')).toBe('mods/install.md#x');
    expect(linkedPlace('README.md', 'mods/README.md')).toBe('mods/README.md');
    expect(linkedPlace('mods/install.md', '#x')).toBe('mods/install.md#x');
  });

  it('finds what is called so before what only mentions it, each page once', () => {
    expect(found('conflicts')).toEqual(['Conflicts', "What Doesn't Matter"]);
    expect(found('change wins')).toEqual(['Change Who Wins']);
    expect(found('stromasetup')).toEqual(['1. Install it']);
  });

  it('gives beside other rows only what is called so, else the one that says most of it', () => {
    const few = (typed: string) => searchGuide(parts, typed, true).map((p) => p.section ?? p.page);
    expect(few('conflicts')).toEqual(['Conflicts']);
    expect(few('stromasetup')).toEqual(['1. Install it']);
  });

  it('puts what is called just that before what only has it in its name', () => {
    const tools = readGuide({
      'SUMMARY.md': "- [Skyrim's Tools](skyrim/tools.md)\n- [Tools](play/tools.md)\n",
      'skyrim/tools.md': "# Skyrim's Tools\n\nTools, tools and tools.\n",
      'play/tools.md': '# Tools\n\nPrograms.\n',
    });
    expect(searchGuide(tools, 'tools').map((p) => p.page)).toEqual(['Tools', "Skyrim's Tools"]);
  });

  it('wants every word, at a start of one', () => {
    expect(found('conflicts nowhere')).toEqual([]);
    expect(found('onflicts')).toEqual([]);
    expect(found('(')).toEqual([]);
  });

  it('lists its pages while nothing is typed', () => {
    expect(found('')).toEqual(['Home', 'Setup', 'Mods', 'Conflicts']);
  });
});

describe("Stroma's own guide", () => {
  it('is all in, every page of its contents read', () => {
    const contents = import.meta.glob<string>('/guide/SUMMARY.md', { eager: true, query: '?raw', import: 'default' });
    const listed = Object.values(contents)[0].match(/\]\(.+\.md\)/g);
    expect(findInGuide('')).toHaveLength(listed?.length ?? -1);
  });

  it.each([
    ['conflict', 'mods/conflicts.md'],
    ['vortex', 'start/coming-from.md'],
    ['put back', 'play/clean-folder.md'],
    ['own saves', 'play/profiles.md'],
    ['separators', 'mods/mod-list.md'],
    ['skse', 'games/skyrim/README.md'],
    ['loot', 'games/skyrim/tools.md'],
    ['redmod', 'games/cyberpunk-2077/frameworks.md'],
    ['shortcuts', 'setup/window.md'],
    ['backup', 'setup/storage.md'],
    ['premium', 'nexus/downloads.md'],
    ['ban', 'play/outside.md'],
    ['uninstall', 'setup/update-uninstall.md'],
    // (what these were called before 0.66)
    ['vanilla', 'play/launch.md'],
    ['fix files', 'mods/fix-files.md'],
    ['disable', 'mods/mod-list.md'],
    ['mark as tool', 'play/tools.md'],
    ['choose nexus page', 'mods/update.md'],
    ['forget library', 'setup/storage.md'],
  ])('answers "%s" with %s among the first three', (typed, page) => {
    const first = findInGuide(typed).slice(0, 3);
    expect(first.map((r) => r.id.slice(GUIDE_ROW.length).split('#')[0])).toContain(page);
  });

  it("answers a game's name with its guide first", () => {
    for (const [typed, folder] of [
      ['skyrim', 'skyrim'],
      ['cyberpunk', 'cyberpunk-2077'],
      ['crimson', 'crimson-desert'],
      ['witcher', 'the-witcher'],
    ])
      expect(findInGuide(typed, true)[0].id).toBe(`${GUIDE_ROW}games/${folder}/README.md`);
  });

  const files = findInGuide('').map((row) => row.id.slice(GUIDE_ROW.length));

  it.each(files)('%s shows whole: every link and picture leads somewhere, no mark is left over', (file) => {
    const wrong: string[] = [];
    const runs = (list: Inline[]) => {
      for (const run of list) {
        if (run.kind === 'page') follow(run.href);
        else if (run.kind === 'bold' || run.kind === 'slanted') runs(run.text);
        else if (run.kind === 'text' && /\*\*|`|\]\(|\{%|<\/?[a-z]+>|^#+ /.test(run.text)) wrong.push(run.text);
      }
    };
    const follow = (href: string) => {
      const [page, anchor] = placeParts(linkedPlace(file, href));
      const text = guidePage(page);
      const names = [...(text ?? '').matchAll(/^#+ (.+)$/gm)].map((m) => anchorOf(m[1]));
      if (!text || (anchor && !names.includes(anchor))) wrong.push(href);
    };
    const read = (blocks: Block[]) => {
      for (const block of blocks) {
        if (block.kind === 'heading' || block.kind === 'paragraph') runs(block.text);
        else if (block.kind === 'list') block.items.forEach((item) => runs(item.text));
        else if (block.kind === 'table') [block.head, ...block.rows].flat().forEach(runs);
        else if (block.kind === 'hint' || block.kind === 'fold') read(block.blocks);
        else if (block.kind === 'pages') block.links.forEach((link) => follow(link.href));
        else if (block.kind === 'picture' && !guidePicture(file, block.src)) wrong.push(block.src);
      }
    };
    read(parse(guidePage(file)!));
    expect(wrong).toEqual([]);
  });

  const sources = (folder: string) =>
    readdirSync(folder, { recursive: true, encoding: 'utf8' })
      .filter((file) => /\.(ts|svelte|rs|toml|iss|isl)$/.test(file) && !file.includes('.test.'))
      .map((file) => readFileSync(`${folder}/${file}`, 'utf8'));

  it('names buttons, menus and settings as the program does', () => {
    const program = ['src', 'src-tauri/src', 'src-tauri/plugins', 'src-tauri/game-api', 'tools/release']
      .flatMap(sources)
      .join('\n')
      .replace(/\\(['"])/g, '$1')
      .replace(/&amp;/g, '&')
      .replace(/&(?=\w)/g, '');
    const inBold = (list: Inline[]): string[] =>
      list.flatMap((run) =>
        run.kind === 'bold' ? [plainText(run.text)] : run.kind === 'slanted' ? inBold(run.text) : [],
      );
    const read = (blocks: Block[]): string[] =>
      blocks.flatMap((block) => {
        if (block.kind === 'heading' || block.kind === 'paragraph') return inBold(block.text);
        if (block.kind === 'list') return block.items.flatMap((item) => inBold(item.text));
        if (block.kind === 'table') return [block.head, ...block.rows].flat().flatMap(inBold);
        // (an example names mods, and its buttons are named above it too)
        if (block.kind === 'fold') return plainText(block.summary) === 'Example' ? [] : read(block.blocks);
        return block.kind === 'hint' ? read(block.blocks) : [];
      });
    // (made of parts: `Keep ${them} Aside`, and the setup's `Open links with %1`)
    const made = [...program.matchAll(/`([^`\n]*\$\{[^`\n]*)`|^\w+=(.*%\d.*)$/gm)]
      .map((found) => (found[1] ?? found[2]).replace(/\$\{[^}]*$/, '').split(/\$\{[^}]*\}|%\d/))
      .filter((parts) => parts.join('').trim().length > 6)
      .map((parts) => new RegExp(`^${parts.map((part) => part.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('.+')}`));
    const has = (name: string) => program.includes(name) || made.some((form) => form.test(name));
    const unknown = files
      .filter((file) => !/changelog|versions/.test(file))
      .flatMap((file) => read(parse(guidePage(file)!)).map((name) => ({ file, name: name.replace(/:$/, '') })))
      // (a sentence in bold isn't a name; `Mods: Turn On New Mods` is a setting with its group)
      .filter(({ name }) => !/^"|[.?!,]$/.test(name.replace('...', '')) && !NOT_NAMES.has(name))
      .filter(({ name }) => !name.split(' > ').every((part) => has(part.replace(/^Mods: |\.\.\.$/g, ''))));
    expect(unknown).toEqual([]);
  });

  it('names shortcuts as the program has them', () => {
    const program = sources('src').join('\n').replaceAll('\\\\', '\\');
    const bound = new Set([...program.matchAll(/'((?:Ctrl|Shift|Alt)\+[^'\n]+|F\d+)'/g)].map((m) => m[1]));
    const text = files.map((file) => guidePage(file)!).join('\n');
    const named = [...text.matchAll(/`((?:Ctrl|Shift|Alt)\+[^`]+|F\d+)`(?:, then `([^`]+)`)?/g)]
      .map(([, first, then]) => (then ? `${first} ${then}` : first))
      .map((keys) => keys.replace(/\b(Up|Down)$/, '$1Arrow'));
    expect(named.length).toBeGreaterThan(40);
    expect(named.filter((keys) => !bound.has(keys))).toEqual([]);
    // (where a page says what it opens: the **Tools** view (`Ctrl+Shift+D`))
    const opens = [...text.matchAll(/\*\*([^*\n]+)\*\*(?: view| list)?(?: \(|, )`((?:Ctrl|Shift|Alt)\+[^`]+)`\)/g)];
    const commands = [...program.matchAll(/label: '([^'\n]+)',[^{}]*?keys: \[([^\]\n]+)\]/g)];
    expect(opens.length).toBeGreaterThan(3);
    const wrong = opens.filter(
      ([, name, keys]) => !commands.some((c) => c[1].includes(name) && c[2].includes(`'${keys}'`)),
    );
    expect(wrong.map(([said]) => said)).toEqual([]);
  });

  it('knows the way to a page', () => {
    const way = (file: string) => guideCrumbs(file, () => {}).map((c) => c.label);
    expect(way('README.md')).toEqual(['Guide']);
    expect(way('mods/README.md')).toEqual(['Guide', 'Mods']);
    expect(way('mods/conflicts.md')).toEqual(['Guide', 'Mods', 'Conflicts']);
    expect(way('games/skyrim/plugins.md')).toEqual(['Guide', 'Skyrim Special Edition', 'Plugins']);
    expect(way('start/quick-setup.md')).toEqual(['Guide', 'Quick Setup']);
  });
});
