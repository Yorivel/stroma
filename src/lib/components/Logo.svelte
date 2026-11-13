<script lang="ts">
  /*
   * Strata's logo (assets/logo.svg): three layers in VS Code's three blues, drawn on a 16 px grid (every corner on a
   * pixel corner), so it renders crisp at 16 px and scales cleanly. `size` is the logo's real size (this frame has
   * no margin; the app icon's does).
   */
  let { size = 16 }: { size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 16 16" role="img" aria-label="Strata">
  <polygon points="8,0 16,4 8,8 0,4" fill="#1f9cf0" />
  <polygon points="0,6 8,10 16,6 16,8 8,12 0,8" fill="#007acc" />
  <polygon points="0,10 8,14 16,10 16,12 8,16 0,12" fill="#0065a9" />
</svg>
