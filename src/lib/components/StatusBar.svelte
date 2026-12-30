<script lang="ts">
  /*
   * The status bar, as VS Code's Modern UI builds it (statusbarpart.css, modernUI statusBar.css, floatingPanels.css):
   * 2 px above and below 24 px items (28 px in all); 12 px at the sides, so the first icon sits in the activity bar's
   * icon lane; items 3 px apart with 5 px inside (the first and last 6 px, no outer margin); 4 px corners; a hover and
   * a stronger pressed background; codicons at their normal 16 px, joined to their text by a space as VS Code writes
   * "$(icon) text"; the bar's colour changes over 0.15 s (purple until a game is set up, VS Code's "no folder open").
   * Its hovers show above (statusbarPart.ts). Its context menu, as VS Code's: Hide Status Bar, every item ticked
   * while shown, and Hide '<item>' for the item right-clicked.
   */
  import { OUTSIDE } from '#lib/home.ts';
  import { hover, type HoverOptions } from '#lib/hover.ts';
  import { focusContent } from '#lib/focus.ts';
  import { contextmenu } from '#lib/contextmenu.svelte.ts';
  import { roveItems } from '#lib/keys.ts';
  import type { MenuEntry } from '#lib/types.ts';

  let {
    profile,
    game,
    enabled,
    total,
    updates = 0,
    message = '',
    progress = null,
    onprogress,
    outside = null,
    trying = null,
    hidden = $bindable([]),
    bell,
    api = null,
    onupdates,
    ongame,
    onoutside,
    ontrying,
    onprofile,
    onenabled,
    gameColor,
    ongamecolor,
    onchoosecolor,
    onhide,
  }: {
    /** The active profile's name; null: the open tab is of no game, and the game's items don't show. */
    profile: string | null;
    /** The game and its build, as the right side shows it. */
    game: string;
    /** How many mods are on, of `total`. */
    enabled: number;
    total: number;
    /** Mods with updates. */
    updates?: number;
    /** A status message (a chord waiting for its second key): VS Code's, the last item on the left, plain text. */
    message?: string;
    /** Work in the background, as VS Code's window progress shows it (progressService.ts: "<title>: <message>"
     *  behind a spinning icon, the last item on the left but for the status message); null when there is none. */
    progress?: string | null;
    /** A click on it: the notifications, where running work can be stopped (createWindowProgress, showList). */
    onprogress: () => void;
    /** The game plays its mods when started outside Stroma (#75): what the item after the game's says of it; null: no item. */
    outside?: string | null;
    /** The game's mods share their files with another mod manager (#132): what the item says of it; null: no item. */
    trying?: string | null;
    /** The items hidden from its context menu, by id (State.toml). */
    hidden?: string[];
    /** The notifications' bell (notificationsStatus.ts): its codicon and hover, and its side: rightmost on the right,
     *  leftmost on the left (by the notifications' position), none when it is in the title bar (top right). */
    bell: { icon: string; tip: string; side: 'left' | 'right' | null; run: () => void };
    /** The Nexus Mods API's requests left (while signed in, once an answer told them): its text, hover and click
     *  (Account Status...); null for none. */
    api?: { text: string; tip: string; run: () => void } | null;
    /** The updates item's click: the Downloads view, which lists them. */
    onupdates?: () => void;
    /** The other items' clicks: Home, the switch for starts outside Stroma, Open Profile..., the mod list. */
    ongame: () => void;
    onoutside: () => void;
    ontrying: () => void;
    onprofile: () => void;
    onenabled: () => void;
    /** The bar takes the colour of the game's artwork (a setting), and its switch in the menu. */
    gameColor: boolean;
    ongamecolor: () => void;
    /** Choose Game's Color...; none while the open tab is of no game. */
    onchoosecolor?: () => void;
    /** Hide Status Bar. */
    onhide: () => void;
  } = $props();

  /** An item: its id, its name in the context menu (VS Code's entry names), what it shows and its hover. */
  interface Item {
    id: string;
    name: string;
    icon?: string;
    /** The icon spins (VS Code's `~spin`). */
    spin?: boolean;
    text?: string;
    label?: string;
    tip: string;
    /** What a click does; one without only shows (statusbarItem.ts: no hand, no hover fill). */
    run?: () => void;
  }
  const bellItem = $derived<Item>({
    id: 'notifications',
    name: 'Notifications',
    icon: bell.icon,
    label: bell.icon.startsWith('bell-slash') ? 'Do Not Disturb' : 'Notifications',
    tip: bell.tip,
    run: bell.run,
  });
  const left = $derived<Item[]>([
    ...(bell.side === 'left' ? [bellItem] : []),
    ...(profile === null
      ? []
      : [{ id: 'game', name: 'Game', icon: 'game', label: `Game: ${game}`, tip: game, run: ongame }]),
    ...(outside
      ? [
          {
            id: 'outside',
            name: OUTSIDE,
            icon: 'plug',
            label: OUTSIDE,
            tip: outside,
            run: onoutside,
          },
        ]
      : []),
    ...(trying ? [{ id: 'trying', name: 'Try Out', icon: 'beaker', text: 'Try Out', tip: trying, run: ontrying }] : []),
    ...(profile === null
      ? []
      : [
          { id: 'profile', name: 'Profile', icon: 'layers', text: profile, tip: `Profile: ${profile}`, run: onprofile },
        ]),
    ...(updates
      ? [
          {
            id: 'updates',
            name: 'Updates',
            icon: 'arrow-up',
            text: `${updates}`,
            tip: `Updates: ${updates} available`,
            run: onupdates,
          },
        ]
      : []),
    ...(progress
      ? [
          {
            id: 'progress',
            name: 'Progress Message',
            icon: 'loading',
            spin: true,
            text: progress,
            tip: progress,
            run: onprogress,
          },
        ]
      : []),
  ]);
  const right = $derived<Item[]>([
    ...(profile === null
      ? []
      : [
          {
            id: 'enabled',
            name: 'Mods Turned On',
            icon: 'check-all',
            text: `${enabled}/${total}`,
            tip: `${enabled} of ${total} mods enabled`,
            run: onenabled,
          },
          { id: 'version', name: 'Game Version', text: game, tip: 'Game version' },
        ]),
    ...(api
      ? [{ id: 'nexus-api', name: 'Nexus Mods API', icon: 'dashboard', text: api.text, tip: api.tip, run: api.run }]
      : []),
    ...(bell.side === 'right' ? [bellItem] : []),
  ]);

  const toggle = (id: string) => (hidden = hidden.includes(id) ? hidden.filter((h) => h !== id) : [...hidden, id]);

  /** VS Code's status bar menu (statusbarPart.ts: Hide Status Bar, the entries ticked, Hide '<entry>'). */
  function menu(target: Element): MenuEntry[] {
    const on = [...left, ...right].find((it) => it.id === (target.closest('.item') as HTMLElement | null)?.dataset.id);
    return [
      { label: 'Hide Status Bar', run: onhide },
      { label: "Game's Color", checked: gameColor, run: ongamecolor },
      ...(onchoosecolor ? [{ label: "Choose Game's Color...", run: onchoosecolor }] : []),
      'separator',
      ...[...left, ...right].map((it) => ({
        label: it.name,
        checked: !hidden.includes(it.id),
        run: () => toggle(it.id),
      })),
      ...(on ? (['separator', { label: `Hide '${on.name}'`, run: () => toggle(on.id) }] as MenuEntry[]) : []),
    ];
  }

  /** A status bar item's hover: above it (statusbarPart.ts). */
  const tip = (text: string): HoverOptions => ({ text, placement: 'top' });

  let bar = $state<HTMLElement>();

  /** VS Code's keys (statusbarPart.ts): the bar is one Tab stop; Left / Right move through its items, wrapping (from
   *  the bar itself: Right to the first, Left to the last), Home / End to the ends, Escape back to the bar, and
   *  from it into the open tab (statusbarActions.ts). Checked live. */
  function keydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      if (e.target === bar) focusContent();
      else bar?.focus();
    } else roveItems(e, [...(bar?.querySelectorAll<HTMLElement>('button.item') ?? [])], { orientation: 'horizontal' });
  }
