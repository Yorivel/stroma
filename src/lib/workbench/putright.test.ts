import { describe, expect, it, vi } from 'vitest';

vi.mock('#lib/log.ts', () => ({ log: { warn: () => {} } }));

import { PutRight, type PutRightHost } from './putright.ts';

type Told = {
  kind: string;
  message: string;
  detail?: string;
  action?: { label: string; run: () => void };
  mods?: string[];
};

function host(answers: Record<string, unknown>) {
  const told: Told[] = [];
  const calls: string[] = [];
  const it: PutRightHost = {
    core: async <T>(command: string) => {
      calls.push(command);
      if (answers[command] instanceof Error) throw answers[command];
      return answers[command] as T;
    },
    notify: ((kind: string, message: string, detail?: string, action?: Told['action'], mods?: string[]) => {
      told.push({ kind, message, detail, action, mods });
    }) as PutRightHost['notify'],
    lock: { mayChangeFiles: async () => answers.agreed !== false },
    takeView: async () => void calls.push('view'),
  };
  return { it, told, calls };
}

const target = { game: 'lib/Alba', profile: 'Default' };

describe('PutRight', () => {
  it('offers to put mods right once for a game, and says what came of it', async () => {
    const {
      it: h,
      told,
      calls,
    } = host({
      misplaced_mods: ['Fix', 'Skin'],
      put_mods_right: { view: {}, done: ['Fix'], failed: ['Skin: it is open'] },
    });
    const put = new PutRight(h);
    await put.look(target, 'Alba');
    await put.look(target, 'Alba');
    expect(told).toHaveLength(1);
    expect(told[0].message).toMatch(/^2 mods of Alba have files where/);
    expect(told[0].mods).toEqual(['Fix', 'Skin']);
    told[0].action!.run();
    await vi.waitFor(() => expect(told).toHaveLength(3));
    expect(calls).toEqual(['misplaced_mods', 'put_mods_right', 'view']);
    expect(told[1]).toMatchObject({ kind: 'info', mods: ['Fix'] });
    expect(told[2]).toMatchObject({ kind: 'error', detail: 'Skin: it is open' });
  });

  it('says nothing when there is nothing, and a failed look is only logged', async () => {
    for (const answer of [[], new Error('gone')]) {
      const { it: h, told } = host({ misplaced_mods: answer });
      await new PutRight(h).look(target, 'Alba');
      expect(told).toEqual([]);
    }
  });

  it('offers it again when it failed', async () => {
    const { it: h, told } = host({ misplaced_mods: ['Fix'], put_mods_right: new Error('it is running') });
    await new PutRight(h).look(target, 'Alba');
    told[0].action!.run();
    await vi.waitFor(() => expect(told).toHaveLength(2));
    expect(told[1]).toMatchObject({ kind: 'error', action: { label: 'Try Again' } });
  });
});
