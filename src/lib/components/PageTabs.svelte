<script lang="ts" generics="T extends string">
  /*
   * A page's tabs under its header (the extension editor's navbar), shared by the mod page, the mod window and the
   * collection page; styles: `.mod-page .navbar` in app.css. As VS Code's NavBar (extensionEditor.ts), an action bar:
   * one Tab stop (the open tab until another is focused), Left / Right / Home / End between the tabs, Enter or Space
   * opens one and the focus stays on it (checked live, #72). Ours says which is open (aria-pressed); VS Code's doesn't.
   */
  import { toolbar } from '#lib/keys.ts';

  let { tabs, value = $bindable(), label }: { tabs: [T, string][]; value: T; label: string } = $props();
</script>

<div class="navbar" {@attach toolbar({ label, start: '.checked' })}>
  {#each tabs as [id, text] (id)}
    <button class={['tab', { checked: value === id }]} aria-pressed={value === id} onclick={() => (value = id)}>
      {text}
    </button>
  {/each}
</div>
