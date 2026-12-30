<script lang="ts">
  /*
   * The Theme Designer (#141): a page for the user's own themes. It changes the one that shows, so the window around it is
   * the preview: a part's few main colours, and with Advanced every single one. What the pointer or the keyboard is on is
   * marked in the window, exactly where it is used; parts that aren't on the screen have a sample in their row.
   *
   * No model in VS Code, whose themes are edited as a file: its Settings editor's look, its colour names in plain words.
   */
  import { tick } from 'svelte';
  import { takesFocus } from '#lib/focus.ts';
  import { hover } from '#lib/hover.ts';
  import { toolbar } from '#lib/keys.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import { changed, hardToRead, offered, PARTS, withLines, type Chosen, type Part } from '#lib/themes.ts';
  import { nameOf } from '#lib/themenames.ts';
  import type { ColorTheme } from '#lib/types.ts';
  import { boxOf, placeOf, Uses, whenOf, type Box } from '#lib/uses.ts';
  import { colorLines, type Kind, type ThemeDesigner } from '#lib/workbench/designer.svelte.ts';
  import { BUILT_IN, OWN, valuesOfBuiltIn, type Known } from '#lib/workbench/ownthemes.svelte.ts';
  import SearchBox from './SearchBox.svelte';
  import Select from './Select.svelte';
  import ThemeColor from './ThemeColor.svelte';
  import ThemeMarks from './ThemeMarks.svelte';
  import ThemeSample from './ThemeSample.svelte';

  let {
    designer,
    known,
    builtIn,
    onpick,
    onfolder,
  }: {
    designer: ThemeDesigner;
    /** The user's themes. */
    known: readonly Known[];
    /** The built-in theme that shows, or that the own one is based on. */
    builtIn: ColorTheme;
    /** Shows another theme (a row of the Color Theme's list). */
    onpick: (row: string) => void;
    onfolder: () => void;
  } = $props();

  const NONE: Chosen = { main: {}, values: {} };
  const current = $derived(designer.current);
  const theme = $derived(current?.theme);
  const base = $derived(valuesOfBuiltIn(builtIn));
  const chosen = (part: Part) => theme?.parts[part.id] ?? NONE;

  let isAdvanced = $state(false);
  let typed = $state('');
  let open = $state<Record<string, boolean>>({});
  let search = $state<SearchBox>();
  let nameField = $state<HTMLInputElement>();
  let page = $state<HTMLElement>();
  /** The part the pointer found in the window: its row is lit for a moment. */
  let found = $state<string | null>(null);

  const themes = $derived([
    ...Object.entries(BUILT_IN).map(([value, label]) => ({ value, label, description: 'Built in' })),
    ...known.map(({ id, theme }) => ({
      value: OWN + id,
      label: id === current?.id ? current.theme.name : theme.name,
      description: 'Your theme',
    })),
  ]);
  const bases = Object.entries(BUILT_IN).map(([value, label]) => ({ value, label }));

  /** The parts as they are listed: with what is typed, only the colours that match it. */
  const rows = $derived.by(() => {
    const words = typed.toLowerCase().split(/\s+/).filter(Boolean);
    return PARTS.flatMap((part) => {
      const now = changed(part, chosen(part), base);
      const isFound = (value: string) => {
        const text = `${part.label} ${nameOf(part, value)} ${value}`.toLowerCase();
        return words.every((word) => text.includes(word));
      };
      const main = Object.entries(part.main).filter(([, { is }]) => isFound(is));
      const values = offered(part).filter(([value]) => isFound(value));
      if (words.length && !main.length && !values.length) return [];
      const color = (value: string) => now.get(value) ?? base.get(value) ?? '';
      const chose = chosen(part);
      const isChanged = Object.keys(chose.main).length + Object.keys(chose.values).length > 0;
      const showsValues = words.length ? values.length > 0 : isAdvanced && !!open[part.id];
      return [{ part, main, values, color, chose, isChanged, showsValues, hard: hardToRead(part, chose, base) }];
    });
  });
  const isSearching = $derived(!!typed.trim());
  const statusBar = $derived.by(() => {
    const part = PARTS.find(({ id }) => id === 'status-bar')!;
    const now = changed(part, chosen(part), base);
    const color = (value: string) => now.get(value) ?? base.get(value) ?? '';
    return { background: color('status-bg'), text: color('status-fg') };
  });

  function says(part: Part, chose: Chosen, value: string, by: string) {
    if (value in chose.values) return 'Set by you';
    return by && by in chose.main ? `Follows ${part.main[by].label}` : `As in ${BUILT_IN[builtIn]}`;
  }

  // --- The marks: what the pointer or the keyboard is on
  let marked = $state.raw<Element[]>([]);
  let boxes = $state.raw<Box[]>([]);
  let said = $state('');
  let uses: Uses | null = null;
  /** More of them would be a grid over the window that says nothing. */
  const MOST = 400;

  function measure() {
    boxes = marked.slice(0, MOST).flatMap((element) => boxOf(element) ?? []);
  }
  function mark(elements: Element[]) {
    marked = elements;
    measure();
  }
  function clear() {
    mark([]);
    said = '';
  }
  const places = (n: number) => (n === 1 ? '1 place' : `${n} places`);
  function markColor(part: Part, value: string) {
    uses ??= new Uses();
    mark(uses.shown(part, value));
    const name = `${part.label}, ${nameOf(part, value)}`;
    const when = whenOf(uses.of(value));
    said = boxes.length
      ? `${name}: marked in ${places(boxes.length)}`
      : `${name}: not on the screen now${when ? `. It shows ${when}` : ''}`;
  }
  function markPart(part: Part) {
    mark(part.at ? [...document.querySelectorAll(part.at)] : []);
    said = '';
  }
  // (a page that scrolls or a window that changes its size takes the marks with it)
  $effect(() => {
    window.addEventListener('scroll', measure, { capture: true, passive: true });
    window.addEventListener('resize', measure);
    return () => {
      window.removeEventListener('scroll', measure, { capture: true });
      window.removeEventListener('resize', measure);
    };
  });

  // --- The other way round: a click in the window finds the part's row
  let isFinding = $state(false);
  function pointAt(at: Element | null) {
    const it = at && placeOf(at);
    mark(it ? [it.place] : []);
    said = it ? `Click to go to ${it.part.label}` : 'Click a part of the window. Escape ends it';
  }
  async function goTo(at: Element) {
    const part = placeOf(at)?.part;
    if (!part) return;
    endFinding();
    typed = '';
    await tick();
    const row = page?.querySelector<HTMLElement>(`[data-part="${part.id}"]`);
    row?.scrollIntoView({ block: 'center' });
    row?.querySelector<HTMLElement>('input')?.focus({ preventScroll: true });
    found = part.id;
  }
  function find() {
    isFinding = true;
    clear();
    said = 'Click a part of the window. Escape ends it';
  }
  function endFinding() {
    isFinding = false;
    clear();
  }

  // --- Changes
  function color(part: Part, kind: Kind, key: string, to: string) {
    clear(); // (nothing lies over what changes)
    designer.color(part, kind, key, to);
  }
  const setAt = (part: Part, kind: Kind, key: string, to: string | null) =>
    void designer.set((it) => withLines(it, colorLines(part, kind, key, to)));
  const resetPart = (id: string) =>
    void designer.set((it) => ({
      ...it,
      parts: Object.fromEntries(Object.entries(it.parts).filter(([at]) => at !== id)),
    }));
  const resetAll = () => void designer.set((it) => ({ ...it, parts: {} }));
  function makeReadable(part: Part, value: string, to: string) {
    const main = Object.entries(part.main).find(([, { is }]) => is === value)?.[0];
    setAt(part, main ? 'main' : 'value', main ?? value, to);
  }
  async function changeBase(to: ColorTheme) {
    await designer.set((it) => ({ ...it, basedOn: to }));
    if (current) onpick(OWN + current.id); // (the setting beside it names the built-in theme)
  }
  function rename() {
    const name = nameField?.value.trim();
    if (name) void designer.set((it) => ({ ...it, name }));
    if (nameField && theme) nameField.value = theme.name;
  }
  async function create(copy = false) {
    if (await designer.create(copy)) await focusName();
  }
  /** Puts the keyboard into the name, all of it selected: a new theme is named first. */
  export async function focusName() {
    await tick();
    nameField?.focus();
    nameField?.select();
  }

  function keydown(e: KeyboardEvent) {
    if (!e.ctrlKey || e.altKey || e.metaKey) return;
    const key = e.key.toLowerCase();
    // (in a text these are the text's)
    const inText = e.target instanceof HTMLInputElement && e.target.type !== 'color';
    if (key === 'f' && !e.shiftKey) search?.focus();
    else if (key === 'z' && !inText) void designer.undo(e.shiftKey);
    else if (key === 'y' && !e.shiftKey && !inText) void designer.undo(true);
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

{#if boxes.length || isFinding}
  <ThemeMarks {boxes} onfind={isFinding ? goTo : undefined} onpoint={pointAt} onend={endFinding} />
{/if}

<!-- svelte-ignore a11y_no_noninteractive_element_interactions (the page's keys) -->
<div class="theme-designer" role="region" aria-label="Theme Designer" bind:this={page} onkeydown={keydown}>
  <header>
    <div class="line">
      <Select
        options={themes}
        value={current ? OWN + current.id : builtIn}
        label="Theme"
        width={220}
        onchange={onpick}
      />
      <div class="contents" {@attach toolbar({ label: 'Theme actions' })}>
        <button class="monaco-button secondary tool" onclick={() => create()}>
          <span class="codicon codicon-add"></span>New
        </button>
        {#if current}
          <button
            class="icon-button codicon codicon-copy"
            aria-label="Duplicate Theme"
            {@attach hover({ text: 'Duplicate Theme' })}
            onclick={() => create(true)}
          ></button>
          <button
            class="icon-button codicon codicon-trash"
            aria-label="Delete Theme"
            {@attach hover({ text: 'Delete Theme' })}
            onclick={() => void designer.remove()}
          ></button>
        {/if}
        <button
          class="icon-button codicon codicon-folder-opened"
          aria-label="Open Themes Folder"
          {@attach hover({ text: 'Open Themes Folder' })}
          onclick={onfolder}
        ></button>
        {#if current}
          <span class="gap"></span>
          <button
            class="icon-button codicon codicon-discard"
            aria-label="Undo"
            disabled={!designer.canUndo}
            {@attach hover({ text: 'Undo (Ctrl+Z)' })}
            onclick={() => void designer.undo()}
          ></button>
          <button
            class="icon-button codicon codicon-redo"
            aria-label="Redo"
            disabled={!designer.canRedo}
            {@attach hover({ text: 'Redo (Ctrl+Y)' })}
            onclick={() => void designer.undo(true)}
          ></button>
        {/if}
      </div>
    </div>
    {#if theme}
      <div class="line">
        <label class="named">
          Name
          <input
            class="name"
            maxlength="80"
            spellcheck="false"
            value={theme.name}
            bind:this={nameField}
            onblur={rename}
            onkeydown={(e) => {
              if (e.key === 'Enter') rename();
              else if (e.key === 'Escape') e.currentTarget.value = theme.name;
              else return;
              e.preventDefault();
              e.stopPropagation();
            }}
          />
        </label>
        <span class="named">
          Based on
          <Select
            options={bases}
            value={theme.basedOn}
            label="Based on"
            width={170}
            onchange={(to) => void changeBase(to as ColorTheme)}
          />
        </span>
        <span class="gap"></span>
        <button class="monaco-button secondary" disabled={!Object.keys(theme.parts).length} onclick={resetAll}>
          Reset All
        </button>
      </div>
      <div class="line">
        <SearchBox bind:this={search} bind:value={typed} label="Search Colors" />
        <button
          class={['icon-button codicon codicon-inspect', { checked: isFinding }]}
          aria-label="Find a Part in the Window"
          aria-pressed={isFinding}
          {@attach hover({ text: 'Find a Part in the Window' })}
          onclick={() => (isFinding ? endFinding() : find())}
        ></button>
        <button
          class={['monaco-button secondary', { on: isAdvanced }]}
          aria-pressed={isAdvanced}
          {@attach hover({ text: 'Every single color of each part' })}
          onclick={() => (isAdvanced = !isAdvanced)}
        >
          Advanced
        </button>
      </div>
      <p class="hint">{said || 'Point at a color to see where it is used. The window shows every change at once.'}</p>
    {/if}
  </header>

  <!-- (focusable, so PageDown and Space scroll it) -->
  <div class="parts" tabindex="-1" {@attach scrollbar()} {@attach takesFocus()}>
    {#if !theme}
      <div class="start">
        <h2>{BUILT_IN[builtIn]} is built in and stays as it is</h2>
        <p>Make a theme of your own from it: every color starts as it is here, and you change the ones you want.</p>
        <button class="monaco-button primary" onclick={() => create()}>Create Theme</button>
      </div>
    {:else}
      {#each rows as { part, main, values, color: colorNow, chose, isChanged, showsValues, hard } (part.id)}
        <section
          data-part={part.id}
          class={{ found: found === part.id }}
          aria-labelledby="theme-part-{part.id}"
          onanimationend={() => (found = null)}
        >
          <!-- svelte-ignore a11y_no_static_element_interactions (only shows which part it is) -->
          <div class="head" onpointerenter={() => markPart(part)} onpointerleave={clear}>
            <h2 id="theme-part-{part.id}">{part.label}</h2>
            <p>{part.about}</p>
            <button
              class={['icon-button small codicon codicon-discard', { off: !isChanged }]}
              disabled={!isChanged}
              aria-label="Reset {part.label}"
              {@attach hover({ text: `Reset ${part.label}` })}
              onclick={() => resetPart(part.id)}
            ></button>
          </div>
          <ThemeSample part={part.id} {statusBar} />
          <div class="mains">
            {#each main as [key, { label, is }] (key)}
              <ThemeColor
                {label}
                of={part.label}
                value={colorNow(is)}
                isSet={key in chose.main || is in chose.values}
                back="Back to {BUILT_IN[builtIn]}'s"
                onpick={(to) => color(part, 'main', key, to)}
                onfinish={() => void designer.finish()}
                onreset={() => setAt(part, 'main', key, null)}
                onpoint={(on) => (on ? markColor(part, is) : clear())}
              />
            {/each}
          </div>
          {#each hard as { text, on, better } (`${text} ${on}`)}
            <div class="hard">
              <span class="codicon codicon-warning"></span>
              <span>“{nameOf(part, text)}” is hard to read on “{nameOf(part, on)}”.</span>
              <button class="monaco-button secondary tool" onclick={() => makeReadable(part, text, better)}>
                <i style:background={better}></i>Use {better}
              </button>
            </div>
          {/each}
          {#if isAdvanced && !isSearching}
            <button
              class="more"
              aria-expanded={showsValues}
              onclick={() => (open = { ...open, [part.id]: !open[part.id] })}
            >
              <span class="codicon codicon-chevron-{showsValues ? 'down' : 'right'}"></span>{values.length} more colors
            </button>
          {/if}
          {#if showsValues}
            <div class="values">
              {#each values as [value, by] (value)}
                <ThemeColor
                  label={nameOf(part, value)}
                  of={part.label}
                  value={colorNow(value)}
                  isSet={value in chose.values}
                  says={says(part, chose, value, by)}
                  back="Let it follow again"
                  onpick={(to) => color(part, 'value', value, to)}
                  onfinish={() => void designer.finish()}
                  onreset={() => setAt(part, 'value', value, null)}
                  onpoint={(on) => (on ? markColor(part, value) : clear())}
                />
              {/each}
            </div>
          {/if}
        </section>
      {:else}
        <p class="view-message">No color matches “{typed.trim()}”.</p>
      {/each}
    {/if}
  </div>
</div>

<style>
  .theme-designer {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--editor-bg);
    font-size: 13px;
  }
  header {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px 20px 8px;
    border-bottom: 1px solid var(--widget-border);
  }
  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  .line :global(.search-box) {
    height: 26px;
    padding: 0 8px;
  }
  .line :global(.search-box input) {
    padding: 0;
  }
  .gap {
    flex: 1;
  }
  .named {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .name {
    width: 200px;
    height: 26px;
    padding: 0 8px;
    background: var(--input-bg);
    color: var(--fg);
    border: 1px solid var(--input-border);
    border-radius: var(--radius-s);
  }
  .on {
    background: var(--toolbar-toggled);
  }
  .hint {
    min-height: 18px;
    margin: 0;
    overflow: hidden;
    color: var(--fg-description);
    font-size: 12px;
    line-height: 18px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .parts {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding: 4px 20px 24px;
    outline: none;
  }
  .start {
    max-width: 460px;
    margin: 48px auto;
    text-align: center;
  }
  .start p {
    margin: 8px 0 16px;
    color: var(--fg-description);
    line-height: 18px;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 10px;
    max-width: 900px;
    padding: 14px 8px;
    border-bottom: 1px solid var(--widget-border);
  }
  section.found {
    animation: found 1.2s ease-out;
  }
  @keyframes found {
    from {
      background: var(--list-hover);
    }
  }
  h2 {
    margin: 0;
    font-size: 14px;
    font-weight: 600;
  }
  .head {
    display: flex;
    align-items: baseline;
    gap: 10px;
  }
  .head p {
    flex: 1;
    margin: 0;
    color: var(--fg-description);
    font-size: 12px;
  }
  .off {
    visibility: hidden;
  }
  .mains {
    display: flex;
    flex-wrap: wrap;
    gap: 10px 24px;
  }
  .values {
    display: grid;
    max-width: 600px;
    gap: 6px;
    padding-left: 20px;
  }
  .hard {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    font-size: 12px;
  }
  .hard > .codicon {
    color: var(--warning);
  }
  .hard i {
    width: 12px;
    height: 12px;
    border-radius: 50%;
  }
  .more {
    display: flex;
    align-items: center;
    gap: 4px;
    align-self: flex-start;
    color: var(--fg);
    font-size: 12px;
  }
</style>
