<script lang="ts">
  /*
   * What the editor shows while no game is set up: VS Code's welcome page (contrib/welcomeGettingStarted/browser/
   * media/gettingStarted.css). Its grid: a header row a quarter of the height down, then two columns (Start and Recent
   * on the left; on the right, where VS Code lists walkthroughs, how Stroma works). Narrow windows stack the columns.
   */
  import { scrollbar } from '$lib/scrollbar';

  let { onaddgame }: { onaddgame: () => void } = $props();

  let width = $state(1000);
</script>

<div
  class="gettingStartedContainer"
  class:width-constrained={width < 600}
  bind:clientWidth={width}
  use:scrollbar={{ hidden: true }}
>
  <div class="gettingStartedCategoriesContainer">
    <div class="header">
      <h1 class="product-name">Stroma</h1>
      <p class="subtitle description">Mod manager</p>
    </div>

    <div class="categories-column left">
      <div class="index-list start-container">
        <h2>Start</h2>
        <ul>
          <li>
            <button class="button-link" onclick={onaddgame}>
              <span class="icon-widget codicon codicon-add"></span>Add a Game...
            </button>
          </li>
        </ul>
      </div>
      <div class="index-list recently-opened">
        <h2>Recent</h2>
        <p class="empty">You have no games yet. Add one to start.</p>
      </div>
    </div>

    <div class="categories-column right">
      <div class="index-list">
        <h2>How it works</h2>
        <p>
          Stroma finds the games you have installed through Steam. Each game you add gets its own folder in
          Stroma\Library, with its mods and profiles. The game's own folder stays untouched.
        </p>
        <p class="description-small">Crimson Desert is supported. Other games can be added to organise their mods.</p>
      </div>
    </div>
  </div>
</div>

<style>
  .gettingStartedContainer {
    flex: 1;
    min-height: 0;
    overflow: auto;
    font-size: 13px;
    color: var(--fg);
    background: var(--editor-bg);
    padding: 12px 24px;
  }
  /* The grid (gettingStarted.css:110-135). */
  .gettingStartedCategoriesContainer {
    display: grid;
    height: 100%;
    max-width: 1200px;
    margin: 0 auto;
    grid-template-rows: 25% minmax(min-content, auto) min-content;
    grid-template-columns: 1fr 6fr 1fr 6fr 1fr;
    grid-template-areas:
      '.  header header header .'
      '. left-column . right-column .'
      '. footer footer footer .';
  }
  .width-constrained .gettingStartedCategoriesContainer {
    grid-template-rows: auto min-content minmax(min-content, auto) min-content;
    grid-template-columns: 1fr;
    grid-template-areas: 'header' 'left-column' 'right-column' 'footer';
  }
  .header {
    grid-area: header;
    align-self: end;
  }
  .left {
    grid-area: left-column;
  }
  .right {
    grid-area: right-column;
  }
  h1 {
    padding: 5px 0 0;
    margin: 0;
    font-weight: normal;
    font-size: 2.7em;
    white-space: nowrap;
    line-height: normal;
  }
  .description {
    margin: 0.6em 0 0;
    color: var(--fg-description);
    line-height: 1.4em;
    font-size: 1.4em;
  }
  h2 {
    font-weight: 400;
    margin: 0 0 5px;
    font-size: 1.5em;
    line-height: normal;
  }
  .categories-column {
    padding-top: 32px;
  }
  .index-list {
    margin-bottom: 32px;
  }
  ul {
    margin: 0;
    padding: 0;
    line-height: 24px;
  }
  li {
    list-style: none;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  /* Links (gettingStarted.css:287-293, 879-898): the link colour, no underline. */
  .button-link {
    margin: 2px 0;
    color: var(--fg-link);
    line-height: 24px;
  }
  .icon-widget {
    font-size: 20px;
    padding-right: 8px;
    position: relative;
    top: 3px;
  }
  p {
    margin: 0 0 8px;
    line-height: 1.4em;
    max-width: 520px;
  }
  .empty,
  .description-small {
    color: var(--fg-description);
  }
</style>
