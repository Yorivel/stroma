/**
 * Where the views are: VS Code's view containers and their locations (workbench/services/views/common/
 * viewDescriptorService.ts, viewContainerModel.ts). A container is what a part shows as one tab (the panel, the
 * secondary side bar) or one activity bar item (the side bar); it holds one view or several, stacked as panes
 * (ViewPaneContainer). Views move by dragging (lib/viewdrag.svelte.ts):
 *
 * - a container's tab or activity bar item onto a strip or the activity bar: the container moves there
 *   (moveViewContainerToLocation);
 * - a pane's header onto a strip or the activity bar: the view gets a container of its own there (a "New ... Entry");
 * - either onto a container's content: its views join that container, before or after the pane they were dropped on
 *   (ViewPaneContainer's drop: moveViewsToContainer, then movePane).
 *
 * A container its last view leaves is gone, except the side bar's own (Explorer, Mods, Downloads, Conflicts,
 * Plugins, Saves, Tools, Collections), which keep their sections and stay on the activity bar; those don't leave the side bar.
 */
import { placeView } from './viewdrag.svelte';

/** Where containers are. */
export type Location = 'sidebar' | 'panel' | 'secondary';

/** The side bar's own containers, in the activity bar's first order, and their sections (titles, in order). */
const BUILT_IN: Record<string, string[]> = {
  explorer: [],
  mods: ['Profiles'],
  downloads: ['Not Installed', 'Installed'],
  conflicts: [],
  plugins: [],
  saves: [],
  tools: [],
  collections: [],
};

/** The views that move, and the part each starts in (its own container, named as it). */
const MOVABLE: Record<string, Location> = { output: 'panel', download: 'secondary', mod: 'secondary' };

export const isBuiltIn = (container: string) => container in BUILT_IN;
/** A side bar container's own sections (titles, in their first order). */
export const sectionsOf = (container: string): readonly string[] => BUILT_IN[container] ?? [];
export const isMovable = (view: string) => view in MOVABLE;

/** The containers of each location in order, and each container's panes in order (a built-in one's sections
 *  among them). */
export interface Layout {
  order: Record<Location, string[]>;
  views: Record<string, string[]>;
}

/** Every view where it starts. */
export function defaultLayout(): Layout {
  const order: Record<Location, string[]> = { sidebar: Object.keys(BUILT_IN), panel: [], secondary: [] };
  const views: Record<string, string[]> = structuredClone(BUILT_IN);
  for (const [view, at] of Object.entries(MOVABLE)) {
    order[at].push(view);
    views[view] = [view];
  }
  return { order, views };
}

/** The container holding `view`; the side bar's own are views themselves ('plugins'). */
export const containerOf = (layout: Layout, view: string) =>
  isBuiltIn(view) ? view : (Object.keys(layout.views).find((c) => layout.views[c].includes(view)) ?? '');

/** Where `container` is. */
export const locationOf = (layout: Layout, container: string): Location =>
  (Object.keys(layout.order) as Location[]).find((l) => layout.order[l].includes(container)) ?? 'sidebar';

/** The views of `container` that move (a built-in one's sections stay). */
export const movableViews = (layout: Layout, container: string) => (layout.views[container] ?? []).filter(isMovable);

/** Drops containers that no longer hold a view (never the built-in ones). */
function prune(layout: Layout): Layout {
  const gone = (c: string) => !isBuiltIn(c) && !layout.views[c]?.length;
  const order = Object.fromEntries(
    Object.entries(layout.order).map(([l, ids]) => [l, ids.filter((c) => !gone(c))]),
  ) as Record<Location, string[]>;
  const views = Object.fromEntries(Object.entries(layout.views).filter(([c]) => !gone(c)));
  return { order, views };
}

/** `container` moved to `to`, next to the container `target` (before it, or after it), or at the end. The built-in
 *  ones only move along the activity bar. */
export function moveContainer(
  layout: Layout,
  container: string,
  to: Location,
  target: string | undefined,
  before: boolean,
): Layout {
  if (isBuiltIn(container) && to !== 'sidebar') return layout;
  const order = Object.fromEntries(
    Object.entries(layout.order).map(([l, ids]) => [l, ids.filter((c) => c !== container)]),
  ) as Record<Location, string[]>;
  order[to] = placeView(order[to], container, { part: 'panel', target, before });
  return { order, views: layout.views };
}

