<script lang="ts">
  /*
   * Where a mod stands in the mod list, in the Mod view (#101): the two rows above it and the two under it, each of which
   * shows that mod, and the buttons that move it. How the others stand to it is marked as in the mod list. One Tab stop,
   * the arrows between the rows, as a toolbar (lib/keys.ts).
   */
  import { contextmenu } from '#lib/contextmenu.svelte.ts';
  import { hover } from '#lib/hover.ts';
  import { toolbar } from '#lib/keys.ts';
  import { STANDING_ICONS, type Standing } from '#lib/modcolumns.ts';
  import type { Entry, MenuEntry } from '#lib/types.ts';

  let {
    entries,
    name,
    standing,
    locked,
    onmove,
    onshow,
    menu,
  }: {
    /** The mod list, in its order. */
    entries: Entry[];
    name: string;
    /** How the other mods stand to it, by name. */
    standing: Record<string, Standing>;
    /** Why it can't be moved now. */
    locked?: string;
    onmove: (by: -1 | 1) => void;
    onshow: (mod: Entry) => void;
    menu: (mod: Entry) => MenuEntry[];
  } = $props();

  const AROUND = 2;
  const SAYS: Record<Standing, string> = {
    wins: 'Wins over this mod',
    loses: 'Loses to this mod',
    both: 'Wins some files of this mod and loses others',
  };
  const at = $derived(entries.findIndex((e) => !e.isSeparator && e.name === name));
  const near = $derived(entries.slice(Math.max(0, at - AROUND), at + AROUND + 1));
  const numbers = $derived(new Map(entries.filter((e) => !e.isSeparator).map((e, i) => [e.name, i + 1])));
</script>

<div class="place">
  <div
    class="rows"
    {@attach toolbar({ label: 'Place in the Mod List', orientation: 'vertical', start: '.here' })}
    {@attach contextmenu((target) => {
      const mod = near.find((e) => !e.isSeparator && e.name === target.closest<HTMLElement>('[data-mod]')?.dataset.mod);
      return mod ? menu(mod) : null;
    })}
  >
    {#each near as entry (`${entry.isSeparator}|${entry.name}`)}
      {#if entry.isSeparator}
        <div class="separator">{entry.name}</div>
      {:else}
        {const as = $derived(standing[entry.name])}
        <button
          class={['row', { here: entry.name === name, off: !entry.enabled }]}
          data-mod={entry.name}
          aria-current={entry.name === name ? 'true' : undefined}
          aria-label={[entry.name, entry.enabled ? '' : 'off', as ? SAYS[as] : ''].filter(Boolean).join(', ')}
          onclick={() => onshow(entry)}
        >
          <span class="number">{numbers.get(entry.name)}</span>
          <span class="name" {@attach hover({ text: entry.name, whenCut: true })}>{entry.name}</span>
          {#if as}
            <span class={['codicon', `codicon-${STANDING_ICONS[as]}`, as]} {@attach hover({ text: SAYS[as] })}></span>
          {/if}
        </button>
      {/if}
    {/each}
  </div>
  <div class="moves" {@attach toolbar({ label: 'Move', orientation: 'vertical' })}>
    {#each [['Move Up', 'arrow-up', -1, at <= 0], ['Move Down', 'arrow-down', 1, at >= entries.length - 1]] as const as [label, icon, by, end] (label)}
      <button
        class="icon-button"
        aria-label={label}
        disabled={!!locked || end}
        {@attach hover({ text: locked ?? label })}
        onclick={() => onmove(by)}
      >
        <span class="codicon codicon-{icon}"></span>
      </button>
    {/each}
  </div>
</div>

<style>
  .place {
    max-width: 480px; /* (the picture's above it, in a large page) */
    margin-top: 12px;
    display: flex;
    gap: 4px;
    font-size: 13px;
  }
  .rows {
    flex: 1;
    min-width: 0;
    padding: 4px;
    border: 1px solid var(--panel-section-border);
    border-radius: var(--radius-s);
  }
  .row,
  .separator {
    box-sizing: border-box;
    width: 100%;
    height: 22px;
    padding: 0 6px;
    display: flex;
    align-items: center;
    gap: 8px;
    line-height: 22px;
    text-align: left;
    border-radius: var(--radius-s);
  }
  .separator {
    font-size: 11px;
    font-weight: 600;
    color: var(--fg-description);
  }
  .row:hover {
    background: var(--list-hover);
    outline: 1px dashed var(--contrast-active-border); /* (High Contrast: an outline, no fill) */
    outline-offset: -1px;
  }
  .row.here {
    background: var(--list-selected-inactive);
    outline: 1px dotted var(--contrast-active-border);
    outline-offset: -1px;
  }
  .row.off .name {
    opacity: 0.6;
  }
  .number {
    flex-shrink: 0;
    min-width: 20px;
    text-align: right;
    color: var(--fg-description);
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .codicon.wins {
    color: var(--git-added);
  }
  .codicon.loses {
    color: var(--error);
  }
  .codicon.both {
    color: var(--warning);
  }
  .moves {
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 4px;
  }
</style>
