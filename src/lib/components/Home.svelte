<script lang="ts">
  import { reveal } from '#lib/dom.ts';
  import { keepsFocus, takesFocus } from '#lib/focus.ts';
  import { plural } from '#lib/format.ts';
  /*
   * The Home page (#52): the games Stroma manages, in a tab of its own and in the editor area while no tab is open
   * (where VS Code has its Welcome page and its watermark). One page in three views, as File Explorer's folder views:
   * banners (the first game large), covers, or rows; the View button, the context menu of the empty area, the command
   * palette and Ctrl+wheel change it.
   *
   * A click on a game opens it. What a game shows is a control where it has something to offer: its profile (a
   * drop-down of its profiles), what needs attention (opens it there), Launch (a split button). Dragging a game (4 px,
   * as every drag here) takes a small copy of it along with the pointer and puts it into the gap the line shows and makes the order the user's own; Escape drops the drag.
   * The games are one list to the keyboard (lib/list.svelte.ts): Enter or Space opens the active one, Tab goes on into
   * its buttons, Alt+Up / Alt+Down move it, and the Explorer's keys work for its folder.
   *
   * No games: a button to add one, the supported games found on this PC, and how Stroma works.
   */
  import type { Command } from '#lib/commands.ts';
  import { contextmenu } from '#lib/contextmenu.svelte.ts';
  import {
    gameArt,
    HOME_ORDERS,
    HOME_VIEWS,
    launchProblem,
    libraryIfTwo,
    movedTo,
    OUTSIDE,
    outsideTip,
    playedText,
    stepView,
    type Art,
  } from '#lib/home.ts';
  import { hover } from '#lib/hover.ts';
  import { ListState } from '#lib/list.svelte.ts';
  import { menuButton } from '#lib/menubutton.ts';
  import { keepsScroll } from '#lib/place.ts';
  import { drag, takesDrops, type DropPlace } from '#lib/drag.svelte.ts';
  import { DRAG_IMAGE_OFFSET } from '#lib/pointer.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import type { Candidate, HomeGame, MenuEntry, SettingValues } from '#lib/types.ts';
  import Keybinding from './Keybinding.svelte';
  import Menu from './Menu.svelte';
  import SplitButton from './SplitButton.svelte';

  type View = SettingValues['home-view'];
  type Order = SettingValues['home-order'];

  let {
    games,
    candidates,
    known,
    view,
    order,
    running,
    starting,
    updates,
    shortcuts,
    keyOf,
    onview,
    onorder,
    onreorder,
    onopen,
    onlaunch,
    onprofile,
    onnewprofile,
    onattention,
    onoutside,
    onadd,
    menu,
    launchMenu,
    onkey,
  }: {
    /** The games in the order they show; null until they are read. */
    games: HomeGame[] | null;
    /** The supported games found on this PC (asked for while no game is managed). */
    candidates: Candidate[];
    /** The names of the games Stroma starts with mods; empty until they are read. */
    known: string[];
    view: View;
    order: Order;
    /** The ids of the games running or starting. */
    running: string[];
    /** Those of them Steam hasn't started yet. */
    starting: string[];
    /** How many mod updates each game has, by id, where known. */
    updates: Record<string, number>;
    /** The commands at the foot, those with a key (as VS Code's watermark lists them). */
    shortcuts: Command[];
    /** A command's shortcut in force (lib/commands.ts shownKey). */
    keyOf: (id: string) => string | undefined;
    onview: (view: View) => void;
    onorder: (order: Order) => void;
    /** The user's own order, after a move (ids). */
    onreorder: (ids: string[]) => void;
    /** Open a game (`profile`: that one of its). */
    onopen: (game: HomeGame, profile?: string) => void;
    onlaunch: (game: HomeGame) => void;
    /** Make a profile the one the game is played with. */
    onprofile: (game: HomeGame, profile: string) => void;
    onnewprofile: (game: HomeGame) => void;
    /** Open a game at what its card says needs attention. */
    onattention: (game: HomeGame, what: 'updates' | 'notes') => void;
    /** The plug on a game's art: whether it loads its mods when started outside Stroma (#75). */
    onoutside: (game: HomeGame) => void;
    /** Add a game (one of the candidates, or pick one). */
    onadd: (candidate?: Candidate) => void;
    /** The Explorer's menu of a game. */
    menu: (game: HomeGame) => MenuEntry[];
    /** The Launch button's other actions. */
    launchMenu: (game: HomeGame) => MenuEntry[];
    /** The Explorer's keys on a game; whether it was one. */
    onkey: (e: KeyboardEvent, game: HomeGame) => boolean;
  } = $props();
  /** Its rows' ids begin with it: two groups of tabs can show Home. */
  const uid = $props.id();

  const ART: Record<View, Art> = { banners: 'hero', covers: 'cover', list: 'header' };

  const modsText = (g: HomeGame) => {
    if (!g.mods) return 'No mods yet';
    const on = g.profiles.find((p) => p.name === g.game.profile)?.enabledCount;
    return on == null ? `${g.mods} mods` : `${on} of ${plural(g.mods, 'mod')} on`;
  };
  /** The library of a game that stands here twice. */
  const twin = (g: HomeGame) => libraryIfTwo(g.game, games?.map((other) => other.game) ?? []);
  const isRunning = (g: HomeGame) => running.includes(g.game.id);

  // --- The drop-downs (View, a game's profile, Launch's arrow): one open at a time
  let open = $state<{ of: string; entries: MenuEntry[]; x: number; y: number; above: number; keyboard: boolean }>();
  function drop(of: string, button: HTMLElement, keyboard: boolean, entries: MenuEntry[]) {
    if (open?.of === of) {
      open = undefined;
      return;
    }
    const r = button.getBoundingClientRect();
    open = { of, entries, x: r.left, y: r.bottom, above: r.top, keyboard };
  }

  const viewEntries = (): MenuEntry[] => [
    ...HOME_VIEWS.map(([id, label]) => ({ label, checked: id === view, run: () => onview(id) })),
    'separator',
    ...HOME_ORDERS.map(([id, label]) => ({ label, checked: id === order, run: () => onorder(id) })),
  ];
  const profileEntries = (g: HomeGame): MenuEntry[] => [
    ...g.profiles.map((p) => ({
      label: p.name,
      checked: p.main,
      run: () => !p.main && onprofile(g, p.name),
    })),
    'separator',
    {
      label: 'Open in Editor',
      run: () => {},
      submenu: g.profiles.map((p) => ({ label: p.name, run: () => onopen(g, p.name) })),
    },
    { label: 'New Profile...', run: () => onnewprofile(g) },
  ];
  function pageMenu(target: Element, keyboard: boolean): MenuEntry[] {
    const id = keyboard && target === list ? model.focused : target.closest<HTMLElement>('[data-game]')?.dataset.game;
    const at = ids().indexOf(id ?? '');
    const g = games?.[at];
    if (g) model.focus(g.game.id);
    if (!g) return [...viewEntries(), 'separator', { label: 'Add a Game...', run: () => onadd() }];
    return [
      { label: 'Open', keybinding: 'Enter', run: () => onopen(g) },
      { label: 'Profile', run: () => {}, submenu: profileEntries(g) },
      'separator',
      ...menu(g),
      'separator',
      { label: 'Move Up', keybinding: 'Alt+UpArrow', disabled: at === 0, run: () => moveBy(at, -1) },
      {
        label: 'Move Down',
        keybinding: 'Alt+DownArrow',
        disabled: at === ids().length - 1,
        run: () => moveBy(at, 1),
      },
    ];
  }

  // --- The user's own order
  const ids = () => games?.map((g) => g.game.id) ?? [];
  /** A game one place up or down; a gap counts from before the game, so down is the second one after it. */
  function moveBy(at: number, by: -1 | 1) {
    const to = by > 0 ? at + 2 : at - 1;
    if (to < 0 || to > ids().length) return;
    const id = ids()[at];
    onreorder(movedTo(ids(), at, to));
    model.focus(id);
  }

  let list = $state<HTMLElement>();
  const cards = () => [...(list?.querySelectorAll<HTMLElement>('[data-game]') ?? [])];
  const model = new ListState({
    keys: ids,
    labels: () => games?.map((g) => g.game.name) ?? [],
    // (as many as stand in the first row: the covers wrap as the window is wide)
    columns: () => {
      const tops = cards().map((c) => c.offsetTop);
      return Math.max(1, tops.filter((top) => top === tops[0]).length);
    },
    page: () => {
      const [first] = cards();
      const view = list?.closest('.home')?.clientHeight ?? 0;
      return first ? Math.max(1, Math.floor(view / first.offsetHeight) - 1) : 1;
    },
    reveal: (index) => reveal(list, `[data-index="${index}"]`),
    place: () => 'home',
    onopen: (id) => {
      const g = games?.find((x) => x.game.id === id);
      if (g) onopen(g);
    },
  });
  const self = {}; // (the games go nowhere else)
  /** Where the game being dragged is in the list. */
  const from = $derived.by(() => {
    const { dragged } = drag;
    return dragged?.kind === 'row' && dragged.of === self ? ids().indexOf(dragged.key) : -1;
  });
  /** The gap it would land in: null where that changes nothing. */
  let landing = $state<number | null>(null);
  /** The gap nearest the pointer: before or after the game it is nearest to, by the half it is on. */
  function gapAt(x: number, y: number): number | null {
    const boxes = cards().map((c) => c.getBoundingClientRect());
    const away = (r: DOMRect) => Math.hypot(Math.max(r.left - x, 0, x - r.right), Math.max(r.top - y, 0, y - r.bottom));
    const near = boxes.reduce((best, r, i) => (away(r) < away(boxes[best]) ? i : best), 0);
    const r = boxes[near];
    if (!r) return null;
    return near + Number(view === 'covers' ? x > (r.left + r.right) / 2 : y > (r.top + r.bottom) / 2);
  }
  /** On one of a game's own controls. */
  const onControl = (e: Event) => e.target instanceof Element && !!e.target.closest('button');
  function press(e: PointerEvent, id: string) {
    // (the card's own picture is at the pointer instead of a label)
    if (!onControl(e)) drag.press(e, () => ({ dragged: { kind: 'row', of: self, key: id }, label: '' }));
  }
  const drops: DropPlace = {
    scrolls: 'y',
    leave: () => (landing = null),
    over(_, { x, y }) {
      const gap = from < 0 ? null : gapAt(x, y);
      landing = gap === from || gap === from + 1 ? null : gap;
      return { accept: landing !== null };
    },
    drop(dragged) {
      const at = dragged.kind === 'row' ? ids().indexOf(dragged.key) : -1;
      if (landing !== null && at >= 0) onreorder(movedTo(ids(), at, landing));
    },
  };
  $effect(() => () => {
    const { dragged } = drag;
    if (dragged?.kind === 'row' && dragged.of === self) drag.end(false);
  });
  /** Tab goes into the active game's buttons only (listWidget.ts DOMFocusController.onTab). */
  const tab = (g: HomeGame) => (g.game.id === model.focused ? 0 : -1);

  function click(e: MouseEvent, g: HomeGame) {
    model.focus(g.game.id);
    if (!onControl(e)) onopen(g);
  }
  function keydown(e: KeyboardEvent) {
    if (e.target !== list) return; // (keys in a game's own buttons)
    const at = ids().indexOf(model.focused ?? '');
    const g = games?.[at];
    const by = e.altKey && !e.ctrlKey && !e.shiftKey && { ArrowUp: -1 as const, ArrowDown: 1 as const }[e.key];
    if (g && by) moveBy(at, by);
    else if (g && e.key === ' ') onopen(g);
    else if (!g || !onkey(e, g)) return void model.keydown(e);
    e.preventDefault();
  }

  // Ctrl+wheel steps through the views, one for each notch (a touchpad's small steps add up to one).
  const NOTCH = 100;
  let wheeled = 0;
  function wheel(node: HTMLElement) {
    const turn = (e: WheelEvent) => {
      if (!e.ctrlKey) return;
      e.preventDefault();
      if (Math.sign(e.deltaY) !== Math.sign(wheeled)) wheeled = 0;
      wheeled += e.deltaY;
      const steps = Math.trunc(wheeled / NOTCH);
      wheeled -= steps * NOTCH;
      const next = stepView(view, steps);
      if (next !== view) onview(next);
    };
    node.addEventListener('wheel', turn, { passive: false });
    return () => node.removeEventListener('wheel', turn);
  }
