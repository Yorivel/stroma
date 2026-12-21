import { expect, test } from 'vitest';
import { orderQuestion } from './toolorder.ts';

const change = (winner: string, files: number) => ({ winner, loser: 'Base', files });

test("a tool's order is asked about by the winners it changes", () => {
  const { message, detail } = orderQuestion('Checker', {
    profile: 'Default',
    picks: [],
    changes: [change('A', 1)],
    missed: 0,
  });
  expect(message).toBe('Checker wrote a load order that changes which mods win. Use it?');
  expect(detail).toBe(
    "• A would win 1 file over Base\n\nUse This Order picks these winners in Stroma. Cancel discards the tool's order.",
  );
});

test('many changes are counted, and so are files it is not followed for', () => {
  const changes = Array.from({ length: 10 }, (_, i) => change(`M${i}`, 20 - i));
  const { detail } = orderQuestion('Checker', { profile: 'Default', picks: [], changes, missed: 2 });
  expect(detail).toContain('M7 would win 13 files over Base\n• ... and 2 more\n');
  expect(detail).not.toContain('M8');
  expect(detail).toContain("For 2 files the tool's order can't be followed.");
});
