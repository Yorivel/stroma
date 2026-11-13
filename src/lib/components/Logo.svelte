<script lang="ts">
  /* Strata's logo (assets/logo.svg): three layers, the top one filled, in VS Code's three blues. The frame is cut
     to the drawing (the file keeps a margin for the app icon), so `size` is the logo's real size, as VS Code's 16 px
     logo fills its 16 px. */
  let { size = 16 }: { size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="6.25 6.5 51.5 51.5" role="img" aria-label="Strata">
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
</svg>
