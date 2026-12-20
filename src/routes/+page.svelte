<script lang="ts">
  /* Stroma's window: the workbench. */
  import { getCurrentWindow } from '@tauri-apps/api/window';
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

<Workbench />
