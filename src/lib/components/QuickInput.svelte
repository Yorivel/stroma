<script lang="ts">
  /*
   * VS Code's quick input (platform/quickinput/browser/*, media/quickInput.css, contrib/modernUI/.../roundedCorners.css,
   * padding.css, frostedGlass.css): the box at the top centre, over the title bar, for picking from a list (quick
   * pick) or typing a value (input box). Typing filters with VS Code's matcher (lib/filters.ts: as typed, the label's
   * start, word initials, or anywhere), best matches first, the matched letters bold and blue. Up / Down (wrapping),
   * PageUp / PageDown and Ctrl+Home / End move; Enter chooses; Escape or a click outside closes. The pointer only
   * highlights a row; it doesn't move the active one. It shows while `request` is set, and sets it back to null when it
   * closes.
   * It can be dragged by its title bar or the padding around the field (the grab cursor shows there), as VS Code's
   * (quickInputController.ts QuickInputDragAndDropController, checked live): it stays inside the window, keeps clear of
   * the window buttons while in the title bar, snaps within 20 px to the top, to a quarter of the window's height and to
   * the centre, and keeps its place (as fractions of the window) until a double-click there puts it back. Snapped to the
   * top and the centre at once it is docked: the title bar's command center hides while it is open there
   * (commandCenterControl.ts).
   * Multi-select (`canPickMany`, measured live against an extension's showQuickPick): a checkbox on each row (a click
   * on the row toggles it), one before the field toggling all, "N Selected" in a badge at the field's right end and
   * OK after it; Enter accepts. There the arrows take the focus into the list, where Space toggles the active row
   * (quickInput.ts QuickPick.focus); typing goes on in the field.
   * Tab stays in the box (quickInputController.ts, its own Tab handling).
   */
  import { hover } from '#lib/hover.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import Keybinding from './Keybinding.svelte';
  import { tick, untrack } from 'svelte';
  import LoadState from './LoadState.svelte';
  import { READING } from '#lib/loaded.ts';
  import { reveal } from '#lib/dom.ts';
  import { contextMenu } from '#lib/contextmenu.svelte.ts';
  import { holdFocus } from '#lib/focus.ts';
  import { matchesFuzzy, type Match } from '#lib/filters.ts';
  import { pieces } from '#lib/find.ts';
  import { navigate } from '#lib/keys.ts';
  import { trackPointer } from '#lib/pointer.ts';
  import type { PickItem, QuickRequest } from '#lib/types.ts';

  let {
    request = $bindable(),
    place = $bindable(null),
  }: {
    request: QuickRequest | null;
    /** Where it was dragged: its top and its centre as fractions of the window; null for the default place (docked:
     *  the title bar's command center hides under it then, TitleBar.svelte). Remembered: State.toml. */
    place?: { top: number; centre: number } | null;
  } = $props();

  /** Its place by default: 6 px from the window's top (over the title bar, as with the command center: layout.ts). */
  const TOP = 5; // (6 px from the window's top edge as VS Code; our page starts 1 px lower: app.css --title-height)
  /** Its width: 62 % of the window, at most 600 px (quickInputController.ts). */
  const WIDTH_RATIO = 0.62;
  const MAX_WIDTH = 600;
  /** A drag snaps to a place within this many px; the second place to snap to is this far down the window. */
  const SNAP = 20;
  const SNAP_TOP_RATIO = 0.25;
  /** Room kept for the window buttons while it is dragged into the title bar. */
  const WINDOW_BUTTONS = 140;

  let windowWidth = $state(window.innerWidth);
  let windowHeight = $state(window.innerHeight);
  let widget = $state<HTMLDivElement>();
  const width = $derived(Math.min(windowWidth * WIDTH_RATIO, MAX_WIDTH));
  /** The list's height: 40 % of the window, in whole pairs of 22 px rows, plus 6 px that shows there is more to
   *  scroll (quickInputController.ts:1020, quickInputList.ts:1388-1394; checked live). */
  const listHeight = $derived(Math.floor((windowHeight * 0.4) / 44) * 44 + 6);
  /** Rows a PageUp / PageDown moves by: as many as show. */
  const visibleRows = $derived(Math.floor(listHeight / 22));

  let input = $state<HTMLInputElement>();
  let list = $state<HTMLDivElement>();
  let value = $state('');
  /** The active row as last moved to; `active` keeps it within the matches. */
  let wanted = $state(0);

  /** A multi-select pick's checked items (their ids). */
  let checked = $state<string[]>([]);

  /** Gives the focus back to what had it before the box opened (one request after another: before the first). */
  let giveBack: ReturnType<typeof holdFocus> | null = null;
  function leave() {
    giveBack?.(widget);
    giveBack = null;
  }

  /** The request that shows. One that another takes the place of, or that is closed from outside, is cancelled too: what
   *  waits for its answer goes on (VS Code's quick pick hides and answers with nothing). */
  let shown: QuickRequest | null = null;
  $effect(() => {
    const before = shown;
    shown = request;
    if (before && before !== request) untrack(() => before.oncancel?.());
  });

  // A new request: its starting text (selected), its starting row active (default the first).
  $effect(() => {
    if (!request) return leave(); // (closed from outside)
    // (another mode of the box as something was typed: the text and the caret stay)
    const typed = giveBack !== null && request.prefix !== undefined && untrack(() => value) === request.value;
    giveBack ??= holdFocus();
    value = request.value ?? '';
    checked = request.items?.filter((it) => it.picked).map((it) => it.id) ?? [];
    // (a multi-select pick opens with no row active, as VS Code's: the arrows start at the first)
    wanted = request.canPickMany ? -1 : Math.max(0, request.items?.findIndex((it) => it.id === request?.active) ?? 0);
    const hidden = request.hideInput;
    tick().then(() => {
      if (hidden) list?.focus();
      else {
        input?.focus();
        const prefix = request?.prefix?.length ?? 0;
        // (what stands after the prefix is selected, as VS Code's quickAccess.ts adjustValueSelection)
        if (!typed) input?.setSelectionRange(Math.min(prefix, value.length), value.length);
      }
    });
  });

  /** What is typed, without the mode's prefix. */
  const sought = $derived((request?.prefix ? value.replace(request.prefix, '') : value).trim());

  /** It is a pick from a list, not a value to type. */
  const listed = $derived(!!(request?.items || request?.find));
  /** Whether the rows show their groups: matches of a search are in an order of their own. */
  const groups = $derived(!sought || !!request?.find);
  /** The items that match, best first (an earlier match first, then the list's own order), with their ranges. */
  const matches = $derived.by(() => {
    const q = sought;
    if (request?.find)
      return request.find(q).map((item, order) => ({
        item,
        hits: (q && matchesFuzzy(q, item.label)) || [],
        descriptionHits: (q && item.description && matchesFuzzy(q, item.description)) || [],
        order,
      }));
    const items = request?.items;
    if (!items) return [];
    const out: { item: PickItem; hits: Match[]; descriptionHits: Match[]; order: number }[] = [];
    items.forEach((item, order) => {
      const hits = q ? matchesFuzzy(q, item.label) : [];
      // (VS Code's matchOnDescription: the description is searched too, its matches highlighted)
      const inDescription =
        q && request?.matchOnDescription && item.description ? matchesFuzzy(q, item.description) : null;
      if (hits || inDescription) out.push({ item, hits: hits ?? [], descriptionHits: inDescription ?? [], order });
    });
    if (q) out.sort((a, b) => (a.hits[0]?.start ?? 0) - (b.hits[0]?.start ?? 0) || a.order - b.order);
    return out;
  });
  const noMatches = $derived(typeof request?.noMatches === 'function' ? request.noMatches() : request?.noMatches);
  const active = $derived(wanted < 0 ? -1 : Math.min(wanted, Math.max(0, matches.length - 1)));
  const problem = $derived(request && !listed && request.validate ? request.validate(value) : null);
  /** Under a typed value's field: the problem, else the prompt with how to confirm, else just how to confirm
   *  (quickInput.ts InputBox.prompt, QuickInput.noPromptMessage). */
  const message = $derived(
    problem ??
      (request?.prompt
        ? `${request.prompt} (Press 'Enter' to confirm or 'Escape' to cancel)`
        : "Press 'Enter' to confirm your input or 'Escape' to cancel"),
  );
  const rowId = (i: number) => `quick-input-row-${i}`;

  /** Closes it; `cancelled` (Escape, a click outside) tells the request, a pick or a value doesn't. */
  function close(cancelled = true) {
    const { oncancel } = request ?? {};
    shown = null;
    request = null;
    leave(); // (before what was chosen runs: a window it opens gives the focus back to the same place)
    if (cancelled) oncancel?.();
  }

  // The active item, as it changes: the request's live preview (VS Code's onDidChangeActive).
  let lastActive: PickItem | null = null;
  $effect(() => {
    const item = request ? (matches[active]?.item ?? null) : null;
    if (!item) {
      lastActive = null;
      return;
    }
    if (item !== lastActive) {
      lastActive = item;
      request?.onactive?.(item);
    }
  });

  /** Moves the active row on by one, wrapping (Ctrl+Tab pressed again). */
  export function step(by: -1 | 1) {
    if (matches.length) moveTo((active + by + matches.length) % matches.length);
  }

  function moveTo(i: number) {
    wanted = i;
    reveal(list, `#${rowId(i)}`);
    if (request?.canPickMany) list?.focus({ preventScroll: true });
  }

  function choose(i: number) {
    const m = matches[i];
    if (!request || !m || m.item.disabled) return;
    if (request.canPickMany) {
      wanted = i;
      toggle(m.item.id);
      return;
    }
    const { onpick, keepOpen } = request;
    wanted = i;
    if (!keepOpen) close(false);
    onpick?.(m.item);
  }

  /** An item's button: the request's, and the row becomes the active one. */
  function pressButton(i: number) {
    const m = matches[i];
    if (!request || !m) return;
    wanted = i;
    request.onbutton?.(m.item);
  }

  function toggle(id: string) {
    checked = checked.includes(id) ? checked.filter((c) => c !== id) : [...checked, id];
  }

  /** The box before the field: all the shown rows checked, or none if they all are. */
  const allChecked = $derived(matches.length > 0 && matches.every((m) => checked.includes(m.item.id)));
  function toggleAll() {
    const shown = matches.filter((m) => !m.item.disabled).map((m) => m.item.id);
    checked = allChecked ? checked.filter((id) => !shown.includes(id)) : [...new Set([...checked, ...shown])];
  }

  /** OK (or Enter) in a multi-select pick: the checked items, in the list's order. */
  function accept() {
    if (!request) return;
    const { onaccept, items } = request;
    close(false);
    onaccept?.((items ?? []).filter((it) => checked.includes(it.id)));
  }

  function submit() {
    if (!request || problem || !value.trim()) return;
    const { onsubmit } = request;
    close(false);
    onsubmit?.(value.trim());
  }

  /** Whether a press is on what drags the box: the title bar, or the header itself (its padding, not the field). */
  const onDragArea = (target: EventTarget | null) =>
    target instanceof Element &&
    (target.closest('.quick-input-titlebar') !== null || target.classList.contains('quick-input-header'));

  /** Drags the box; see the module comment. */
  function drag(e: PointerEvent) {
    if (e.button !== 0 || !widget || !onDragArea(e.target)) return;
    e.preventDefault(); // (the field keeps the focus)
    const box = widget.getBoundingClientRect();
    const grab = { x: e.clientX - box.left, y: e.clientY - box.top };
    const titleBar = parseFloat(getComputedStyle(document.documentElement).getPropertyValue('--title-height'));
    trackPointer(e, {
      move: (ev) => {
        const [w, h] = [box.width, box.height];
        const [snapTop, snapQuarter] = [TOP, Math.round(windowHeight * SNAP_TOP_RATIO)];
        const snapCentre = Math.round(windowWidth / 2) - Math.round(w / 2);
        let top = Math.max(0, Math.min(ev.clientY - grab.y, windowHeight - h));
        let left = ev.clientX - grab.x;
        if (top < titleBar) left = Math.min(left, windowWidth - w - WINDOW_BUTTONS);
        if (Math.abs(top - snapTop) < SNAP) top = snapTop;
        if (Math.abs(top - snapQuarter) < SNAP) top = snapQuarter;
        left = Math.max(0, Math.min(left, windowWidth - w));
        if (Math.abs(left - snapCentre) < SNAP) left = snapCentre;
        // Snapped to the top and the centre it is docked again: back in its default place.
        place =
          top === snapTop && left === snapCentre
            ? null
            : { top: top / windowHeight, centre: (left + w / 2) / windowWidth };
      },
    });
  }

  function keydown(e: KeyboardEvent) {
    const n = matches.length;
    // (Up / Down only: Home / End move the caret in the field; Ctrl+Home / End below move in the list.)
    const step = navigate(e.key, active, n, { orientation: 'vertical', homeEnd: false });
    if (e.key === 'Escape') close();
    else if (step !== null) moveTo(step);
    else if (e.key === 'PageDown' && n) moveTo(Math.min(n - 1, active + visibleRows - 1));
    else if (e.key === 'PageUp' && n) moveTo(Math.max(0, active - visibleRows + 1));
    else if (e.ctrlKey && e.key === 'End' && n) moveTo(n - 1);
    else if (e.ctrlKey && e.key === 'Home' && n) moveTo(0);
    else if (e.key === 'Enter') {
      if (request?.canPickMany) accept();
      else if (listed) choose(active);
      else submit();
    } else if (e.key === ' ' && request?.canPickMany && list?.contains(e.target as Node)) choose(active);
    else {
      // (typed with the focus in the list: the field gets it)
      if (e.key.length === 1 && !e.ctrlKey && !e.altKey && !e.metaKey) input?.focus();
      return;
    }
    e.preventDefault();
  }

  /** The keys of the whole box: Tab goes round in it (what is behind it isn't to be reached while it is open). */
  function boxKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && !e.defaultPrevented) {
      e.preventDefault();
      close(); // (from one of its buttons)
      return;
    }
    if (e.key !== 'Tab' || e.ctrlKey || e.altKey || e.metaKey || !widget) return;
    const stops = [...widget.querySelectorAll<HTMLElement>('button, input, [tabindex="0"]')].filter(
      (el) => el.tabIndex >= 0 && el.checkVisibility(),
    );
    if (!stops.length) return;
    // (from the list, whose rows the field moves through: as from the field)
    const at = stops.indexOf((list?.contains(e.target as Node) && input ? input : e.target) as HTMLElement);
    const next = at + (e.shiftKey ? -1 : 1);
    stops[(next + stops.length) % stops.length].focus();
    e.preventDefault();
  }
