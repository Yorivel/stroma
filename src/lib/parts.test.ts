import { describe, expect, it } from 'vitest';
import { nextPart } from './parts';

describe('the parts F6 goes through', () => {
  const all = ['sidebar', 'activity', 'editor', 'panel', 'secondary', 'status'];
  it('goes round in VS Code’s order, both ways', () => {
    expect(nextPart('editor', all, 1)).toBe('panel');
    expect(nextPart('sidebar', all, 1)).toBe('editor');
    expect(nextPart('editor', all, -1)).toBe('sidebar');
  });
  it('passes over parts that do not show, and starts at the editor', () => {
    expect(nextPart('editor', ['editor', 'status', 'sidebar'], 1)).toBe('status');
    expect(nextPart(null, all, -1)).toBe('editor');
  });
});
