<script lang="ts">
  /*
   * VS Code's banner (workbench/browser/parts/banner/bannerPart.ts, media/bannerpart.css), its neutral kind: a 26 px
   * row under the title bar, on the side bar's background, with an icon, the message, its actions as underlined links
   * and a close button ("Close Banner"). Stroma shows one: the reminder to update an outdated version
   * (outdatedBuildReminder.ts). `below`: the same row under what it is about (the mod list), told once (#125).
   */
  import { hover } from '#lib/hover.ts';

  let {
    icon = 'info',
    message,
    actions,
    onclose,
    below = false,
  }: {
    icon?: string;
    message: string;
    actions: { label: string; run: () => void }[];
    /** Missing: one of the actions closes it. */
    onclose?: () => void;
    below?: boolean;
  } = $props();
</script>

<div class={['part banner neutral', { below }]} role={below ? 'status' : 'banner'} aria-label={message}>
  <div class="icon-container"><span class="codicon codicon-{icon}"></span></div>
  <div class="message-container" {@attach hover({ text: message, whenCut: true })}><p>{message}</p></div>
  <div class="message-actions-container">
    {#each actions as action (action.label)}
      <!-- svelte-ignore a11y_invalid_attribute -->
      <a
        href="#"
        onclick={(e) => {
          e.preventDefault();
          action.run();
        }}
      >
        {action.label}
      </a>
    {/each}
  </div>
  {#if onclose}<div class="action-container">
      <button
        class="icon-button codicon codicon-close"
        aria-label="Close Banner"
        {@attach hover({ text: 'Close Banner' })}
        onclick={onclose}
      ></button>
    </div>{/if}
</div>

<style>
  .banner {
    flex-shrink: 0;
    box-sizing: border-box;
    cursor: default;
    width: 100%;
    height: 26px;
    font-size: 12px;
    display: flex;
    overflow: visible;
  }
  .banner.neutral {
    background-color: var(--surface);
    color: var(--fg);
    border-bottom: 1px solid var(--contrast-border);
  }
  .banner.below {
    border-bottom: 0;
    border-top: 1px solid var(--surface-border);
  }
  .icon-container {
    display: flex;
    flex-shrink: 0;
    align-items: center;
    padding: 0 6px 0 10px;
  }
  .message-container {
    line-height: 26px;
    text-overflow: ellipsis;
    white-space: nowrap;
    overflow: hidden;
  }
  .message-container p {
    margin: 0;
  }
  .message-actions-container {
    flex-grow: 1;
    flex-shrink: 0;
    line-height: 26px;
  }
  .message-actions-container a {
    color: var(--fg);
    padding: 3px;
    margin-left: 12px;
    text-decoration: underline;
    cursor: pointer;
  }
  .action-container {
    display: flex;
    align-items: center;
    padding: 0 10px 0 6px;
  }
</style>
