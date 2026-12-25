import { describe, expect, it } from 'vitest';
import { age, changelogSection, inline, isMajorMinorUpdate, parse, releaseDate } from './markdown';

const CHANGELOG = `# Changelog

Intro text.

## [Unreleased]

### Added

- Later.

## [0.2.0] - 2026-12-20

### Added

- Keyboard Shortcuts, as VS Code's (#22): \`Keybindings.toml\`
  over two lines.
  - A nested point with [a link](https://example.com).
- **Bold** start.

### Fixed

- A fix.

## [0.1.0] - 2026-11-01

- First.
`;

describe('the release notes Markdown', () => {
  it('finds a version in the changelog', () => {
    const section = changelogSection(CHANGELOG, '0.2.0')!;
    expect(section.startsWith('### Added')).toBe(true);
    expect(section).toContain('- A fix.');
    expect(section).not.toContain('First.');
    expect(changelogSection(CHANGELOG, '9.9.9')).toBeNull();
  });

  it('splits text into code, bold and links, keeping only web links', () => {
    expect(inline('a `b` **c** [d](https://e.f) [g](file:///h)')).toEqual([
      { kind: 'text', text: 'a ' },
      { kind: 'code', text: 'b' },
      { kind: 'text', text: ' ' },
      { kind: 'bold', text: [{ kind: 'text', text: 'c' }] },
      { kind: 'text', text: ' ' },
      { kind: 'link', text: 'd', href: 'https://e.f' },
      { kind: 'text', text: ' ' },
      { kind: 'text', text: 'g' },
    ]);
  });

  it('reads headings, lists with continued and nested items, and paragraphs', () => {
    const blocks = parse(changelogSection(CHANGELOG, '0.2.0')! + '\n\nA closing\nparagraph.');
    expect(blocks.map((b) => b.kind)).toEqual(['heading', 'list', 'heading', 'list', 'paragraph']);
    const list = blocks[1] as Extract<(typeof blocks)[number], { kind: 'list' }>;
    expect(list.items).toHaveLength(2);
    expect(list.items[0].text.at(-1)).toEqual({ kind: 'text', text: ' over two lines.' });
    expect(list.items[0].items[0].text[1]).toEqual({ kind: 'link', text: 'a link', href: 'https://example.com' });
    expect(blocks[4]).toEqual({ kind: 'paragraph', text: [{ kind: 'text', text: 'A closing paragraph.' }] });
  });

  it("reads the guide's tables, code, pictures, hints, folds and page links", () => {
    const blocks = parse(
      [
        '1. One',
        '2. Two',
        '',
        '| A | B |',
        '| - | - |',
        '| **`x`** | [y](../y.md#z) |',
        '',
        '```',
        '# not a heading',
        '```',
        '![Alt](a/b.png)',
        '{% hint style="info" %}',
        'Some _slanted_ snake_case_word',
        '{% endhint %}',
        '<details>',
        '<summary>More</summary>',
        '',
        '- In it',
        '',
        '</details>',
        '{% content-ref url="a.md" %}',
        '[A](a.md)',
        '{% endcontent-ref %}',
        '',
        '{% content-ref url="b.md" %}',
        '[B](b.md)',
        '{% endcontent-ref %}',
      ].join('\n'),
    );
    expect(blocks.map((b) => b.kind)).toEqual(['list', 'table', 'code', 'picture', 'hint', 'fold', 'pages']);
    expect(blocks[0]).toMatchObject({ ordered: true, items: [{ items: [] }, { items: [] }] });
    expect(blocks[1]).toMatchObject({
      rows: [
        [[{ kind: 'bold', text: [{ kind: 'code', text: 'x' }] }], [{ kind: 'page', text: 'y', href: '../y.md#z' }]],
      ],
    });
    expect(blocks[2]).toEqual({ kind: 'code', text: '# not a heading' });
    expect(blocks[4]).toMatchObject({
      style: 'info',
      blocks: [{ text: [{}, { kind: 'slanted' }, { text: ' snake_case_word' }] }],
    });
    expect(blocks[5]).toMatchObject({ blocks: [{ kind: 'list' }] });
    expect(blocks[6]).toMatchObject({ links: [{ href: 'a.md' }, { href: 'b.md' }] });
  });

  it('never stops at a line it has no name for', () => {
    expect(parse('{% unknown %}\n| lonely\n</details>\n2. two').length).toBeGreaterThan(0);
  });

  it('opens the notes on major and minor updates only, as VS Code', () => {
    expect(isMajorMinorUpdate('0.1.3', '0.2.0')).toBe(true);
    expect(isMajorMinorUpdate('0.9.0', '1.0.0')).toBe(true);
    expect(isMajorMinorUpdate('0.2.0', '0.2.1')).toBe(false);
    expect(isMajorMinorUpdate('', '0.2.0')).toBe(false);
  });

  it("reads a version's release date from its heading, none for Unreleased", () => {
    const log = '## [Unreleased]\n\n## [0.2.0] - 2026-10-01\n\n## [0.1.0] - 2026-09-01\n';
    expect(releaseDate(log, '0.2.0')).toBe(Date.UTC(2026, 9, 1));
    expect(releaseDate(log, '0.1.0')).toBe(Date.UTC(2026, 8, 1));
    expect(releaseDate(log, '0.1')).toBeUndefined();
    expect(releaseDate(log, '0.3.0')).toBeUndefined();
  });

  it('says an age in whole units, as VS Code', () => {
    const day = 86_400_000;
    expect(age(45_000)).toBe('45 seconds');
    expect(age(61_000)).toBe('1 minute');
    expect(age(3 * day)).toBe('3 days');
    expect(age(14 * day)).toBe('2 weeks');
    expect(age(60 * day)).toBe('2 months');
    expect(age(400 * day)).toBe('1 year');
  });
});