/** `views` moved into `into`, next to its pane `target` (before or after it), or at its end. */
export function moveViews(
  layout: Layout,
  views: string[],
  into: string,
  target: string | undefined,
  before: boolean,
): Layout {
  const moving = views.filter(isMovable);
  if (!moving.length || !layout.views[into] || (target && moving.includes(target) && moving.length === 1))
    return layout;
  const next = Object.fromEntries(
    Object.entries(layout.views).map(([c, vs]) => [c, vs.filter((v) => !moving.includes(v))]),
  );
  const panes = next[into];
  const at = target && panes.includes(target) ? panes.indexOf(target) + (before ? 0 : 1) : panes.length;
  panes.splice(at, 0, ...moving);
  return prune({ order: layout.order, views: next });
}

/** `view` in a container of its own at `to`, next to the container `target`, or at the end (VS Code's "New Panel
 *  Entry"): named as the view, or as the view with a number when that name is taken. */
export function newContainer(
  layout: Layout,
  view: string,
  to: Location,
  target: string | undefined,
  before: boolean,
): Layout {
  if (!isMovable(view)) return layout;
  const from = containerOf(layout, view);
  if (from && !isBuiltIn(from) && layout.views[from].length === 1)
    return moveContainer(layout, from, to, target, before); // (alone in its container already: that moves)
  let id = view;
  for (let n = 2; layout.views[id]; n++) id = `${view}-${n}`;
  const views = Object.fromEntries(Object.entries(layout.views).map(([c, vs]) => [c, vs.filter((v) => v !== view)]));
  views[id] = [view];
  const order = { ...layout.order, [to]: placeView(layout.order[to], id, { part: 'panel', target, before }) };
  return prune({ order, views });
}

/** A saved layout made whole: known views and containers only, each once; the built-in containers on the activity
 *  bar with all their sections; a view it misses back where it starts. */
export function restoreLayout(saved: { order: Partial<Record<Location, string[]>>; views: Record<string, string[]> }) {
  const layout: Layout = { order: { sidebar: [], panel: [], secondary: [] }, views: {} };
  const placed = new Set<string>();
  for (const at of ['sidebar', 'panel', 'secondary'] as const)
    for (const c of saved.order[at] ?? []) {
      if (layout.views[c] || (isBuiltIn(c) && at !== 'sidebar')) continue;
      const own = isBuiltIn(c) ? BUILT_IN[c] : [];
      const views = (saved.views[c] ?? (isBuiltIn(c) ? own : [c])).filter(
        (v) => (own.includes(v) || isMovable(v)) && !placed.has(v) && !!placed.add(v),
      );
      for (const section of own) if (!views.includes(section)) views.push(section);
      if (!views.length && !isBuiltIn(c)) continue;
      layout.order[at].push(c);
      layout.views[c] = views;
    }
  for (const c of Object.keys(BUILT_IN))
    if (!layout.views[c]) {
      // (a container newer than the saved layout: after the ones it follows in the first order, as VS Code's `order`)
      const before = Object.keys(BUILT_IN).slice(0, Object.keys(BUILT_IN).indexOf(c));
      layout.order.sidebar.splice(layout.order.sidebar.findLastIndex((id) => before.includes(id)) + 1, 0, c);
      layout.views[c] = [...BUILT_IN[c]];
    }
  for (const [view, at] of Object.entries(MOVABLE))
    if (!placed.has(view)) {
      let id = view;
      for (let n = 2; layout.views[id]; n++) id = `${view}-${n}`;
      layout.order[at].push(id);
      layout.views[id] = [view];
    }
  return layout;
}

/** What State.toml keeps: the containers in each location, and the panes of those that hold something other than
 *  where they started (a movable view alone in its own container, a built-in one's sections). */
export function savedLayout(layout: Layout) {
  const views: Record<string, string[]> = {};
  for (const [c, vs] of Object.entries(layout.views)) {
    const start = isBuiltIn(c) ? BUILT_IN[c] : [c];
    if (vs.join('\n') !== start.join('\n')) views[c] = vs;
  }
  return { order: layout.order, views };
}
