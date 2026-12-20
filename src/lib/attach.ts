/**
 * Actions as attachments (`{@attach hover({ text })}`), Svelte having deprecated `use:`. An attachment runs again when
 * its argument changes; made here, that run updates the action already on the element instead of building a new one,
 * so a tooltip showing or a drag running carries on. The old run's cleanup waits a microtask and lets the action go
 * only when no new run took its element (Svelte runs the cleanup and the new run back to back). The action runs
 * untracked, as under `use:`: only the argument's own reads run the attachment again.
 */
import { untrack } from 'svelte';
import type { ActionReturn } from 'svelte/action';
import type { Attachment } from 'svelte/attachments';

type Action<E extends Element, P> = (node: E, param: P) => ActionReturn<P> | void;
type Args<P> = undefined extends P ? [param?: P] : [param: P];

/** The attachment form of `action`: `attachment(action)(param)` goes in `{@attach ...}`. */
export function attachment<E extends Element, P>(action: Action<E, P>): (...args: Args<P>) => Attachment<E> {
  const live = new WeakMap<E, { handle: ActionReturn<P> | void; run: object }>();
  return (...args) =>
    (node) => {
      const param = args[0] as P;
      const run = {};
      const on = live.get(node);
      if (on) {
        on.run = run;
        untrack(() => on.handle?.update?.(param));
      } else {
        live.set(node, { handle: untrack(() => action(node, param)), run });
      }
      return () =>
        queueMicrotask(() => {
          const now = live.get(node);
          if (now?.run !== run) return;
          live.delete(node);
          now.handle?.destroy?.();
        });
    };
}
