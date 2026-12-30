<script lang="ts">
  /*
   * The list Stroma asks the user to pick from now (picks.svelte.ts), in the shared dialog: its question, Select All, a
   * row for each with its box, picture or icon, name and versions, and below how many are ticked beside the button that
   * says what it does with them. Long lists scroll inside. Only its buttons and Escape close it.
   * Keys: Up / Down, Home / End, PageUp / PageDown go through the rows, letters to the next name that starts so, Space
   * ticks, Ctrl+A ticks all, Shift+click all between; Enter is the button. A choice of one: the arrows choose, a double
   * click is the button too. Above the list there may be ways to do it (`ways`), radio buttons with a Tab stop of their own.
   */
  import { untrack } from 'svelte';
  import { hover } from '#lib/hover.ts';
  import { choiceKeys, rove } from '#lib/keys.ts';
  import { picks, tickedAfter, type News, type PickRequest, type PickRow, type PickWay } from '#lib/picks.svelte.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import { seekAttention } from '#lib/tauri.ts';
  import { TypeAhead } from '#lib/tree.ts';
  import ChangelogLines from './ChangelogLines.svelte';
  import Dialog from './Dialog.svelte';
  import PackagePicture from './PackagePicture.svelte';

  let { request }: { request: PickRequest } = $props();

  const ids = untrack(() => request.rows.map((r) => r.id));
  const one = untrack(() => !!request.one);
  let ticked = $state.raw<ReadonlySet<string>>(
    untrack(() => {
      const picked = request.rows.filter((r) => r.picked).map((r) => r.id);
      return new Set(one ? [picked[0] ?? ids[0]] : picked);
    }),
  );
  let way = $state(untrack(() => request.way ?? request.ways?.find((w) => !w.disabled)?.id));
  const everyone = $derived(ticked.size === ids.length ? 'true' : ticked.size ? 'mixed' : 'false');
  const accept = $derived(typeof request.accept === 'string' ? request.accept : request.accept(ticked.size, way));

  function choose({ id, disabled }: PickWay) {
    if (disabled) return;
    way = id;
    request.onway?.(id);
  }

  /** What Tab reaches of the list. */
  let active = $state(untrack(() => (one ? [...ticked][0] : ids.length > 1 ? 'all' : ids[0])));
  /** The row pressed last: where Shift+click starts. */
  let pressed: number | null = null;
  let list = $state<HTMLElement>();
  const typed = new TypeAhead();

  const answer = (reply: string[] | null) => void picks.answer(request, reply);
  const done = () => answer(ids.filter((id) => ticked.has(id)));

  function press(at: number, shift: boolean) {
    ticked = one ? new Set([ids[at]]) : tickedAfter(ids, ticked, at, shift ? pressed : null);
    pressed = at;
  }
  const pressAll = () => (ticked = new Set(ticked.size === ids.length ? [] : ids));

  const ROW = '[data-pick]';
  function onkeydown(e: KeyboardEvent) {
    const rows = [...(list?.querySelectorAll<HTMLElement>(ROW) ?? [])];
    const at = rows.indexOf(document.activeElement as HTMLElement);
    if (at < 0) return; // (a link at a row's end)
    if (e.key.toLowerCase() === 'a' && e.ctrlKey && !one) {
      e.preventDefault();
      ticked = new Set(ids);
    } else if (e.key === 'PageDown' || e.key === 'PageUp') {
      e.preventDefault();
      const by = Math.max(1, Math.floor((list!.clientHeight / rows[at].offsetHeight) * 0.9));
      rows[Math.max(0, Math.min(rows.length - 1, at + (e.key === 'PageDown' ? by : -by)))].focus();
    } else if (e.key.length === 1 && e.key !== ' ' && !e.ctrlKey && !e.altKey && !e.metaKey) {
      const found = typed.find(
        e.key,
        at,
        rows.map((r) => r.dataset.pick!),
      );
      rows[found]?.focus();
      e.preventDefault();
    } else rove(e, e.currentTarget as HTMLElement, ROW, { orientation: 'vertical', wrap: false });
    // (one of several: where the arrows go is what is chosen, as with radio buttons)
    const now = rows.indexOf(document.activeElement as HTMLElement);
    if (one && now >= 0 && now !== at) press(now, false);
  }

  // --- What is new, under its row
  let news = $state<Record<string, { read?: News[]; failed?: string }>>({});
  let opened = $state<Record<string, boolean>>({});
  async function open(row: PickRow) {
    opened[row.id] = !opened[row.id];
    if (!opened[row.id] || news[row.id]?.read) return;
    news[row.id] = {};
    try {
      news[row.id] = { read: await row.more!.read() };
    } catch (e) {
      news[row.id] = { failed: String(e) };
    }
  }

  $effect(() => seekAttention());
