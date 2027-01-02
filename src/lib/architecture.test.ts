import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';

const page = readFileSync('docs/ARCHITECTURE.md', 'utf8');
const files = (folder: string) =>
  readdirSync(folder, { recursive: true, encoding: 'utf8' }).map((f) => f.replaceAll('\\', '/'));
const named = [...page.matchAll(/`([\w./+-]+\.(?:rs|ts|svelte|css|toml|json)|[\w./-]+\/)`/g)].map((found) => found[1]);

describe('docs/ARCHITECTURE.md', () => {
  it('names only what is there', () => {
    const roots = ['.', 'src', 'src/lib', 'src-tauri', 'src-tauri/src'];
    const inFolders = ['src/lib', 'src-tauri/src', 'src-tauri/vfs/src'].flatMap(files);
    const isThere = (name: string) =>
      roots.some((root) => existsSync(`${root}/${name}`)) || inFolders.some((file) => file.endsWith(`/${name}`));
    expect(named.length).toBeGreaterThan(100);
    const isData = (name: string) => /^[^/]+\.toml$/.test(name); // (`Mod.toml`: a file Stroma writes, not one of the code)
    expect(named.filter((name) => !isThere(name) && !isData(name))).toEqual([]);
  });

  it('has every part of the core', () => {
    const parts = readdirSync('src-tauri/src', { withFileTypes: true }).map((p) =>
      p.isDirectory() ? `${p.name}/` : p.name,
    );
    expect(parts.filter((part) => !named.includes(part))).toEqual([]);
  });
});

describe('tools/live/README.md', () => {
  it('names every test', () => {
    const readme = readFileSync('tools/live/README.md', 'utf8');
    const tools = readdirSync('tools/live').filter((file) => /^[a-z].*\.(?:py|rs)$/.test(file));
    expect(tools.length).toBeGreaterThan(40);
    expect(tools.filter((tool) => !readme.includes(`\`${tool}\``))).toEqual([]);
  });
});
