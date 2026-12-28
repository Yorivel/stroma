<script lang="ts">
  /* The lines of one version's changelog (lib/changelog.ts), to read and to copy. */
  import { lineKind } from '#lib/changelog.ts';

  let { lines }: { lines: string[] } = $props();
</script>

<div class="lines">
  {#each lines.map(lineKind) as line, i (i)}
    {#if line.kind === 'li'}<li>{line.text}</li>
    {:else if line.kind === 'h3'}<h3>{line.text}</h3>
    {:else}<p>{line.text}</p>{/if}
  {/each}
</div>

<style>
  .lines {
    user-select: text;
    overflow-wrap: anywhere;
  }
  p,
  h3 {
    margin: 4px 0;
  }
  h3 {
    font-size: 13px;
    font-weight: 600;
  }
  li {
    margin: 2px 0 2px 16px;
  }
</style>
