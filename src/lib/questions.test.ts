import { beforeEach, describe, expect, it, vi } from 'vitest';

const core = vi.hoisted(() => ({ open: [] as unknown[], answers: [] as unknown[] }));
vi.mock('@tauri-apps/api/core', () => ({
  invoke: async (command: string, args: unknown) =>
    command === 'open_questions' ? core.open : void core.answers.push(args),
}));
vi.mock('./log', () => ({ log: { error: () => {}, warn: () => {} } }));

import { atLetter, Questions, type Question } from './questions.svelte';

const question = (message: string): Question => ({
  kind: 'info',
  message,
  detail: '',
  buttons: ['&Delete'],
  default: 0,
  cancel: true,
  checkbox: null,
});
const settled = () => new Promise((done) => setTimeout(done));

describe('questions', () => {
  beforeEach(() => ((core.open = []), (core.answers = [])));

  it('asks one after the other, each with its own answer', async () => {
    const asked = new Questions();
    const [first, second] = [question('first'), question('second')];
    const answers = [asked.ask(first), asked.ask(second)];
    expect(asked.now).toBe(first);
    void asked.answer(first, { chosen: 0, checked: false });
    expect(asked.now, 'the first card goes before the next one comes').toBeNull();
    await settled();
    expect(asked.now).toBe(second);
    await asked.answer(first, { chosen: 0, checked: false }); // (a second press on what is gone)
    expect(asked.now).toBe(second);
    await asked.answer(second, { chosen: null, checked: true });
    expect(await Promise.all(answers)).toEqual([
      { chosen: 0, checked: false },
      { chosen: null, checked: true },
    ]);
    expect(asked.now).toBeNull();
  });

  it('shows one that is asked in answer to another', async () => {
    const asked = new Questions();
    const [first, second] = [question('first'), question('second')];
    const both = asked.ask(first).then(() => asked.ask(second));
    await asked.answer(first, { chosen: 0, checked: false });
    await settled();
    expect(asked.now).toBe(second);
    await asked.answer(second, { chosen: 0, checked: false });
    await both;
  });

  it("asks the core's once and sends the answers back", async () => {
    const asked = new Questions();
    core.open = [{ id: 7, ...question('from the core') }];
    await asked.takeFromCore();
    await asked.takeFromCore();
    expect(asked.now?.message).toBe('from the core');
    await asked.answer(asked.now!, { chosen: 0, checked: true });
    await settled();
    expect(core.answers).toEqual([{ id: 7, chosen: 0, checked: true }]);
    expect(asked.now).toBeNull();
  });

  it('finds the letter of a button', () => {
    expect(atLetter("Do&n't Save")).toEqual({ before: 'Do', letter: 'n', after: "'t Save" });
    expect(atLetter('Cancel')).toEqual({ before: 'Cancel', letter: '', after: '' });
  });
});
