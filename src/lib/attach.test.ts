// @vitest-environment happy-dom
import { describe, expect, it, vi } from 'vitest';
import { attachment } from './attach';

const settle = () => new Promise<void>((done) => queueMicrotask(done));

function spy() {
  const update = vi.fn();
  const destroy = vi.fn();
  const action = vi.fn((_node: Element, _param: string) => ({ update, destroy }));
  return { action, update, destroy, attach: attachment(action) };
}

describe('attachment', () => {
  it('starts the action once and lets it go after the cleanup', async () => {
    const { action, destroy, attach } = spy();
    const node = document.createElement('div');
    const cleanup = attach('a')(node) as () => void;
    expect(action).toHaveBeenCalledWith(node, 'a');
    cleanup();
    expect(destroy).not.toHaveBeenCalled();
    await settle();
    expect(destroy).toHaveBeenCalledOnce();
  });

  it('updates the action when a new run follows the cleanup', async () => {
    const { action, update, destroy, attach } = spy();
    const node = document.createElement('div');
    const first = attach('a')(node) as () => void;
    first();
    const second = attach('b')(node) as () => void;
    await settle();
    expect(action).toHaveBeenCalledOnce();
    expect(update).toHaveBeenCalledWith('b');
    expect(destroy).not.toHaveBeenCalled();
    second();
    await settle();
    expect(destroy).toHaveBeenCalledOnce();
  });

  it('keeps elements apart', async () => {
    const { action, destroy, attach } = spy();
    const one = document.createElement('div');
    const two = document.createElement('div');
    const a = attach('a')(one) as () => void;
    attach('a')(two);
    a();
    await settle();
    expect(action).toHaveBeenCalledTimes(2);
    expect(destroy).toHaveBeenCalledOnce();
  });

  it('takes an action without an argument', () => {
    const action = vi.fn((_node: Element, _param?: number) => {});
    const node = document.createElement('div');
    attachment(action)()(node);
    expect(action).toHaveBeenCalledWith(node, undefined);
  });
});
