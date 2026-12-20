<script lang="ts" generics="T extends string">
  /*
   * A page's tabs under its header (the extension editor's navbar), shared by the mod page, the mod window and the
   * collection page; styles: `.mod-page .navbar` in app.css.
   */
  let { tabs, value = $bindable(), label }: { tabs: [T, string][]; value: T; label: string } = $props();
</script>

<div class="navbar" role="tablist" aria-label={label}>
  {#each tabs as [id, text] (id)}
    <button
      class={['tab', { checked: value === id }]}
      role="tab"
      aria-selected={value === id}
      onclick={() => (value = id)}
    >
      {text}
    </button>
  {/each}
</div>
