import { describe, expect, it } from 'vitest';
import { changelogSection, inline, isMajorMinorUpdate, parse } from './markdown';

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
      { kind: 'bold', text: 'c' },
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

  it('opens the notes on major and minor updates only, as VS Code', () => {
    expect(isMajorMinorUpdate('0.1.3', '0.2.0')).toBe(true);
    expect(isMajorMinorUpdate('0.9.0', '1.0.0')).toBe(true);
    expect(isMajorMinorUpdate('0.2.0', '0.2.1')).toBe(false);
    expect(isMajorMinorUpdate('', '0.2.0')).toBe(false);
  });
});
