<script lang="ts">
  /*
   * Stroma's logo (assets/logo.svg): three layers in VS Code's three blues, drawn on a 16 px grid (every corner on a
   * pixel corner), so it renders crisp at 16 px and scales cleanly. `size` is the logo's real size (this frame has
   * no margin; the app icon's does). `letterpress`: pressed into the background, as VS Code's watermark logo
   * (media/letterpress-dark.svg: the shape in black at 30 %).
   * At 16 px (the title bar, tabs) it is the app icon's own 16 px image (static/logo-16.png, -32 for 200 %;
   * scripts/make_icons.py renders it large and scales it down, as the taskbar's), which reads smoother than the
   * browser drawing the vector at that size.
   */
  let { size = 16, letterpress = false }: { size?: number; letterpress?: boolean } = $props();
  const fill = (colour: string) => (letterpress ? '#000' : colour);
</script>

{#if size === 16 && !letterpress}
  <img
    src="/logo-16.png"
    srcset="/logo-16.png 1x, /logo-32.png 2x"
    width="16"
    height="16"
    alt="Stroma"
    draggable="false"
  />
{:else}<svg width={size} height={size} viewBox="0 0 16 16" role="img" aria-label="Stroma">
    <g opacity={letterpress ? 0.3 : 1}>
      <polygon points="8,0 16,4 8,8 0,4" fill={fill('#1f9cf0')} />
      <polygon points="0,6 8,10 16,6 16,8 8,12 0,8" fill={fill('#007acc')} />
      <polygon points="0,10 8,14 16,10 16,12 8,16 0,12" fill={fill('#0065a9')} />
    </g>
  </svg>{/if}