</script>

<!-- Escape closes it with the focus elsewhere too (VS Code's closeQuickOpen while inQuickOpen): only an input box that
     ignores focus out is open without the focus. -->
<!-- It closes as the focus leaves it (quickInputController.ts:373-377), unless it ignores that; its box's menu is part
     of it (textInputActions.ts). -->
<svelte:document
  onfocusin={(e) => {
    const [from, to] = [e.relatedTarget, e.target];
    const inside = (el: EventTarget | null) => el instanceof Node && !!widget?.contains(el);
    if (request && !request.ignoreFocusOut && inside(from) && !inside(to) && !contextMenu.open) close();
  }}
/>
<svelte:window
  bind:innerWidth={windowWidth}
  bind:innerHeight={windowHeight}
  onkeyup={(e) => request?.whileCtrl && e.key === 'Control' && choose(active)}
  onblur={() => request?.whileCtrl && close()}
  onkeydowncapture={(e) => {
    if (!request || e.key !== 'Escape' || contextMenu.open || widget?.contains(document.activeElement)) return;
    e.preventDefault();
    e.stopPropagation();
    close();
  }}
/>

{#if request}
  {const { title, placeholder } = $derived(request)}
  <!-- A click outside closes it, as in VS Code (it closes when it loses focus), unless it ignores focus out. -->
  {#if !request.ignoreFocusOut}<div class="backdrop" role="presentation" onpointerdown={() => close()}></div>{/if}
  <!-- (Focusable, as VS Code's: the focus it gets goes on to the field.) -->
  <div
    class={['quick-input-widget glass', { docked: !place }]}
    role="dialog"
    tabindex="-1"
    aria-label={title || placeholder}
    bind:this={widget}
    onfocus={(e) => e.target === e.currentTarget && input?.focus()}
    style:top="{place ? Math.round(windowHeight * place.top) : TOP}px"
    style:left="{Math.round(windowWidth * (place?.centre ?? 0.5) - width / 2)}px"
    style:width="{width}px"
    onkeydown={boxKeydown}
    onpointerdown={drag}
    ondblclick={(e) => onDragArea(e.target) && (place = null)}
  >
    {#if title}
      <!-- (VS Code's left and right action bars either side of the title; Stroma has no left buttons) -->
      <div class="quick-input-titlebar">
        <div class="action-bar left"></div>
        <div class="quick-input-title">{title}</div>
        <div class="action-bar right">
          {#each request.buttons ?? [] as button (button.tooltip)}
            <button
              class="icon-button small"
              aria-label={button.tooltip}
              {@attach hover({ text: button.tooltip })}
              onclick={button.run}
            >
              <span class="codicon codicon-{button.icon}"></span>
            </button>
          {/each}
        </div>
      </div>
    {/if}
    <div class={['quick-input-header', { 'no-input': request.hideInput, 'show-checkboxes': request.canPickMany }]}>
      {#if request.canPickMany}
        <button
          class="monaco-checkbox quick-input-check-all"
          role="checkbox"
          aria-checked={allChecked}
          aria-label="Toggle all checkboxes"
          {@attach hover({ text: 'Toggle all checkboxes' })}
          onclick={toggleAll}
        >
          {#if allChecked}<span class="codicon codicon-check"></span>{/if}
        </button>
      {/if}
      {#if !request.hideInput}<div class={['quick-input-box monaco-inputbox', { invalid: problem }]}>
          <input
            bind:this={input}
            bind:value
            type={request.password ? 'password' : 'text'}
            {placeholder}
            aria-label={placeholder}
            spellcheck="false"
            oninput={() => request?.ontype?.(value)}
            onkeydown={keydown}
            role="combobox"
            aria-expanded={listed}
            aria-controls="quick-input-list"
            aria-activedescendant={listed && active >= 0 ? rowId(active) : undefined}
          />
          {#if request.canPickMany}<div class="quick-input-count">
              <span class="monaco-count-badge">{checked.length} Selected</span>
            </div>{/if}
        </div>{/if}
      {#if request.canPickMany}<div class="quick-input-action">
          <button class="monaco-button primary" onclick={accept}>{request.accept ?? 'OK'}</button>
        </div>{/if}
      {#if !listed}<div class={['quick-input-message', { invalid: problem }]}>{message}</div>{/if}
    </div>
    <!-- (VS Code's progress bar: 2 px between the header and the list, empty while nothing loads) -->
    <div class="quick-input-progress">
      {#if request.busy?.()}<LoadState of={READING} what="the list" />{/if}
    </div>
    {#if listed && !matches.length && noMatches}
      <div class="quick-input-list" role="status">
        <div class="row focused"><span class="label">{noMatches}</span></div>
      </div>
    {:else if listed && matches.length}
      <!-- (Without a field the list takes the focus and the keys, as VS Code's: hideInput.) -->
      <div
        class={['quick-input-list', { 'no-input': request.hideInput }]}
        id="quick-input-list"
        role="listbox"
        aria-label={request.hideInput ? title : undefined}
        tabindex={request.hideInput ? 0 : -1}
        aria-multiselectable={request.canPickMany}
        aria-activedescendant={(request.hideInput || request.canPickMany) && active >= 0 ? rowId(active) : undefined}
        onkeydown={keydown}
        style:max-height="{listHeight + 7}px"
        bind:this={list}
        {@attach scrollbar()}
      >
        {#each matches as { item, hits, descriptionHits }, i (i)}
          <!-- (The field keeps the focus and its keys move the active row, as VS Code's combobox does.) -->
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <div
            id={rowId(i)}
            class={[
              'row',
              {
                focused: i === active,
                disabled: item.disabled,
                separated: item.separator !== undefined && groups,
              },
            ]}
            role="option"
            tabindex="-1"
            aria-selected={i === active}
            aria-checked={request.canPickMany ? checked.includes(item.id) : undefined}
            aria-disabled={item.disabled}
            aria-label={item.ariaLabel && `${item.ariaLabel}${item.separator && groups ? `, ${item.separator}` : ''}`}
            onclick={() => choose(i)}
          >
            {#if request.canPickMany}<span class="monaco-checkbox" aria-hidden="true">
                {#if checked.includes(item.id)}<span class="codicon codicon-check"></span>{/if}
              </span>{/if}
            <span class="label">
              {#if item.icon}<span class="codicon codicon-{item.icon}"
                ></span>{' '}{/if}{#each pieces(item.label, hits) as piece}{#if piece.match}<span class="highlight">
                    {piece.text}
                  </span>{:else}{piece.text}{/if}{/each}{#if item.checked}<span class="codicon codicon-check"
                ></span>{/if}
            </span>
            {#if item.description}<span
                class="label-description description"
                {@attach hover({ text: item.description, whenCut: true })}
              >
                {#each pieces(item.description, descriptionHits) as piece}{#if piece.match}<span class="highlight">
                      {piece.text}
                    </span>{:else}{piece.text}{/if}{/each}
              </span>{/if}
            {#if item.keybinding}
              <span class="keys"><Keybinding keys={item.keybinding} /></span>
            {/if}
            {#if item.separator && groups}<span class="separator">{item.separator}</span>{/if}
            {#if item.button}
              <span class="item-actions">
                <button
                  class="icon-button small"
                  tabindex="-1"
                  aria-label={item.button.tooltip}
                  {@attach hover({ text: item.button.tooltip })}
                  onclick={(e) => {
                    e.stopPropagation();
                    pressButton(i);
                  }}
                >
                  <span class="codicon codicon-{item.button.icon}"></span>
                </button>
              </span>
            {/if}
          </div>
        {/each}
      </div>
    {/if}
  </div>
{/if}

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 950;
  }
  /* The widget (quickInput.css, roundedCorners.css:192, shadows); its place and width are set inline: the width is
     the content's, the border adds to it (602 px in all, as VS Code's). */
  .quick-input-widget {
    position: fixed;
    box-sizing: content-box;
    z-index: 960;
    display: flex;
    flex-direction: column;
    border: 1px solid var(--widget-border);
    border-radius: var(--radius-l);
    box-shadow: var(--shadow-xl);
    overflow: hidden;
  }
  /* What drags it shows the grab cursor (quickInput.css:80-163); the field keeps its own. */
  .quick-input-titlebar,
  .quick-input-title,
  .quick-input-header {
    cursor: grab;
  }
  .quick-input-titlebar {
    display: flex;
    padding-top: 2px;
    background: var(--quick-title-bg);
  }
  /* Its buttons, 20 px, 4 px apart and from the ends (quickInput.css .quick-input-*-action-bar; measured live, 1.146). */
  .action-bar {
    display: flex;
    align-items: center;
    flex-shrink: 0;
    cursor: default;
  }
  .action-bar.left {
    margin-left: 4px;
  }
  .action-bar.right {
    margin-right: 4px;
  }
  .action-bar .icon-button {
    margin-left: 4px;
    color: var(--fg-icon);
  }
  .quick-input-title {
    flex: 1;
    min-width: 0;
    padding: 3px 0;
    text-align: center;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .quick-input-header {
    padding: 6px 6px 4px;
  }
  .quick-input-header.no-input {
    padding: 0;
  }
  /* A multi-select pick's header (quickInput.css .quick-input-check-all, .quick-input-count, .quick-input-action;
     the badge's look measured live: Modern UI rounds it fully, 10 px text, 4 x 6 px). */
  .show-checkboxes {
    display: flex;
  }
  .show-checkboxes .quick-input-box {
    flex-grow: 1;
    position: relative;
    margin-left: 5px;
  }
  .monaco-checkbox {
    --checkbox-size: 15px;
    --checkbox-tick: 13px;
  }
  .quick-input-check-all {
    align-self: center;
    margin: 0;
  }
  .quick-input-count {
    position: absolute;
    right: 3px; /* (4 px in VS Code's filter, around the box's 1 px border: measured equal) */
    top: 0;
    bottom: 0;
    display: flex;
    align-items: center;
    pointer-events: none;
  }
  .monaco-count-badge {
    padding: 4px 6px;
    border-radius: 9999px;
    font-size: 10px;
    line-height: normal;
    background: var(--badge-bg);
    color: var(--badge-fg);
  }
  .quick-input-action {
    margin-left: 6px;
    display: flex;
    align-items: flex-start;
  }
  .row > .monaco-checkbox {
    align-self: flex-start;
    margin-top: 4px;
  }
  /* The input (app.css .monaco-inputbox). */
  .quick-input-box {
    border: 1px solid transparent; /* (input.border: none in Dark+, but it takes its pixel: 26 px tall, as captured) */
  }
  .quick-input-box input {
    padding: 4px 6px;
    line-height: 17px;
  }
  .quick-input-message {
    margin-top: -1px;
    padding: 5px;
    overflow-wrap: break-word;
  }
  .quick-input-message.invalid {
    margin-bottom: -2px;
    border: 1px solid var(--validation-error-border);
    border-top: 0;
    background: var(--validation-error-bg);
  }
  .quick-input-progress {
    height: 2px;
    flex-shrink: 0;
  }
  /* The list (quickInput.css, padding.css:301): 22 px rows; its height is set inline (listHeight, plus the padding). */
  .quick-input-list {
    outline: none; /* (the active row shows where the focus is) */
    overflow-y: auto;
    padding: 0 6px 7px;
    line-height: 22px;
  }
  .quick-input-list.no-input {
    margin-top: 2px;
  }
  .row {
    height: 22px;
    display: flex;
    align-items: center;
    padding: 0 4px;
    border-radius: var(--radius-s);
    cursor: pointer;
    white-space: nowrap;
  }
  .row:hover:not(.focused) {
    background: var(--list-hover);
  }
  .row.focused {
    background: var(--list-selected);
    color: var(--list-selected-fg);
  }
  /* High Contrast (no fills there): VS Code's outlines in contrastActiveBorder, inset 1 px - selected dotted, active
     solid, hovered dashed (measured live 2026-11-21, Dark High Contrast). */
  :global(:root[data-theme$='-hc']) .row:hover:not(.focused) {
    outline: 1px dashed var(--contrast-active-border);
    outline-offset: -1px;
  }
  :global(:root[data-theme$='-hc']) .row.focused {
    outline: 1px dotted var(--contrast-active-border);
    outline-offset: -1px;
  }
  .row.disabled {
    opacity: 0.5;
    cursor: default;
  }
  /* A group's first row: a line above it, its label 4 px from the right end in 11 px description colour
     (quickInput.css .quick-input-list-separator(-border), pickerGroup.border; measured live 2026-11-20). */
  .row.separated {
    box-sizing: border-box;
    border-top: 1px solid var(--picker-group-border);
  }
  /* (none on the first row; on the active row none while the list has the focus: quickInput.css:290, 440) */
  .row.separated:first-child {
    border-top-style: none;
  }
  .quick-input-list:focus .row.focused.separated {
    border-top-color: transparent;
  }
  .separator {
    margin-left: auto;
    flex-shrink: 0;
    font-size: 11px;
    color: var(--fg-description);
  }
  .label {
    margin-left: 5px;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* A label's icons (iconlabel.css: 16 px, text-bottom; icon.foreground, the row's colour while it is active). */
  .label .codicon {
    vertical-align: text-bottom;
    color: var(--fg-icon);
  }
  .row.focused .label .codicon {
    color: inherit;
  }
  /* An item's button at the row's right end, on the active or hovered row (quickInput.css
     .quick-input-list-entry-action-bar: 1 px down; its button 4 px after what precedes it). */
  .item-actions {
    display: none;
    margin-top: 1px;
    margin-left: auto;
  }
  .keys ~ .item-actions,
  .separator ~ .item-actions {
    margin-left: 0;
  }
  .row.focused .item-actions,
  .row:hover .item-actions {
    display: flex;
  }
  .item-actions .icon-button {
    margin-left: 4px;
  }
  .highlight {
    font-weight: bold;
    color: var(--list-highlight);
  }
  /* (on the focused row's selection colour: list.focusHighlightForeground, which Light+ makes light - checked live) */
  .row.focused .highlight {
    color: var(--list-focus-highlight);
  }
  .description {
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* Shortcuts as keycaps at the row's right end (keybindingLabel.css; colours from quickInputController.ts:1149-1171;
     Modern UI's padding.css:305). In the focused or hovered row only an outline in the text colour stays
     (quickInput.css:444-461). */
  .keys {
    margin-left: auto;
  }
  .row.focused .keys :global(.monaco-keybinding-key),
  .row:hover .keys :global(.monaco-keybinding-key) {
    background: none;
    border-color: color-mix(in srgb, currentColor 30%, transparent);
  }
  .row.focused .keys :global(.monaco-keybinding-key) {
    color: inherit;
  }
</style>
