<script lang="ts">
  /*
   * A mod's picture in front of its name in the mod list (#157), 32 x 22 px: its sign (a codicon) until the picture is there,
   * or for good without one. Only a row that stays in sight for a moment asks for its picture, so scrolling past reads none.
   * Not PackagePicture: its fade gives each row that scrolls in a layer of its own, which made a frame take twice as long.
   */
  import { modPicture, readPicture, type ModPictureOf } from '#lib/modpictures.ts';

  let { of, icon = 'package' }: { of?: ModPictureOf | null; icon?: string } = $props();

  const STAYS_MS = 80;
  let late = $state<string | null>(null);
  /** One read before shows at once. */
  const src = $derived(of ? (readPicture(of) ?? late) : null);
  $effect(() => {
    late = null;
    if (!of || readPicture(of)) return;
    const wanted = of;
    let gone = false;
    const timer = setTimeout(async () => {
      const address = await modPicture(wanted);
      if (!gone) late = address;
    }, STAYS_MS);
    return () => {
      gone = true;
      clearTimeout(timer);
    };
  });
</script>

{#if src}
  <img class="mod-picture" {src} alt="" />
{:else}
  <span class="mod-picture codicon codicon-{icon}" aria-hidden="true"></span>
{/if}

<style>
  .mod-picture {
    flex: none;
    width: 32px;
    height: 22px;
    margin-right: 8px;
    border-radius: var(--radius-s);
    object-fit: cover;
  }
  .codicon {
    display: grid;
    place-items: center;
    font-size: 14px;
    background: var(--checkbox-bg);
    color: var(--fg-description);
  }
</style>
