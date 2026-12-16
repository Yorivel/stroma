import { expect, it } from 'vitest';
import { isTextFile } from './textfiles';

it('knows text files by their names', () => {
  for (const path of ['a.INI', 'bin64\\mod.json', 'docs\\README', 'x.y.xml', 'LICENSE'])
    expect(isTextFile(path), path).toBe(true);
  for (const path of ['a.dll', 'ini', 'a.ini.bak', 'txt\\a.pak', 'myreadme'])
    expect(isTextFile(path), path).toBe(false);
});