</script>

{#snippet profile(g: HomeGame)}
  <button
    tabindex={tab(g)}
    class={['chip', { active: open?.of === `profile:${g.game.id}` }]}
    aria-haspopup="menu"
    aria-label="Main profile: {g.game.profile}"
    {@attach hover({ text: 'Main profile: played by Launch and when the game is started outside Stroma' })}
    {@attach menuButton((b, keyboard) => drop(`profile:${g.game.id}`, b, keyboard, profileEntries(g)))}
  >
    <span class="codicon codicon-layers"></span><span class="chip-label">{g.game.profile}</span><span
      class="codicon codicon-chevron-down"
    ></span>
  </button>
{/snippet}

{#snippet status(g: HomeGame)}
  {#if g.notes}
    <button
      tabindex={tab(g)}
      class="chip"
      {@attach hover({ text: 'The game was updated: these mods replace files the update changed' })}
      onclick={() => onattention(g, 'notes')}
    >
      <span class="codicon codicon-warning"></span>{g.notes}
      {g.notes === 1 ? 'mod' : 'mods'} to check
    </button>
  {/if}
  {#if updates[g.game.id]}
    <button
      tabindex={tab(g)}
      class="chip"
      {@attach hover({ text: 'Show Updates' })}
      onclick={() => onattention(g, 'updates')}
    >
      <span class="codicon codicon-arrow-circle-up"></span>{updates[g.game.id]}
      {updates[g.game.id] === 1 ? 'update' : 'updates'}
    </button>
  {/if}
{/snippet}

{#snippet launch(g: HomeGame)}
  <SplitButton
    label={starting.includes(g.game.id) ? 'Starting' : isRunning(g) ? 'Running' : 'Launch'}
    icon="play"
    tip={launchProblem(g.game, running, starting) ?? `Launch ${g.game.name} with ${g.game.profile}`}
    disabled={!!launchProblem(g.game, running)}
    tabindex={tab(g)}
    onclick={() => onlaunch(g)}
    onmore={(b, keyboard) => drop(`launch:${g.game.id}`, b, keyboard, launchMenu(g))}
  />
{/snippet}

{#snippet picture(g: HomeGame)}
  {#await gameArt(g.game.appId, ART[view]) then url}
    {#if url}<img src={url} alt="" draggable="false" />{:else}<span class="no-art codicon codicon-game"></span>{/if}
  {/await}
  <!-- (the game's states, in the art's top right corner; the list's small art has their icons alone) -->
  <div class="badges">
    {#if !g.game.install}
      {@render badge('warning', 'Not installed', "The game isn't installed on this PC")}
    {:else if !g.game.supported}
      {@render badge('info', "Can't be launched yet", launchProblem(g.game, []) ?? '')}
    {/if}
    {#if g.game.outside !== 'unsupported'}
      {const on = $derived(g.game.outside === 'on')}
      <!-- (the plug switches it: bright when on, faded when off; not while the game runs) -->
      <button
        tabindex={tab(g)}
        class={['badge', 'plug', { off: !on }]}
        role="switch"
        aria-checked={on}
        aria-label={OUTSIDE}
        disabled={isRunning(g)}
        {@attach hover({
          text: isRunning(g)
            ? `${g.game.name} is running`
            : on
              ? `${outsideTip(g.game)}. Click to turn this off`
              : 'Started from its store or a shortcut, the game has no mods. Click to load them then too',
        })}
        onclick={() => onoutside(g)}
      >
        <span class="codicon codicon-plug"></span>
      </button>
    {/if}
  </div>
{/snippet}

{#snippet badge(icon: string, text: string, tip: string, label = text)}
  <span class="badge" role="img" aria-label={label} {@attach hover({ text: tip })}>
    <span class="codicon codicon-{icon}"></span>{#if text}<span class="badge-text">{text}</span>{/if}
  </span>
{/snippet}

{#snippet title(g: HomeGame)}<span class="title">{g.game.name}</span>{/snippet}
{#snippet place(g: HomeGame)}{#if twin(g)}<span class="detail place" {@attach hover({ text: twin(g)! })}>
      In {twin(g)}
    </span>{/if}{/snippet}

<div
  class="home"
  tabindex="-1"
  {@attach games?.length === 0 && takesFocus()}
  {@attach scrollbar()}
  {@attach keepsScroll('home')}
  {@attach takesDrops(drops)}
  {@attach contextmenu(pageMenu)}
  {@attach wheel}
>
  <div class="page">
    {#if games?.length}
      <header>
        <h1>Games</h1>
        <button
          class="monaco-button secondary tool"
          aria-haspopup="menu"
          {@attach menuButton((b, keyboard) => drop('view', b, keyboard, viewEntries()))}
        >
          <span class="codicon codicon-{HOME_VIEWS.find(([id]) => id === view)?.[2]}"></span>View<span
            class="codicon codicon-chevron-down"
          ></span>
        </button>
        <button class="monaco-button secondary tool" onclick={() => onadd()}>
          <span class="codicon codicon-add"></span>Add a Game...
        </button>
      </header>
      <div
        class={[`games list-rows ${view}`, { dragging: from >= 0, 'element-focused': model.focused !== null }]}
        role="listbox"
        aria-label="Games"
        aria-activedescendant={model.focused === null ? undefined : `${uid}-${model.focused}`}
        tabindex="0"
        bind:this={list}
        onkeydown={keydown}
        {@attach takesFocus()}
        {@attach keepsFocus()}
      >
        {#each games as g, i (g.game.id)}
          <!-- svelte-ignore a11y_click_events_have_key_events (the list takes the keys) -->
          <div
            id="{uid}-{g.game.id}"
            class={[
              'card',
              {
                large: view === 'banners' && i === 0,
                'drop-before': landing === i,
                'drop-after': landing === games.length && i === games.length - 1,
                dragged: from === i,
                focused: g.game.id === model.focused,
              },
            ]}
            role="option"
            tabindex="-1"
            aria-selected={g.game.id === model.focused}
            aria-label={[g.game.name, twin(g)].filter(Boolean).join(', ')}
            data-game={g.game.id}
            data-index={i}
            onpointerdown={(e) => press(e, g.game.id)}
            onclick={(e) => click(e, g)}
          >
            {#if view === 'covers'}
              <div class="art">
                {@render picture(g)}
                <div class="over">{@render launch(g)}</div>
              </div>
              {@render title(g)}
              <span class="detail">{modsText(g)}</span>
              {@render place(g)}
              <div class="chips">{@render profile(g)}{@render status(g)}</div>
            {:else}
              <div class="art">{@render picture(g)}</div>
              <div class="text">
                {@render title(g)}
                <span class="detail">{modsText(g)} · {playedText(g.lastPlayed)}</span>
                {@render place(g)}
                <div class="chips">{@render profile(g)}{@render status(g)}</div>
              </div>
              {@render launch(g)}
            {/if}
          </div>
        {/each}
      </div>
    {:else if games}
      <div class="none">
        <h1>Add your first game</h1>
        <p class="detail">Stroma finds the games you have installed through Steam.</p>
        {#each candidates as c, i (i)}
          <button class="monaco-button primary tool" onclick={() => onadd(c)}>
            <span class="codicon codicon-add"></span>Add {c.name}
          </button>
        {/each}
        <button class="monaco-button {candidates.length ? 'secondary' : 'primary'} tool" onclick={() => onadd()}>
          <span class="codicon codicon-add"></span>{candidates.length ? 'Add Another Game...' : 'Add a Game...'}
        </button>
        <h2>How it works</h2>
        <p>
          Each game you add gets its own folder in a Stroma library (a Stroma folder on the game's drive), with its mods
          and profiles. The game's own folder stays untouched.
        </p>
        {#if known.length}
          <p class="detail">
            Stroma can start these with mods: {known.join(', ')}. Other games can be added to organise their mods.
          </p>
        {/if}
      </div>
    {/if}
    <footer>
      {#each shortcuts.filter((c) => keyOf(c.id)) as c (c.id)}
        <button class="shortcut" onclick={c.run}>
          <span class="codicon codicon-{c.icon ?? 'blank'}"></span>{c.label}<Keybinding keys={keyOf(c.id) ?? ''} />
        </button>
      {/each}
    </footer>
  </div>
</div>

{#if games?.[from]}
  <!-- (outside the page, which would hold a fixed place to itself) -->
  <div
    class={['drag-image', { tall: view === 'covers' }]}
    style:left="{drag.x + DRAG_IMAGE_OFFSET.x}px"
    style:top="{drag.y + DRAG_IMAGE_OFFSET.y}px"
    aria-hidden="true"
  >
    <div class="drag-picture">{@render picture(games[from])}</div>
    <span class="name">{games[from].game.name}</span>
  </div>
{/if}

{#if open}
  <Menu
    entries={open.entries}
    x={open.x}
    y={open.y}
    above={open.above}
    selectFirst={open.keyboard}
    onclose={() => (open = undefined)}
  />
{/if}

<style>
  .home {
    flex: 1;
    min-height: 0;
    overflow: auto;
    container-type: inline-size;
    font-size: 13px;
    color: var(--fg);
    background: var(--editor-bg);
  }
  .page {
    display: flex;
    flex-direction: column;
    box-sizing: border-box;
    min-height: 100%;
    max-width: 1200px;
    margin: 0 auto;
    padding: 32px 40px 12px;
  }
  @container (max-width: 700px) {
    .page {
      padding: 20px 16px 12px;
    }
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 16px;
  }
  h1 {
    flex: 1;
    margin: 0;
    font-size: var(--font-heading1);
    font-weight: var(--font-semibold);
    line-height: normal;
  }
  h2 {
    margin: 24px 0 5px;
    font-size: var(--font-heading2);
    font-weight: var(--font-semibold);
  }
  .codicon {
    font-size: 16px;
  }
  .detail {
    color: var(--fg-description);
  }
  .place {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  /* A game */
  .card {
    position: relative;
    cursor: pointer;
  }
  /* (the place it leaves: faded, its outline dashed) */
  .card.dragged {
    opacity: 0.35;
    outline: 1px dashed var(--fg-description);
    outline-offset: -1px;
  }
  /* (while one is dragged, the others don't answer the pointer: no hovers, no tips) */
  .games.dragging {
    pointer-events: none;
  }
  /* What is being dragged, at the pointer */
  .drag-image {
    position: fixed;
    z-index: 1000;
    width: 240px;
    overflow: hidden;
    border-radius: var(--radius-l);
    outline: 1px solid var(--focus);
    background: var(--widget-bg);
    box-shadow: 0 4px 16px var(--widget-shadow);
    opacity: 0.95;
    pointer-events: none;
  }
  .drag-image.tall {
    width: 130px;
  }
  .drag-picture {
    display: flex;
    align-items: center;
    justify-content: center;
    height: 84px;
  }
  .tall .drag-picture {
    height: 195px;
  }
  .drag-image .name {
    display: block;
    padding: 5px 10px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 13px;
    font-weight: var(--font-semibold);
    color: var(--fg);
  }
  .title {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    text-align: left;
    font-size: 14px;
    font-weight: var(--font-semibold);
    line-height: 20px;
  }
  .games:focus .card.focused {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }
  .art {
    position: relative;
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
    background: var(--widget-bg);
  }
  /* The game's states on its art: dark pills that read on any picture (VS Code's badge sizes) */
  .badges {
    position: absolute;
    top: 6px;
    right: 6px;
    z-index: 1;
    display: flex;
    gap: 4px;
  }
  .badge {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: 20px;
    padding: 0 6px;
    border-radius: 10px;
    font-size: 11px;
    white-space: nowrap;
    color: #fff;
    background: rgba(0, 0, 0, 0.7);
  }
  .badge .codicon {
    font-size: 14px;
  }
  .plug {
    border: none;
    cursor: pointer;
  }
  .plug:hover {
    background: rgba(0, 0, 0, 0.85);
  }
  .plug.off,
  .plug:disabled {
    opacity: 0.5;
  }
  .plug:disabled {
    cursor: default;
  }
  .list .badges {
    top: 4px;
    right: 4px;
  }
  .list .badge-text {
    display: none;
  }
  .art img,
  .drag-picture img {
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
  .no-art {
    font-size: 40px;
    color: var(--fg-disabled);
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px;
    max-width: 100%;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    max-width: 100%;
    box-sizing: border-box;
    height: 22px;
    padding: 0 6px;
    font-size: 12px;
    line-height: 20px;
    white-space: nowrap;
    border: 1px solid var(--button-secondary-border);
    border-radius: var(--radius-s);
    background: var(--button-secondary-bg);
    color: var(--button-secondary-fg);
  }
  .chip:hover,
  .chip.active {
    background: var(--button-secondary-hover);
  }
  .chip-label {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .chips .codicon {
    font-size: 14px;
  }
  .chips .codicon-warning {
    color: var(--warning);
  }
  .chips .codicon-arrow-circle-up {
    color: var(--charts-blue);
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
  }

  /* Banners: the picture behind, fading into the editor's colour under the text */
  .banners .card {
    display: flex;
    align-items: center;
    gap: 16px;
    box-sizing: border-box;
    min-height: 104px;
    margin-bottom: 10px;
    padding: 14px 18px;
    border: 1px solid var(--button-secondary-border);
    border-radius: var(--radius-l);
  }
  .banners .card:hover {
    border-color: var(--focus);
  }
  .banners .large {
    min-height: 190px;
    align-items: flex-end;
  }
  .banners .large .title {
    font-size: var(--font-heading1);
    line-height: 34px;
  }
  .banners .art {
    position: absolute;
    inset: 0;
    border-radius: inherit;
  }
  .banners .art img {
    object-position: center 30%;
  }
  .banners .art::after {
    content: '';
    position: absolute;
    inset: 0;
    background: linear-gradient(
      90deg,
      color-mix(in srgb, var(--editor-bg) 95%, transparent),
      color-mix(in srgb, var(--editor-bg) 70%, transparent) 45%,
      color-mix(in srgb, var(--editor-bg) 10%, transparent)
    );
  }
  .banners .text,
  .banners .card > :global(.monaco-button-dropdown) {
    position: relative;
  }
  .banners .detail {
    color: var(--fg);
  }

  /* Covers: Launch comes up over the picture */
  .covers {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(180px, 1fr));
    gap: 24px 20px;
  }
  .covers .card {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
    min-width: 0;
    max-width: 240px;
    border-radius: var(--radius-l);
  }
  .covers .art {
    position: relative;
    width: 100%;
    aspect-ratio: 2 / 3;
    margin-bottom: 4px;
    border-radius: var(--radius-l);
  }
  .covers .card:hover .art {
    outline: 1px solid var(--focus);
  }
  .over {
    position: absolute;
    inset: auto 0 0;
    display: flex;
    justify-content: center;
    padding: 40px 0 12px;
    background: linear-gradient(transparent, rgba(0, 0, 0, 0.75));
    opacity: 0;
  }
  .covers .card:hover .over,
  .over:focus-within {
    opacity: 1;
  }

  /* List */
  .list .card {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 8px;
    border-radius: var(--radius-l);
  }
  .list .card:hover {
    background: var(--list-hover);
  }
  .list .art {
    flex-shrink: 0;
    width: 152px;
    height: 71px;
    border-radius: var(--radius-s);
  }

  /* Where a dragged game lands: an editor tab's line, in the gap */
  .drop-before::before,
  .drop-after::after {
    content: '';
    position: absolute;
    z-index: 2;
    background: var(--tab-drop-border);
    pointer-events: none;
  }
  .games:not(.covers) .drop-before::before,
  .games:not(.covers) .drop-after::after {
    left: 0;
    right: 0;
    height: 3px;
    border-radius: 2px;
  }
  .banners .drop-before::before {
    top: -7px;
  }
  .banners .drop-after::after {
    bottom: -7px;
  }
  .list .drop-before::before {
    top: -1px;
  }
  .list .drop-after::after {
    bottom: -1px;
  }
  .covers .drop-before::before,
  .covers .drop-after::after {
    top: 0;
    bottom: 0;
    width: 3px;
    border-radius: 2px;
  }
  .covers .drop-before::before {
    left: -11px;
  }
  .covers .drop-after::after {
    right: -11px;
  }

  .none {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
    max-width: 520px;
    margin: auto;
  }
  .none h1 {
    flex: none;
  }
  .none p {
    margin: 0;
    line-height: 1.4em;
  }

  /* The foot: the watermark's rows (28 px, descriptionForeground, the toolbar's hover) side by side */
  footer {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 4px 12px;
    margin-top: auto;
    padding-top: 24px;
    color: var(--fg-description);
  }
  .shortcut {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 28px;
    padding: 0 8px;
    border-radius: var(--radius-s);
  }
  .shortcut:hover {
    background: var(--toolbar-hover);
  }
</style>
