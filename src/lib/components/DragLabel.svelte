<script lang="ts">
  /*
   * The label at the pointer while something is dragged (lib/drag.svelte.ts): VS Code's pill
   * (base/browser/ui/dnd/dnd.css), and what the place under it says: where it would land, or why it can't.
   */
  import { drag } from '#lib/drag.svelte.ts';
  import { DRAG_IMAGE_OFFSET } from '#lib/pointer.ts';
</script>

{#if drag.dragged && (drag.label || drag.reaction?.says)}
  <div
    class="monaco-drag-image"
    style:left="{drag.x + DRAG_IMAGE_OFFSET.x}px"
    style:top="{drag.y + DRAG_IMAGE_OFFSET.y}px"
  >
    {drag.label}
    {#if drag.reaction?.says}<span class="says">{drag.reaction.says}</span>{/if}
  </div>
{/if}

<style>
  .says {
    color: var(--desc);
  }
</style>
