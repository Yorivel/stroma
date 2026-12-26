<script lang="ts">
  /**
   * A list's Collapse All and Expand All, in one place as VS Code's Search view has them (searchActionsTopBar.ts): Collapse
   * All while a group is open, Expand All once all are collapsed; with no groups Collapse All, disabled.
   */
  import { hover } from '#lib/hover.ts';

  let {
    groups,
    folded,
    what = 'All',
    onfold,
  }: {
    /** The list has groups. */
    groups: boolean;
    /** All of them are collapsed. */
    folded: boolean;
    /** What the label says after Collapse and Expand. */
    what?: string;
    /** Collapse them all, or open them all. */
    onfold: (fold: boolean) => void;
  } = $props();

  const expand = $derived(groups && folded);
  const label = $derived(`${expand ? 'Expand' : 'Collapse'} ${what}`);
</script>

<button
  class="icon-button"
  aria-label={label}
  disabled={!groups}
  {@attach hover({ text: label })}
  onclick={() => onfold(!expand)}
>
  <span class="codicon codicon-{expand ? 'expand' : 'collapse'}-all"></span>
</button>
