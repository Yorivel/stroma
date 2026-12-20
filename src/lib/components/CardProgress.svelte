<script lang="ts">
  /*
   * How far something is, in the onboarding's card (GameCheck, GameRunning): VS Code's progress bar with a line under
   * it saying what is being done.
   */
  let {
    label,
    percent,
    doing,
  }: {
    /** What the bar is, for a screen reader. */
    label: string;
    /** None: it isn't known. */
    percent: number | null;
    /** The line under it (empty: how far it is only). */
    doing: string;
  } = $props();
</script>

<div
  class="bar"
  role="progressbar"
  aria-label={label}
  aria-valuemin="0"
  aria-valuemax="100"
  aria-valuenow={percent ?? undefined}
>
  <div class={['bit', { busy: percent === null }]} style:width="{percent ?? 100}%"></div>
</div>
<div class="detail" title={doing}>{doing || `${percent ?? 0}%`}</div>

<style>
  /* VS Code's progress bar (progressbar.css), 2 px; an unknown length runs as its infinite bar. */
  .bar {
    height: 2px;
    overflow: hidden;
    background: var(--widget-border);
  }
  .bit {
    height: 100%;
    background: var(--progress);
  }
  .bit.busy {
    width: 2% !important;
    animation: running 4s linear infinite;
  }
  @keyframes running {
    from {
      transform: translateX(0) scaleX(1);
    }
    to {
      transform: translateX(4950%) scaleX(3);
    }
  }
  .detail {
    overflow: hidden;
    font-size: 13px;
    color: var(--editor-fg);
    font-variant-numeric: tabular-nums;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  @media (prefers-reduced-motion: reduce) {
    .bit.busy {
      animation: none;
    }
  }
</style>
