import { describe, expect, it } from 'vitest';
import { markdownToBBCode, modPageOf, parseBBCode, textOf, webAddress, youtubeId, type Part } from './bbcode';

/** The tree in one line: `b(text)`, with a value `size=5(text)`. */
const flat = (parts: Part[]): string =>
  parts.map((p) => (typeof p === 'string' ? p : `${p.tag}${p.value && `=${p.value}`}(${flat(p.children)})`)).join('|');
const shown = (source: string) => flat(parseBBCode(source));

describe('descriptions', () => {
  it('nest, and take their line breaks from <br />', () => {
    expect(shown('[size=5]A [b]mod[/b][/size]\r\n<br />by me\n<br />\n<br />end')).toBe(
      'size=5(A |b(mod))|\nby me\n\nend',
    );
  });

  it('keep what is no tag, and decode entities', () => {
    expect(shown('[settings] a &amp; b &lt;c&gt; C:&#92;x &amp;lt; &bogus;')).toBe(
      '[settings] a & b <c> C:\\x &lt; &bogus;',
    );
  });

  it('list their bullets without the breaks around them', () => {
    expect(shown('x\n<br />[list]\n<br />[*]one\n<br />[*]two [list=1][*]in[/list]\n<br />[/list]\n<br />y')).toBe(
      'x\n|list(*(one)|*(two |list=1(*(in))))|y',
    );
    expect(shown('[*]alone')).toBe('• alone');
  });

  it('leave code as it is written', () => {
    expect(shown('[code]\n<br />[General]\n<br />  [b]x[/b]\n<br />[/code]')).toBe('code([General]\n  [b]x[/b])');
  });

  it('hold up to tags that cross, are missing or go too deep', () => {
    expect(shown('[b]a[i]b[/b]c[/i]')).toBe('b(a|i(b))|c');
    expect(shown('[/b]a[center]b')).toBe('a|center(b)');
    expect(textOf(parseBBCode('[b]'.repeat(5000) + 'x'))).toBe('x');
  });

  it('give pictures and videos their address', () => {
    expect(shown('[url=https://a.b/c][img]\nhttps://a.b/p.png [/img][/url]')).toBe(
      'url=https://a.b/c(img=https://a.b/p.png())',
    );
    expect(youtubeId('dQw4w9WgXcQ')).toBe('dQw4w9WgXcQ');
    expect(youtubeId('https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=1')).toBe('dQw4w9WgXcQ');
    expect(youtubeId('nothing')).toBeNull();
  });
});

describe('addresses', () => {
  it('are only web pages', () => {
    expect(webAddress('www.a.b/c')).toBe('https://www.a.b/c');
    expect(webAddress('javascript:alert(1)')).toBeNull();
    expect(webAddress('file:///C:/x')).toBeNull();
  });

  it("know the game's own mod pages", () => {
    const at = (url: string) => modPageOf(url, 'crimsondesert');
    expect(at('https://www.nexusmods.com/crimsondesert/mods/12?tab=files')).toEqual({ modId: 12, tab: 'files' });
    expect(at('https://www.nexusmods.com/games/crimsondesert/mods/12/')).toEqual({ modId: 12, tab: null });
    expect(at('https://www.nexusmods.com/skyrim/mods/12')).toBeNull();
    expect(at('https://nexusmods.com.evil.example/crimsondesert/mods/12')).toBeNull();
    expect(at('https://www.nexusmods.com/crimsondesert/mods/12/articles/3')).toBeNull();
  });
});

describe('markdownToBBCode', () => {
  it('writes a collection page as BBCode', () => {
    const md = [
      '### [![](https://i.imgur.com/a.png)](https://nexusmods.com/x) Title',
      'Some **bold**, *slanted* and `code` with [a link](https://e.com).',
      '- one',
      '- two',
      '',
      '---',
      'snake_case_name and 2 * 3 * 4 stay',
    ].join('\n');
    expect(markdownToBBCode(md).split('\n')).toEqual([
      '[heading][url=https://nexusmods.com/x][img]https://i.imgur.com/a.png[/img][/url] Title[/heading]',
      'Some [b]bold[/b], [i]slanted[/i] and code with [url=https://e.com]a link[/url].',
      '[list]',
      '[*]one',
      '[*]two',
      '[/list]',
      '',
      '[line]',
      'snake_case_name and 2 * 3 * 4 stay',
    ]);
    expect(flat(parseBBCode(markdownToBBCode('![](https://i/p.png)')))).toBe('img=https://i/p.png()');
  });
});
