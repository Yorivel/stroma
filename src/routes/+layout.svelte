<script lang="ts">
  import '@vscode/codicons/dist/codicon.css';
  import '../app.css';
  import { logUncaughtErrors } from '$lib/log';

  let { children } = $props();

  logUncaughtErrors();
</script>

{@render children()}
