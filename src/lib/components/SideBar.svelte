<script lang="ts">
  import { hover } from '$lib/hover';
  import type { Profile } from '$lib/types';
  import SideSection from './SideSection.svelte';

  let {
    profiles,
    activeProfile,
    width,
    onswitch,
    onnewprofile,
    onrenameprofile,
    ondeleteprofile,
    onaddgame,
    onrefresh,
  }: {
    profiles: Profile[];
    activeProfile: string;
    width: number;
    onswitch: (profile: string) => void;
    onnewprofile: () => void;
    onrenameprofile: (profile: string) => void;
    ondeleteprofile: (profile: string) => void;
    onaddgame: () => void;
    onrefresh: () => void;
  } = $props();
</script>

<aside class="sidebar" aria-label="Mods" style:width="{width}px">
  <div class="title">
    <span>Mods</span>
    <div class="actions">
      <button aria-label="Add a game" use:hover={{ text: 'Add a Game...' }} onclick={onaddgame}>
        <span class="codicon codicon-add"></span>
      </button>
      <button aria-label="Refresh" use:hover={{ text: 'Refresh' }} onclick={onrefresh}>
        <span class="codicon codicon-refresh"></span>
      </button>
    </div>
  </div>

  <SideSection title="Profiles">
    {#snippet actions()}
      <button
        aria-label="New profile"
        use:hover={{ text: 'New Profile (a copy of the current one)' }}
        onclick={onnewprofile}
      >
        <span class="codicon codicon-add"></span>
      </button>
    {/snippet}
    {#each profiles as p (p.name)}
      <!-- A row with inline buttons on hover, as VS Code's trees have. -->
      <div class="row" class:selected={p.name === activeProfile}>
        <button class="pick" onclick={() => onswitch(p.name)}>
          <span class="name">{p.name}</span>
        </button>
        <span class="inline">
          <button
            aria-label="Rename {p.name}"
            use:hover={{ text: 'Rename...' }}
            onclick={() => onrenameprofile(p.name)}
          >
            <span class="codicon codicon-edit"></span>
          </button>
          <button
            aria-label="Delete {p.name}"
            use:hover={{ text: profiles.length > 1 ? 'Delete' : "The only profile can't be deleted" }}
            disabled={profiles.length <= 1}
            onclick={() => ondeleteprofile(p.name)}
          >
            <span class="codicon codicon-trash"></span>
          </button>
        </span>
        <span class="count">{p.enabledCount}</span>
      </div>
    {/each}
  </SideSection>

  <div class="spacer"></div>
  <SideSection title="Output" open={false} />
  <SideSection title="Saves" open={false} />
</aside>

<style>
  .sidebar {
    display: flex;
    flex-direction: column;
    background: var(--bg-sidebar);
    flex-shrink: 0;
    overflow: hidden auto;
  }
  .title {
    height: 35px;
    display: flex;
    align-items: center;
    padding: 0 8px 2px 14px; /* (2 px at the bottom: the text sits where VS Code's does) */
    font-size: 12px;
    font-weight: 600;
    color: var(--fg-side-title);
  }
  .title span {
    flex: 1;
  }
  /* Shown while the pointer is over the side bar or something in it has focus, as in VS Code. */
  .actions {
    display: flex;
    gap: 2px;
    visibility: hidden;
  }
  .sidebar:hover .actions,
  .sidebar:focus-within .actions {
    visibility: visible;
  }
  .actions button {
    width: 22px;
    height: 22px;
    display: grid;
    place-items: center;
    border-radius: 5px;
    color: #c5c5c5;
  }
  .actions button:hover {
    background: rgba(90, 93, 94, 0.31);
  }
  .row {
    height: var(--side-row-height);
    display: flex;
    align-items: center;
    margin: 0 8px;
    padding: 0 8px 0 14px;
    border-radius: var(--radius-row);
  }
  .row:hover {
    background: var(--bg-hover);
  }
  .row.selected {
    background: var(--bg-selected-inactive);
  }
  .pick {
    flex: 1;
    min-width: 0;
    height: 100%;
    display: flex;
    align-items: center;
    text-align: left;
  }
  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  /* Inline buttons: shown while the row is hovered or has focus. */
  .inline {
    display: none;
    gap: 2px;
    margin-right: 4px;
  }
  .row:hover .inline,
  .row:focus-within .inline {
    display: flex;
  }
  .inline button {
    width: 20px;
    height: 20px;
    display: grid;
    place-items: center;
    border-radius: 5px;
  }
  .inline button:hover:enabled {
    background: var(--bg-toolbar-hover);
  }
  .inline button:disabled {
    opacity: 0.4;
  }
  .count {
    color: var(--fg-muted);
  }
  .spacer {
    flex: 1;
  }
</style>