</script>

{#snippet box(state: string)}
  <span class={['monaco-checkbox', { checked: state !== 'false', radio: one }]} aria-hidden="true">
    {#if state !== 'false' && !one}
      <span class={['codicon', state === 'mixed' ? 'codicon-dash' : 'codicon-check']}></span>
    {/if}
  </span>
{/snippet}

<Dialog
  title={request.title}
  quiet={request.arrives}
  buttons={[{ label: accept, run: done, disabled: !ticked.size && !request.none }]}
  oncancel={() => answer(null)}
>
  {#if request.detail}<div class="dialog-message-detail">{request.detail}</div>{/if}
  {#snippet body()}
    {#if request.ways}
      <!-- svelte-ignore a11y_interactive_supports_focus (its buttons have the focus) -->
      <div class="ways" role="radiogroup" aria-label="How" onkeydown={(e) => choiceKeys(e, e.currentTarget, true)}>
        {#each request.ways as w (w.id)}
          <button
            class="pick"
            role="radio"
            data-way={w.id}
            aria-checked={way === w.id}
            aria-disabled={w.disabled}
            tabindex={way === w.id ? 0 : -1}
            onclick={() => choose(w)}
          >
            <span class={['monaco-checkbox radio', { checked: way === w.id, locked: w.disabled }]} aria-hidden="true"
            ></span>
            <span class="text">
              <span class="name">{w.label}</span>
              <span class="more">{w.description}</span>
            </span>
          </button>
        {/each}
      </div>
    {/if}
    <!-- svelte-ignore a11y_no_static_element_interactions (its rows have the focus) -->
    <div
      class="picks"
      role={one ? 'radiogroup' : 'group'}
      aria-label={request.title}
      bind:this={list}
      {onkeydown}
      {@attach scrollbar()}
    >
      {#if !one && ids.length > 1}
        <button
          class="pick all"
          role="checkbox"
          data-pick=""
          data-takes-focus={active === 'all' || undefined}
          aria-checked={everyone as 'true' | 'false' | 'mixed'}
          tabindex={active === 'all' ? 0 : -1}
          onfocus={() => (active = 'all')}
          onclick={pressAll}
        >
          {@render box(everyone)}
          Select All
        </button>
      {/if}
      {#each request.rows as row, at (row.id)}
        {const on = $derived(ticked.has(row.id))}
        {#if row.group}<h2>{row.group}</h2>{/if}
        <div class="row">
          <button
            class="pick"
            role={one ? 'radio' : 'checkbox'}
            data-pick={row.label}
            data-takes-focus={active === row.id || undefined}
            aria-checked={on}
            aria-label={[
              row.label,
              row.versions && `${row.versions[0] ?? 'no version'} to ${row.versions[1]}`,
              row.description,
              row.warning,
              row.aside,
            ]
              .filter(Boolean)
              .join(', ')}
            tabindex={active === row.id ? 0 : -1}
            onfocus={() => (active = row.id)}
            onclick={(e) => press(at, e.shiftKey)}
            ondblclick={() => one && done()}
          >
            {@render box(String(on))}
            {#if row.picture !== undefined}<span class="thumb"><PackagePicture src={row.picture} /></span>
            {:else if row.icon}<span class="codicon codicon-{row.icon}"></span>{/if}
            <span class="text">
              <span class="name" {@attach hover({ text: row.label, whenCut: true })}>{row.label}</span>
              {#if row.description}
                <span class="more" {@attach hover({ text: row.description, whenCut: true })}>{row.description}</span>
              {/if}
              {#if row.warning}<span class="more warning">{row.warning}</span>{/if}
            </span>
            {#if row.versions}
              <span class="versions">
                {#if row.versions[0]}<span class="from">{row.versions[0]}</span>
                  <span class="codicon codicon-arrow-right"></span>{/if}
                <b>{row.versions[1]}</b>
              </span>
            {:else if row.aside}<span class="aside">{row.aside}</span>{/if}
          </button>
          {#if row.more}
            <button
              class="link"
              tabindex={active === row.id ? 0 : -1}
              aria-expanded={!!opened[row.id]}
              aria-label="{row.more.label} in {row.label}"
              onclick={() => void open(row)}
            >
              {row.more.label}
            </button>
          {/if}
        </div>
        {#if opened[row.id]}
          {const its = $derived(news[row.id])}
          <div class="news" aria-live="polite">
            {#if its?.failed}
              <p>Couldn't read it: {its.failed}</p>
            {:else if !its?.read}
              <p>Reading...</p>
            {:else}
              {#each its.read as part (part.version)}
                <h3>{part.version}</h3>
                <ChangelogLines lines={part.lines} />
              {:else}
                <p>The author wrote nothing about this version.</p>
              {/each}
            {/if}
          </div>
        {/if}
      {/each}
    </div>
  {/snippet}
  {#snippet foot()}
    {#if !one}<span class="count" role="status">{ticked.size} of {ids.length} selected</span>{/if}
  {/snippet}
</Dialog>

<style>
  .picks {
    position: relative;
    flex: 1;
    min-height: 0;
    padding: 12px calc(var(--side) - 8px) 14px;
    overflow: hidden auto;
    contain: inline-size; /* (a long name is cut, it doesn't widen the card) */
    user-select: none;
  }
  .ways {
    padding: 12px calc(var(--side) - 8px) 0;
    contain: inline-size;
    user-select: none;
  }
  .ways .pick {
    width: 100%;
    align-items: flex-start;
  }
  .ways .pick[aria-disabled='true'] {
    cursor: default;
    background: none;
  }
  .ways .pick[aria-disabled='true'] .name {
    color: var(--fg-description);
  }
  .ways .more {
    white-space: normal;
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .pick {
    --checkbox-size: 16px;
    --checkbox-tick: 14px;
    flex: 1;
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
    min-height: 29px;
    padding: 4px 8px;
    border-radius: 6px;
    text-align: left;
    cursor: pointer;
  }
  .pick:hover {
    background: var(--list-hover);
  }
  .pick:focus-visible {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }
  .all {
    width: 100%;
    color: var(--fg-description);
  }
  .thumb {
    flex: none;
    display: flex;
    width: 56px;
    height: 32px;
  }
  .thumb > :global(.picture) {
    flex: 1;
    height: 32px;
  }
  .thumb > :global(.picture .codicon) {
    font-size: 16px;
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }
  .name,
  .more {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .more,
  .aside,
  .from,
  .count {
    color: var(--fg-description);
  }
  .more {
    font-size: 12px;
  }
  .more.warning {
    color: var(--warning);
  }
  .versions {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    max-width: 45%;
  }
  .versions .codicon {
    font-size: 14px;
    color: var(--fg-description);
  }
  .versions b {
    font-weight: 600;
  }
  .aside {
    flex: none;
  }
  h2 {
    margin: 12px 8px 4px;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    color: var(--fg-description);
  }
  .link {
    flex: none;
    color: var(--fg-link);
    padding: 4px 8px;
    border-radius: 6px;
  }
  .link:hover {
    color: var(--fg-link-active);
    text-decoration: underline;
  }
  .news {
    margin: 2px 8px 8px 34px;
    padding-left: 12px;
    border-left: 1px solid var(--widget-border);
    color: var(--fg-description);
  }
  .news h3 {
    margin: 6px 0 2px;
    font-size: 13px;
    font-weight: 600;
    color: var(--fg);
  }
  .news p {
    margin: 4px 0;
  }
  @media (max-width: 680px) {
    .thumb {
      display: none;
    }
  }
</style>
