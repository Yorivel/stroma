import { describe, expect, it } from 'vitest';
import {
  containerOf,
  defaultLayout,
  locationOf,
  moveContainer,
  moveViews,
  newContainer,
  restoreLayout,
  savedLayout,
} from './views';

describe('the view layout', () => {
  it('starts with Output in the panel and the pages of a download and a mod in the secondary side bar', () => {
    const l = defaultLayout();
    expect(l.order).toEqual({
      sidebar: ['explorer', 'mods', 'downloads', 'conflicts', 'plugins', 'saves', 'tools', 'collections'],
      panel: ['output'],
      secondary: ['download', 'mod'],
    });
    expect(containerOf(l, 'output')).toBe('output');
    expect(containerOf(l, 'plugins')).toBe('plugins');
    expect(locationOf(l, 'download')).toBe('secondary');
  });

  it('merges a container into another: its views join, before or after a pane, and it is gone', () => {
    let l = moveViews(defaultLayout(), ['download'], 'output', 'output', true);
    expect(l.views.output).toEqual(['download', 'output']);
    expect(l.order.secondary).toEqual(['mod']);
    expect(l.views.download).toBeUndefined();
    l = moveViews(defaultLayout(), ['download'], 'output', 'output', false);
    expect(l.views.output).toEqual(['output', 'download']);
  });

  it('merges into a built-in container among its sections, which stays when the view leaves', () => {
    let l = moveViews(defaultLayout(), ['output'], 'mods', 'Profiles', false);
    expect(l.views.mods).toEqual(['Profiles', 'output']);
    expect(l.order.panel).toEqual([]);
    l = newContainer(l, 'output', 'panel', undefined, false);
    expect(l.views.mods).toEqual(['Profiles']);
    expect(l.order.panel).toEqual(['output']);
  });

  it('moves a container to the activity bar, next to an item', () => {
    const l = moveContainer(defaultLayout(), 'output', 'sidebar', 'downloads', false);
    expect(l.order.sidebar).toEqual([
      'explorer',
      'mods',
      'downloads',
      'output',
      'conflicts',
      'plugins',
      'saves',
      'tools',
      'collections',
    ]);
    expect(l.order.panel).toEqual([]);
  });

  it('keeps the built-in containers in the side bar', () => {
    const l = defaultLayout();
    expect(moveContainer(l, 'mods', 'panel', undefined, false)).toBe(l);
    expect(moveContainer(l, 'mods', 'sidebar', 'saves', false).order.sidebar).toEqual([
      'explorer',
      'downloads',
      'conflicts',
      'plugins',
      'saves',
      'mods',
      'tools',
      'collections',
    ]);
  });

  it('gives a view dragged out of a merged container one of its own, numbered when the name is taken', () => {
    let l = moveViews(defaultLayout(), ['output'], 'download', 'download', false);
    l = newContainer(l, 'download', 'panel', undefined, false);
    expect(l.views.download).toEqual(['output']);
    expect(l.views['download-2']).toEqual(['download']);
    expect(l.order.panel).toEqual(['download-2']);
  });

  it('moves a view that is alone in its container by moving the container', () => {
    const l = newContainer(defaultLayout(), 'output', 'secondary', 'download', true);
    expect(l.order.secondary).toEqual(['output', 'download', 'mod']);
    expect(l.views.output).toEqual(['output']);
  });

  it('restores a saved layout, mending what is missing or unknown', () => {
    const l = restoreLayout({
      order: { panel: ['output', 'mods', 'nonsense'], sidebar: ['downloads'] },
      views: { output: ['output', 'download', 'output'], downloads: ['Installed', 'Tracked', 'zzz'] },
    });
    expect(l.order).toEqual({
      sidebar: ['explorer', 'mods', 'downloads', 'conflicts', 'plugins', 'saves', 'tools', 'collections'],
      panel: ['output'],
      secondary: ['mod'],
    });
    expect(l.views.output).toEqual(['output', 'download']);
    // (sections of before, as Tracked: gone, #87)
    expect(l.views.downloads).toEqual(['Installed', 'Not Installed']);
    expect(restoreLayout({ order: {}, views: {} })).toEqual(defaultLayout());
  });

  it('saves only what differs from where things start', () => {
    expect(savedLayout(defaultLayout()).views).toEqual({});
    const l = moveViews(defaultLayout(), ['download'], 'output', undefined, false);
    expect(savedLayout(l).views).toEqual({ output: ['output', 'download'] });
    expect(restoreLayout(savedLayout(l))).toEqual(l);
  });
});
