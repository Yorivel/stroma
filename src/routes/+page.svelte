<script lang="ts">
  /*
   * Stroma's window: the setup page on a first run (setup.rs: no workspace in this folder yet), else the workbench.
   * Until the core answers, nothing shows but the window's background.
   */
  import { invoke } from '@tauri-apps/api/core';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import Setup from '$lib/components/Setup.svelte';
  import TitleBar from '$lib/components/TitleBar.svelte';
  import Workbench from '$lib/components/Workbench.svelte';
  import { log } from '$lib/log';
  import { unlisten } from '$lib/tauri';
  import type { SetupView } from '$lib/types';

  /** The setup page's content; null once set up; undefined until the core answers. */
  let setup = $state<SetupView | null | undefined>(undefined);
  invoke<SetupView | null>('setup_view').then(
    (view) => (setup = view),
    (e) => {
      log.warn(`setup view: ${e}`);
      setup = null;
    },
  );

  // The window lost focus: the title bar and frame dim, as VS Code's do (app.css, :root.window-inactive).
  $effect(() =>
    unlisten(
      getCurrentWindow().onFocusChanged(({ payload: focused }) =>
        document.documentElement.classList.toggle('window-inactive', !focused),
      ),
    ),
  );
</script>

{#if setup}
  <div class="app" role="application">
    <TitleBar bare />
    <Setup view={setup} />
  </div>
{:else if setup === null}
  <Workbench />
{/if}

<style>
  .app {
    height: 100vh;
    display: flex;
    flex-direction: column;
    background: var(--shell);
  }
</style>
