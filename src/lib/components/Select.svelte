<script lang="ts" module>
  /** A value of a {@link Select}: what it stands for, its name, and what it does (shown under the open list). */
  export interface SelectOption {
    value: string;
    label: string;
    description?: string;
  }
</script>

<script lang="ts">
  /*
   * VS Code's select box, custom drawn as on Windows (base/browser/ui/selectBox/selectBoxCustom.ts, selectBox.css,
   * selectBoxCustom.css; the Settings editor's look from settingsEditor2.css). Measured live in 1.150 (2026-12-12).
   *
   * Closed: 26 px, the dropdown colours, 4 px corners, the value and a chevron 4 px from the right. A click, Enter,
   * Space or Alt+Up/Down opens it; Up / Down / Home / End change the value without opening it (the native select
   * underneath does that in VS Code).
   * Open: a list right under it (above it when there is no room below), as wide as it, 1 px border, 4 px corners, the
   * large shadow; rows 22 px with the label 8 px in, the default value marked "default" on the right in the picker
   * group colour. The focused row has the quick pick's focus colours, a hovered one the list's hover colour. Under the
   * list, a pane with the focused value's description (none if it has none). Arrows, Home, End and a typed letter move
   * the focus; Enter, Tab or a click choose it; Escape, a press outside or the window losing focus close it unchanged.
   * The focus goes back to the box when it closes.
   */
  import { navigate } from '#lib/keys.ts';

  let {
    options,
    value,
    defaultValue,
    label,
    width = 320,
    compact = false,
    onchange,
  }: {
    options: SelectOption[];
    value: string;
    /** Marked "default" in the open list. */
    defaultValue?: string;
    /** Its accessible name. */
    label: string;
    /** Its width in px (the Settings editor's: 320), or 'fill': its container's. */
    width?: number | 'fill';
    /** The panel toolbar's size (panel.css: 23 px, 2 px 23 px 2 px 8 px, 13.33 px text). */
    compact?: boolean;
    onchange: (value: string) => void;
  } = $props();

  /** Ties the box to its list (aria-controls, the options' ids). */
  const id = $props.id();

  /** The list's rows and its description pane (selectBoxCustom.ts: 22 px rows, the pane's 5 px / 6 px padding). */
  const ROW_HEIGHT = 22;

  let box = $state<HTMLButtonElement>();
  let list = $state<HTMLDivElement>();
  let open = $state(false);
  /** The focused row while open. */
  let focused = $state(0);
  /** Where the list goes (fixed, from the box's place), and whether it opens above the box. */
  let place = $state({ left: 0, top: 0, width: 0, above: false });

  const index = $derived(
    Math.max(
      0,
      options.findIndex((o) => o.value === value),
    ),
  );
  const description = $derived(open ? (options[focused]?.description ?? '') : '');

  function show() {
    if (!box) return;
    const r = box.getBoundingClientRect();
    // (a rough height for the choice; the real one is used once it is drawn)
    const height = options.length * ROW_HEIGHT + 2 + (options.some((o) => o.description) ? 48 : 0);
    const above = r.bottom + height > window.innerHeight && r.top - height >= 0;
    place = { left: r.left, top: above ? r.top : r.bottom, width: r.width, above };
    focused = index;
    open = true;
  }

  function close(choose: boolean) {
    if (!open) return;
    open = false;
    box?.focus();
    if (choose && options[focused] && options[focused].value !== value) onchange(options[focused].value);
  }

  // Open: the list takes the focus (VS Code's list does), so its keys go there.
  $effect(() => {
    if (open) list?.focus();
  });

  function boxKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' || e.key === ' ' || ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && e.altKey)) {
      e.preventDefault();
      show();
      return;
    }
    // (closed, the keys change the value straight away, as a native select's do; no wrapping)
    const to = navigate(e.key, index, options.length, { orientation: 'vertical', wrap: false });
    if (to !== null) {
      e.preventDefault();
      if (to !== index) onchange(options[to].value);
    }
  }

  function listKeydown(e: KeyboardEvent) {
    e.stopPropagation(); // (Escape is the list's, not the modal's)
    if (e.key === 'Enter' || e.key === 'Tab') close(true);
    else if (e.key === 'Escape') close(false);
    else if (e.key === 'PageDown' || e.key === 'PageUp') focused = e.key === 'PageDown' ? options.length - 1 : 0;
    else if (e.key.length === 1 && /\S/.test(e.key)) {
      // (a letter: the next value starting with it, after the focused one)
      const typed = e.key.toLowerCase();
      for (let step = 1; step <= options.length; step++) {
        const at = (focused + step) % options.length;
        if (options[at].label.toLowerCase().startsWith(typed)) {
          focused = at;
          break;
        }
      }
    } else {
      const to = navigate(e.key, focused, options.length, { orientation: 'vertical', wrap: false });
      if (to === null) return;
      focused = to;
    }
    e.preventDefault();
  }

  /** A press outside the list and the box closes it unchanged. */
  function pressOutside(e: PointerEvent) {
    const target = e.target as Node;
    if (open && !list?.contains(target) && !box?.contains(target)) close(false);
  }
