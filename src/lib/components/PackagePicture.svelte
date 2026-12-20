<script lang="ts">
  /*
   * A package's picture in a dialog's icon place (16:9), shared by the install dialog and the installer's questions:
   * the package icon until the picture has faded in, or for good when there is none.
   */
  import { fadeIn } from '#lib/dom.ts';

  let { src }: { src: string | null | undefined } = $props();
</script>

<div class="picture">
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
