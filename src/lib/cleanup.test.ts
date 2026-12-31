import { expect, it } from 'vitest';
import { beforeCleanUp, sureLabel } from './cleanup.ts';
import type { VanillaReport } from './types.ts';

const report = (more: Partial<VanillaReport>) =>
  ({ checked: 9, extra: [], changed: [], missing: [], vortex: [], idle: [], saves: [], ...more }) as VanillaReport;

it('names what the second press does', () => {
  const found = report({ extra: ['a', 'b'], missing: ['c'] });
  expect(sureLabel(found, ['a', 'b'], 'keep')).toBe('Move 2 Files?');
  expect(sureLabel(found, ['a'], 'use')).toBe('Move 1 File?');
  expect(sureLabel(found, ['a', 'b'], 'delete')).toBe('Delete 2 Files for Good?');
  expect(sureLabel(found, [], 'delete')).toBe('Restore 1 File?');
});

it("says that the setup may not work the same again, and that a copy is kept only where it's true", () => {
  const found = report({ extra: ['a'] });
  const moved = beforeCleanUp(found, ['a'], 'keep');
  expect(moved?.lead).toContain('may not work the same');
  expect(moved?.text).toContain('keeps a copy');
  expect(moved?.text).not.toContain('Steam');
  const deleted = beforeCleanUp(found, ['a'], 'delete');
  expect(deleted?.text).toContain('keeps no copy');
  expect(deleted?.text).not.toContain('put them back');
});

it('tells of edited game files, and that Steam restores them only when none stays', () => {
  const found = report({ extra: ['a'], changed: ['x', 'y'] });
  expect(beforeCleanUp(found, ['a', 'x', 'y'], 'keep')?.text).toMatch(/only in that copy.*Steam restores its own/);
  expect(beforeCleanUp(found, ['x'], 'keep')?.text).toContain('while 1 changed one stays');
  expect(beforeCleanUp(found, ['a'], 'keep')?.text).not.toContain('Steam');
});

it('says nothing when only missing files come back', () => {
  expect(beforeCleanUp(report({ missing: ['c'] }), [], 'keep')).toBeNull();
  expect(beforeCleanUp(report({ missing: ['c'], changed: ['x'] }), [], 'keep')?.text).toContain("doesn't restore");
});