</script>

<svelte:window onpointerdowncapture={pressOutside} onblur={() => close(false)} onresize={() => close(false)} />

<button
  class="monaco-select-box"
  class:compact
  style:width={width === 'fill' ? '100%' : `${width}px`}
  bind:this={box}
  role="combobox"
  aria-label={label}
  aria-expanded={open}
  aria-haspopup="listbox"
  aria-controls="{id}-list"
  onpointerdown={(e) => e.preventDefault()}
  onclick={() => (open ? close(false) : show())}
  onkeydown={boxKeydown}
>
  <span class="value">{open ? options[focused]?.label : options[index]?.label}</span>
  <span class="chevron codicon codicon-chevron-down"></span>
</button>

{#if open}
  <div
    class="monaco-select-box-dropdown-container"
    class:above={place.above}
    style:left="{place.left}px"
    style:top="{place.top}px"
    style:width="{place.width}px"
    id="{id}-list"
    role="listbox"
    tabindex="-1"
    aria-label={label}
    aria-activedescendant="{id}-{focused}"
    bind:this={list}
    onkeydown={listKeydown}
  >
    {#if description && place.above}<div class="details border-bottom">{description}</div>{/if}
    <div class="rows">
      {#each options as option, i (option.value)}
        <div
          id="{id}-{i}"
          class="row"
          class:focused={i === focused}
          role="option"
          tabindex="-1"
          aria-selected={i === focused}
          onpointerdown={(e) => e.preventDefault()}
          onclick={() => {
            focused = i;
            close(true);
          }}
          onkeydown={() => {}}
        >
          <span class="option-text">{option.label}</span>
          {#if option.value === defaultValue}<span class="option-decorator-right">default</span>{/if}
        </div>
      {/each}
    </div>
    {#if description && !place.above}<div class="details border-top">{description}</div>{/if}
  </div>
{/if}

<style>
  /* The box (selectBox.css, settingsEditor2.css: 26 px, 2 px 6 px; the chevron is the select container's ::after,
     codicon chevron-down 16 px, 4 px from the right). */
  .monaco-select-box {
    position: relative;
    height: 26px;
    padding: 2px 6px;
    display: flex;
    align-items: center;
    text-align: left;
    font: inherit;
    color: var(--dropdown-fg);
    background: var(--dropdown-bg);
    border: 1px solid var(--dropdown-border);
    border-radius: var(--radius-s);
    cursor: pointer;
  }
  .monaco-select-box.compact {
    min-width: 0; /* (a title's picker gives way to the tabs, down to its chevron: measured live) */
    height: 23px;
    padding: 2px 23px 2px 8px;
    font-size: 13.33px;
  }
  .value {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .chevron {
    position: absolute;
    right: 3px; /* (4 px from the outer edge: the border is inside) */
    color: var(--fg);
    pointer-events: none;
  }

  /* The open list (selectBoxCustom.css and the rules selectBoxCustom.ts writes for the Settings editor's colours). */
  .monaco-select-box-dropdown-container {
    position: fixed;
    z-index: 980; /* (with the menus: above the modal) */
    display: flex;
    flex-direction: column;
    box-sizing: border-box;
    font-size: 13px;
    color: var(--fg);
    background: var(--dropdown-bg);
    border: 1px solid var(--dropdown-border);
    border-radius: var(--radius-s);
    box-shadow: var(--shadow-lg);
    overflow: hidden;
  }
  .monaco-select-box-dropdown-container.above {
    transform: translateY(-100%);
  }
  .monaco-select-box-dropdown-container:focus {
    outline: none;
  }
  .row {
    height: 22px;
    line-height: 22px;
    padding-left: 2px;
    display: flex;
    border-radius: var(--radius-s);
    cursor: pointer;
  }
  .row:hover:not(.focused) {
    background: var(--list-hover);
    outline: 1px solid var(--contrast-active-border); /* (solid here, selectBoxCustom.ts) */
    outline-offset: -1px;
  }
  .row.focused {
    color: var(--list-selected-fg);
    background: var(--list-selected);
    outline: 1px solid var(--contrast-active-border);
    outline-offset: -1px;
  }
  .option-text {
    flex: 1;
    padding-left: 6px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .option-decorator-right {
    padding-right: 10px;
    white-space: nowrap;
  }
  .row:not(.focused) .option-decorator-right {
    color: var(--picker-group-fg);
  }
  .details {
    padding: 5px 6px;
    line-height: 18.2px;
  }
  .details.border-top {
    border-top: 1px solid var(--dropdown-border);
  }
  .details.border-bottom {
    border-bottom: 1px solid var(--dropdown-border);
  }
</style>
