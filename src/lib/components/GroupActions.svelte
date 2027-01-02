<script lang="ts">
  /*
   * What VS Code has at the right end of every group's tabs (#165; MenuId.EditorTitle and editorTabsControl.ts, measured
   * live): Unmaximize Group and Unlock Group while it is so, Split Editor Right (with Alt held, Down) and "More
   * Actions...", which is all that a group that isn't the active one shows. An empty group beside others can be closed.
   */
  import { hover } from '#lib/hover.ts';
  import { menuButton } from '#lib/menubutton.ts';
  import type { EditorGroup, EditorGroups } from '#lib/workbench/editorgroups.svelte.ts';

  let {
    group,
    groups,
    keyOf,
    menuOpen,
    onsplit,
    onclose,
    onmenu,
  }: {
    group: EditorGroup;
    groups: EditorGroups;
    /** A command's keys in force. */
    keyOf: (command: string) => string | undefined;
    menuOpen: boolean;
    onsplit: (side: 'right' | 'down') => void;
    onclose: () => void;
    onmenu: (button: HTMLElement, keyboard: boolean) => void;
  } = $props();

  /** Alt is held: the button splits downwards (menuEntryActionViewItem.ts' alternative action). */
  let alt = $state(false);
  const followAlt = (e: KeyboardEvent) => void (alt = e.altKey);
  const withKey = (label: string, command: string) => {
    const key = keyOf(command);
    return key ? `${label} (${key})` : label;
  };
  const split = $derived(
    alt
      ? { label: 'Split Editor Down', tip: 'Split Editor Down', icon: 'split-vertical' }
      : {
          label: 'Split Editor Right',
          tip: `${withKey('Split Editor Right', 'split-editor')}\n[Alt] Split Editor Down`,
          icon: 'split-horizontal',
        },
  );
</script>

<svelte:window onkeydown={followAlt} onkeyup={followAlt} onblur={() => (alt = false)} />

{#snippet button(label: string, icon: string, run: (e: MouseEvent) => void, tip = label)}
  <button class="icon-button" aria-label={label} {@attach hover({ text: tip })} onclick={run}>
    <span class="codicon codicon-{icon}"></span>
  </button>
{/snippet}

{#if group === groups.active}
  {#if groups.maximized === group}
    {@render button(
      'Unmaximize Group',
      'screen-full',
      () => (groups.maximized = null),
      withKey('Unmaximize Group', 'maximize-group'),
    )}
  {/if}
  {@render button(split.label, split.icon, (e) => onsplit(e.altKey ? 'down' : 'right'), split.tip)}
  {#if group.locked}{@render button('Unlock Group', 'lock', () => (group.locked = false))}{/if}
  {#if !group.tabs.length}{@render button('Close Group', 'close', onclose)}{/if}
{/if}
<button
  class="icon-button"
  aria-label="More Actions..."
  aria-haspopup="menu"
  aria-expanded={menuOpen}
  {@attach hover({ text: 'More Actions...' })}
  {@attach menuButton(onmenu)}
>
  <span class="codicon codicon-ellipsis"></span>
</button>
