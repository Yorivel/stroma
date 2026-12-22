<script lang="ts">
  /*
   * A package's picture in a dialog's icon place (16:9), shared by the install dialog and the installer's questions:
   * the package icon until the picture has faded in, or for good when there is none. `wide`: a card's, as wide as
   * the card and `height` high, square at the bottom (the Nexus Mods tab's, #87).
   */
  import { fadeIn } from '#lib/dom.ts';

  let {
    src,
    wide = false,
    height = 118,
  }: { src: string | null | undefined; wide?: boolean; height?: number } = $props();
</script>

<div class={['picture', { wide }]} style:height={wide ? `${height}px` : undefined}>
  <span class="codicon codicon-package fade-placeholder"></span>
  {#if src}
    <img {src} alt="" {@attach fadeIn(src)} />
  {/if}
</div>

<style>
  .picture {
    position: relative;
    flex: 0 0 128px;
    height: 72px;
    display: grid;
    place-items: center;
    overflow: hidden;
    border-radius: var(--radius-s);
    background: var(--checkbox-bg);
    color: var(--fg-description);
  }
  .picture.wide {
    flex: none;
    width: 100%;
    border-radius: var(--radius-s) var(--radius-s) 0 0;
  }
  .picture .codicon {
    font-size: 24px;
  }
  .picture img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
  }
</style>
