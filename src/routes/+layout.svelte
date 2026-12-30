<script lang="ts">
  /*
   * Around every page (there is one, +page.svelte): the codicon font and Stroma's look (app.css, Dark+; the other
   * colour themes in themes.generated.css, chosen by <html data-theme>), and uncaught errors sent to the log.
   */
  import '@vscode/codicons/dist/codicon.css';
  import '../app.css';
  import '#lib/themes.generated.css';
  import { leaveComposingAlone } from '#lib/composing.ts';
  import { logUncaughtErrors } from '#lib/log.ts';

  let { children } = $props();

  logUncaughtErrors();
  leaveComposingAlone();
</script>

{@render children()}
