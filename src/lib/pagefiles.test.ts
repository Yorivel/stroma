import { describe, expect, it } from 'vitest';
import { filesOf, filesTold, suggested, versionTold, waitingFiles } from './pagefiles';
import type { Download, DownloadArchive, DownloadUpdate, ModFile } from './types';

const archive = (title: string, version: string, fileId: number | null, installed: string[] = []) =>
  ({ file: `${title}-${version}.zip`, title, version, fileId, installed, size: 1, modified: 1 }) as DownloadArchive;
const online = (name: string, version: string, fileId: number, category = 'MAIN', date = fileId) =>
  ({ name, version, fileId, category, date, groupId: null, changelogText: [] }) as ModFile;
const download = (archives: DownloadArchive[], installed: Download['installed'] = []) =>
  ({ key: 'd', modId: 1, name: 'Neon', archives, installed }) as Download;
const told = (d: Download, files?: ModFile[], update?: DownloadUpdate) =>
  filesOf(d, files, update && [update]).map((f) => `${f.name} ${f.version}: ${f.older ? 'older' : f.state}`);
const isIn = [{ name: 'Neon', version: '2.0', fileId: 20 }];
const update = {
  installedFile: 20,
  update: { kind: 'available', fileId: 21 },
  file: online('Neon', '2.1', 21),
} as DownloadUpdate;

describe("A mod's files, each once (#144)", () => {
  const files = [
    online('Neon', '2.0', 20),
    online('Asphalt', '1.0', 30, 'OPTIONAL'),
    online('Signs', '1.0', 40, 'OPTIONAL'),
  ];

  it('lists installed, downloaded, then those on the page, older versions last', () => {
    const d = download(
      [archive('Asphalt', '1.0', 30), archive('Neon', '2.0', 20, ['Neon']), archive('Neon', '1.9', 19)],
      isIn,
    );
    expect(told(d, files)).toEqual([
      'Neon 2.0: installed',
      'Asphalt 1.0: downloaded',
      'Signs 1.0: online',
      'Neon 1.9: older',
    ]);
    // (the page isn't read: what is here is told just the same)
    expect(told(d)).toEqual(['Neon 2.0: installed', 'Asphalt 1.0: downloaded', 'Neon 1.9: older']);
  });

  it('tells an update in the row of the file it is for, downloaded or not', () => {
    const now = [online('Neon', '2.1', 21), online('Neon', '2.0', 20, 'OLD_VERSION')];
    const one = download([archive('Neon', '2.0', 20, ['Neon'])], isIn);
    expect(told(one, now, update)).toEqual(['Neon 2.0: installed']);
    expect(filesOf(one, now, [update])[0].newer).toMatchObject({ version: '2.1', file: { date: 21 } });
    const both = download([archive('Neon', '2.1', 21), ...one.archives], isIn);
    expect(told(both, now, update)).toEqual(['Neon 2.0: installed']);
    expect(waitingFiles(both, now, [update])).toEqual([]);
  });

  it('tells each installed file its own update, and one that only could be', () => {
    const now = [online('Neon', '2.1', 21), online('Neon', '2.0', 20, 'OLD_VERSION'), online('Signs 1', '1.0', 40)];
    const both = download([archive('Neon', '2.0', 20, ['Neon']), archive('Signs 1', '1.0', 40, ['Signs'])]);
    const signs = {
      installedFile: 40,
      update: { kind: 'possible', fileId: 41 },
      file: online('Signs 2', '1.0', 41),
    } as DownloadUpdate;
    const files = filesOf(both, [...now, signs.file!], [update, signs]);
    expect(files.map((f) => [f.name, f.newer?.version, f.possible?.file?.name])).toEqual([
      ['Signs 1', undefined, 'Signs 2'],
      ['Neon', '2.1', undefined],
      ['Signs 2', undefined, undefined],
    ]);
  });

  it('keeps an installed file whose download was deleted, and one that is on no page', () => {
    expect(told(download([], isIn), files)[0]).toBe('Neon 2.0: installed');
    const own = download([archive('Mine', '1', null)]);
    expect(filesOf(own, [])).toMatchObject([{ state: 'downloaded', file: undefined }]);
  });

  it('suggests the main file, never an extra; without the page the newest', () => {
    const d = download([archive('Asphalt', '1.0', 30), archive('Neon', '2.0', 20), archive('Neon', '1.9', 19)]);
    const waiting = waitingFiles(d, files);
    expect(waiting.map((f) => f.name)).toEqual(['Neon', 'Asphalt']);
    expect(suggested(waiting)?.name).toBe('Neon');
    expect(suggested(waitingFiles(d))?.name).toBe('Asphalt');
    expect(suggested(waitingFiles(download([archive('Asphalt', '1.0', 30)], isIn), files))).toBeUndefined();
  });

  it('still installs the newest when only old versions are here', () => {
    const old = [
      online('Neon', '2.0', 20),
      online('Neon', '1.9', 19, 'OLD_VERSION'),
      online('Neon', '1.8', 18, 'OLD_VERSION'),
    ];
    const d = download([archive('Neon', '1.9', 19), archive('Neon', '1.8', 18)]);
    expect(waitingFiles(d, old).map((f) => f.version)).toEqual(['1.9']);
  });

  it('counts them for the row', () => {
    const extra = [archive('Asphalt', '1.0', 30), archive('Signs', '1.0', 40)];
    const count = (d: Download) => filesTold(d, waitingFiles(d));
    expect(count(download([...extra, archive('Neon', '2.0', 20)]))).toBe('3 files');
    expect(count(download([...extra, archive('Neon', '2.0', 20, ['Neon'])], isIn))).toBe('1 of 3 installed');
    expect(count(download([archive('Neon', '2.0', 20)]))).toBe('');
    expect(count(download([archive('Neon', '2.0', 20, ['Neon'])], isIn))).toBe('');
  });

  it("tells the main file's version, not an extra's downloaded later", () => {
    const d = download([archive('Asphalt', '1.0', 30), archive('Neon', '2.0', 20), archive('Neon', '1.9', 19)]);
    expect(versionTold(d, waitingFiles(d, files), '2.0')).toBe('2.0');
    // (the page's files aren't read yet: the page's own version, if that file is here)
    expect(versionTold(d, waitingFiles(d), '2.0')).toBe('2.0');
    expect(versionTold(d, waitingFiles(d), '3.0')).toBe('');
    const one = download([archive('Neon', '1.9', 19)]);
    expect(versionTold(one, waitingFiles(one), '2.0')).toBe('1.9');
    expect(versionTold(download(d.archives, [{ name: 'Neon', version: '1.9', fileId: 19 }]), [], '2.0')).toBe('1.9');
  });
});
