<script lang="ts">
  /*
   * Report a Problem (#69, workbench/problemreport.svelte.ts): VS Code's issue reporter as a tab: what goes along with a report,
   * each part with its box and its text to read, and the way to GitHub's bug form. What happened is written there: people
   * answer there too, and nothing is typed twice.
   */
  import { onMount, untrack } from 'svelte';
  import FileEditor from './FileEditor.svelte';
  import LoadState from './LoadState.svelte';
  import Select from './Select.svelte';
  import { takesFocus } from '#lib/focus.ts';
  import { hover } from '#lib/hover.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import { ABOUT, type ProblemReport } from '#lib/workbench/problemreport.svelte.ts';

  let {
    report,
    games,
    onpack,
    onform,
    onreveal,
    onlink,
  }: {
    report: ProblemReport;
    games: { id: string; name: string }[];
    /** Makes the pack (`open`: and opens the bug form). */
    onpack: (open: boolean) => void;
    onform: () => void;
    /** Shows the pack in File Explorer. */
    onreveal: () => void;
    onlink: (url: string) => void;
  } = $props();

  const options = $derived([
    { value: '', label: 'No game' },
    ...games.map(({ id, name }) => ({ value: id, label: name })),
  ]);
  const parts = $derived(report.parts.state === 'there' ? report.parts.value : []);
  const shown = $derived(parts.find((p) => p.id === report.shown));
  const cannot = $derived(report.packing || !report.chosen.length);

  const size = (letters: number) =>
    letters < 1024 ? 'under 1 KB' : letters < 1 << 20 ? `${Math.round(letters / 1024)} KB` : '1 MB';

  onMount(() => {
    if (!report.isRead) void report.read();
  });
  // (its game was taken out of Stroma, or moved to another library)
  $effect(() => {
    const isGone = report.game && !games.some((g) => g.id === report.game);
    if (isGone) untrack(() => void report.read(''));
  });
</script>

<div class="problem-report" role="region" aria-label="Report a Problem">
  <div class="top" tabindex="-1" {@attach scrollbar()} {@attach takesFocus()}>
    <h1>Report a Problem</h1>
    <p>
      Stroma packs what helps to find the cause into one file. You drag it into the bug form on GitHub and write there
      what happened. Reports are public: your Windows name, your account names and your own folders are already taken
      out.
    </p>
    <div class="line">
      <span>Game</span>
      <Select {options} value={report.game} label="Game" width={260} onchange={(game) => void report.read(game)} />
      <button
        class="icon-button codicon codicon-refresh"
        aria-label="Read Again"
        {@attach hover({ text: 'Read Again: what happened since is in it then' })}
        onclick={() => void report.read()}
      ></button>
    </div>
    {#if report.parts.state !== 'there'}
      <LoadState of={report.parts} what="what goes into the report" />
    {:else}
      <ul aria-label="What goes into the report">
        {#each parts as part (part.id)}
          {const { label, description } = $derived(ABOUT[part.id] ?? { label: part.file, description: '' })}
          {const isIn = $derived(!report.left.includes(part.id))}
          <li class={{ shown: part.id === report.shown }}>
            <button
              class="monaco-checkbox"
              role="checkbox"
              aria-checked={isIn}
              aria-label={`Include ${label}`}
              onclick={() => report.toggle(part.id)}
            >
              <span class={['codicon codicon-check', { unchecked: !isIn }]}></span>
            </button>
            <button
              class="part"
              aria-pressed={part.id === report.shown}
              {@attach hover({ text: `Show ${part.file} below` })}
              onclick={() => (report.shown = part.id)}
            >
              <span class="name">{label}</span>
              <span class="about">{description}</span>
              <span class="size">{size(part.length)}</span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
    <div class="line">
      <button class="monaco-button primary" disabled={cannot} onclick={() => onpack(true)}>
        Create Pack and Open GitHub
      </button>
      <button class="monaco-button secondary" disabled={cannot} onclick={() => onpack(false)}>Create Pack</button>
      {#if report.parts.state === 'there' && !report.chosen.length}
        <span class="about">Tick at least one part</span>
      {/if}
    </div>
    <div role="status">
      {#if report.pack}
        <p class="made">
          <span class="codicon codicon-check" aria-hidden="true"></span>
          <span>
            <b>{report.pack}</b> is in your Downloads folder. Drag it into the form's Log box.
            <button class="link" onclick={onreveal}>Show in File Explorer</button>
            <button class="link" onclick={onform}>Open the Bug Form</button>
          </span>
        </p>
      {/if}
    </div>
  </div>
  {#if shown}
    {#key shown.text}
      <FileEditor
        text={shown.text}
        active
        quiet
        readOnly
        note={`${shown.file}, as it goes into the pack${report.left.includes(shown.id) ? ' once it is ticked' : ''}`}
        {onlink}
      />
    {/key}
  {/if}
</div>

<style>
  .problem-report {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    background: var(--editor-bg);
    color: var(--editor-fg);
    font-size: 13px;
  }
  .top {
    flex-shrink: 1;
    min-height: 120px;
    max-height: 65%;
    overflow: auto;
    outline: none;
    padding: 16px 24px 12px;
    border-bottom: 1px solid var(--widget-border);
  }
  h1 {
    margin: 0 0 8px;
    font-size: 26px;
    font-weight: 600;
  }
  p {
    max-width: 760px;
    margin: 0 0 12px;
    line-height: 20px;
  }
  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
  }
  ul {
    max-width: 760px;
    margin: 12px 0;
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 8px;
    border-radius: var(--radius-s);
  }
  li:hover {
    background: var(--list-hover);
  }
  li.shown {
    background: var(--list-selected-inactive);
  }
  .unchecked {
    visibility: hidden;
  }
  .part {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: baseline;
    gap: 8px;
    padding: 5px 0;
    line-height: 18px;
    text-align: left;
  }
  .name {
    flex-shrink: 0;
  }
  .about,
  .size {
    color: var(--fg-description);
  }
  .about {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .made {
    display: flex;
    align-items: baseline;
    gap: 6px;
    max-width: none;
    margin: 10px 0 0;
  }
  .link {
    margin-left: 6px;
    padding: 0;
    color: var(--fg-link);
    font: inherit;
  }
  .link:hover {
    text-decoration: underline;
  }
</style>