</script>

{#snippet item(it: Item)}
  <button
    tabindex="-1"
    class={['item', { still: !it.run }]}
    data-id={it.id}
    aria-label={it.label}
    {@attach hover(tip(it.tip))}
    onclick={it.run}
  >
    {#if it.icon}<span class={[`codicon codicon-${it.icon}`, { 'codicon-modifier-spin': it.spin }]}
      ></span>{/if}{#if it.icon && it.text}{' '}{/if}{it.text ?? ''}
  </button>
{/snippet}

<!-- (a live region as VS Code's: what changes in it is read out) -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class="status"
  role="status"
  tabindex="0"
  data-part="status"
  bind:this={bar}
  onkeydown={keydown}
  {@attach contextmenu(menu)}
>
  {#each left.filter((it) => !hidden.includes(it.id)) as it (it.id)}{@render item(it)}{/each}
  {#if message}<span class="item message">{message}</span>{/if}
  <span class="spacer"></span>
  {#each right.filter((it) => !hidden.includes(it.id)) as it (it.id)}{@render item(it)}{/each}
</div>

<style>
  /* The focus rings in the status bar's own colours (statusbarpart.css: statusBar.focusBorder, statusBarItem.focusBorder). */
  .status:focus-visible {
    outline-color: var(--status-focus);
  }
  .item:focus-visible {
    outline-color: var(--status-item-focus);
  }

  .status {
    height: var(--status-height);
    display: flex;
    align-items: center;
    padding: 2px 12px;
    background: var(--status-bg);
    box-shadow: 0 1px 0 var(--status-bg); /* (statusbarPart.ts:736-738) */
    color: var(--status-fg);
    font-size: 12px;
    font-variant-numeric: tabular-nums;
    flex-shrink: 0;
    transition: background-color 0.15s ease-out;
  }
  .item {
    height: 100%;
    display: flex;
    align-items: center;
    margin: 0 3px;
    padding: 0 5px;
    border-radius: var(--radius-s);
    white-space: pre;
  }
  .item:first-child,
  .item:last-child {
    margin: 0;
    padding: 0 6px;
  }
  .item.still {
    cursor: default;
  }
  .item:not(.message, .still):hover {
    background: var(--status-item-hover);
  }
  .item:not(.message, .still):active {
    background: var(--status-item-active);
  }
  .spacer {
    flex: 1;
  }
</style>
