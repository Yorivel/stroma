<script lang="ts">
  /*
   * What the editor shows while no game is set up: VS Code's welcome page style (a title, a Start list of links).
   */
  import Logo from './Logo.svelte';

  let { onaddgame }: { onaddgame: () => void } = $props();
</script>

<div class="welcome">
  <div class="column">
    <div class="heading">
      <Logo size={48} />
      <div>
        <h1>Stroma</h1>
        <p class="subtitle">Mod manager</p>
      </div>
    </div>

    <section>
      <h2>Start</h2>
      <button class="link" onclick={onaddgame}>
        <span class="codicon codicon-add"></span>Add a Game…
      </button>
    </section>

    <section>
      <h2>How it works</h2>
      <p>
        Stroma finds the games you have installed through Steam. Each game you add gets its own folder in
        Stroma\Library, with its mods and profiles. The game's own folder stays untouched.
      </p>
      <p class="muted">Crimson Desert is supported. Other games can be added to organise their mods.</p>
    </section>
  </div>
</div>

<style>
  .welcome {
    flex: 1;
    overflow: auto;
    display: flex;
    justify-content: center;
    padding: 64px 32px;
  }
  .column {
    width: min(520px, 100%);
    display: flex;
    flex-direction: column;
    gap: 36px;
  }
  .heading {
    display: flex;
    align-items: center;
    gap: 18px;
  }
  h1 {
    margin: 0;
    font-size: 26px; /* (VS Code's fontSize.heading1) */
    font-weight: 400;
    color: var(--fg-strong);
  }
  .subtitle {
    margin: 2px 0 0;
    font-size: 18px; /* (heading2) */
    color: var(--fg-muted);
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  h2 {
    margin: 0 0 4px;
    font-size: 18px;
    font-weight: 400;
    color: var(--fg);
  }
  p {
    margin: 0;
    line-height: 1.5;
  }
  .muted {
    color: var(--fg-muted);
  }
  .link {
    align-self: flex-start;
    display: flex;
    align-items: center;
    gap: 6px;
    color: var(--fg-link);
  }
  .link:hover {
    color: var(--fg-link-hover);
    text-decoration: underline;
  }
</style>
