<script lang="ts">
  /*
   * Strata's logo: three layers, the top one filled, in VS Code's three blues. Two drawings: assets/logo.svg, and
   * assets/logo-small.svg for 32 px and below (thicker lines, no end ticks), which stays solid at 16 px the way
   * VS Code's logo does. The frame is cut to the drawing (the files keep a margin for the app icon), so `size` is the
   * logo's real size.
   */
  let { size = 16 }: { size?: number } = $props();

  const small = $derived(size <= 32);
</script>

<svg width={size} height={size} viewBox="6 6 52 51" role="img" aria-label="Strata">
  {#if small}
    <path d="M32 8 L56 20 L32 32 L8 20 Z" fill="#1f9cf0" stroke="#1f9cf0" stroke-width="4" stroke-linejoin="round" />
    <path
      d="M10 31.5 L32 42.5 L54 31.5"
      fill="none"
      stroke="#007acc"
      stroke-width="5.5"
      stroke-linejoin="round"
      stroke-linecap="round"
    />
    <path
      d="M10 43.5 L32 54.5 L54 43.5"
      fill="none"
      stroke="#0065a9"
      stroke-width="5.5"
      stroke-linejoin="round"
      stroke-linecap="round"
    />
  {:else}
    <path d="M32 8 L56 20 L32 32 L8 20 Z" fill="#1f9cf0" stroke="#1f9cf0" stroke-width="3" stroke-linejoin="round" />
    <path
      d="M14 29 L8 32 L32 44 L56 32 L50 29"
      fill="none"
      stroke="#007acc"
      stroke-width="3.5"
      stroke-linejoin="round"
      stroke-linecap="round"
    />
    <path
      d="M14 41 L8 44 L32 56 L56 44 L50 41"
      fill="none"
      stroke="#0065a9"
      stroke-width="3.5"
      stroke-linejoin="round"
      stroke-linecap="round"
    />
  {/if}
</svg>
