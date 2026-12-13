<script lang="ts">
  /*
   * Stroma's logo (assets/logo.svg): three layers in VS Code's three blues, drawn on a 16 px grid (every corner on a
   * pixel corner), so it renders crisp at 16 px and scales cleanly. `size` is the logo's real size (this frame has
   * no margin; the app icon's does). `letterpress`: pressed into the background, as VS Code's watermark logo
   * (media/letterpress-dark.svg: the shape in black at 30 %).
   * Drawn as a background image, as VS Code draws its own (titlebarpart.css .window-appicon): the browser puts a
   * background on whole pixels, so the grid stays on the screen's even where the box is centred on a half pixel (the
   * title bar's 35 px icon box); an inline <svg> there came out soft and stepped.
   */
  let { size = 16, letterpress = false }: { size?: number; letterpress?: boolean } = $props();
  const fill = (colour: string) => (letterpress ? '#000' : colour);
  /* Half a screen pixel right and down (in the drawing's units): its 2:1 edges then cross pixel centres and step
     cleanly instead of smearing over two rows (measured on screen at 16 px: the sharpest of the four half-pixel
     placements, in the title bar and on a tab alike). */
  const nudge = $derived(8 / size);
  const svg = $derived(
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${-nudge} ${-nudge} 16 16"><g opacity="${letterpress ? 0.3 : 1}">` +
      `<polygon points="8,0 16,4 8,8 0,4" fill="${fill('#1f9cf0')}"/>` +
      `<polygon points="0,6 8,10 16,6 16,8 8,12 0,8" fill="${fill('#007acc')}"/>` +
      `<polygon points="0,10 8,14 16,10 16,12 8,16 0,12" fill="${fill('#0065a9')}"/></g></svg>`,
  );
  const image = $derived(`url("data:image/svg+xml,${encodeURIComponent(svg)}")`);
</script>

<span class="logo" role="img" aria-label="Stroma" style:--logo-size="{size}px" style:background-image={image}></span>

<style>
  .logo {
    display: inline-block;
    flex: none;
    width: var(--logo-size);
    height: var(--logo-size);
    background: no-repeat center / 100% 100%;
  }
</style>
