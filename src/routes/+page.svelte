<script lang="ts">
  /* Stroma's window: the workbench. */
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import Guard from '#lib/components/Guard.svelte';
  import Questions from '#lib/components/Questions.svelte';
  import Workbench from '#lib/components/Workbench.svelte';
  import { unlisten } from '#lib/tauri.ts';

  // The window lost focus: the title bar and frame dim, as VS Code's do (app.css, :root.window-inactive).
  $effect(() =>
    unlisten(
      getCurrentWindow().onFocusChanged(({ payload: focused }) =>
        document.documentElement.classList.toggle('window-inactive', !focused),
      ),
    ),
  );
</script>

<Guard what="Stroma's window"><Workbench /></Guard>
<Questions />
