<script lang="ts">
  /*
   * The install dialog (#5): a mod with parts (a DMM pack's modules, or variants) asks which to use before it goes in,
   * and its ⚙ in the mod list asks again (Save). VS Code's custom dialog (Dialog.svelte), the icon's place holding the
   * mod's picture, 128 x 72.
   *
   * The content is Stroma's own (the approved preview): author and version, a Nexus Mods line, the description, then
   * the parts as rows - checkboxes for modules (a required one locked on), radios for variants - and a count line.
   * Installing, the dialog opens at once and asks Nexus meanwhile (`nexus`: 'busy', then what was found or null): the
   * page's picture fades in (0.3 s) over the placeholder, and the line names the page, the file, its endorsements and
   * a newer version when there is one.
   */
  import Dialog from '$lib/components/Dialog.svelte';
  import type { Choice, NexusFound, PartsView } from '$lib/types';

  let {
    title,
    author = null,
    version = null,
    description = null,
    parts,
    verb,
    nexus,
    onlink,
    onanswer,
  }: {
    title: string;
    author?: string | null;
    version?: string | null;
    description?: string | null;
    parts: PartsView;
    /** The first button: Install (installing) or Save (choosing again). */
    verb: 'Install' | 'Save';
    /** The Nexus Mods lookup: under way, its answer (null: nothing found), or none asked (choosing again). */
    nexus?: 'busy' | NexusFound | null;
    /** Opens a link in the browser (the Nexus page). */
    onlink: (url: string) => void;
    /** The choice (Install / Save), or null (Cancel, Escape, the close button). */
    onanswer: (choice: Choice | null) => void;
  } = $props();

  const variants = $derived(parts.kind === 'variants');
  // (the starting choice: the profile's, or what the core suggests)
  let on = $state<string[]>([]);
  let picked = $state('');
  $effect.pre(() => {
    const c = parts.choice;
    on = 'modules' in c ? [...c.modules] : [];
    picked = 'variant' in c ? c.variant : (parts.list[0]?.folder ?? '');
  });

  const isOn = (folder: string) => (variants ? picked === folder : on.includes(folder));
  function toggle(folder: string, required = false) {
    if (variants) picked = folder;
    else if (!required) on = on.includes(folder) ? on.filter((f) => f !== folder) : [...on, folder];
  }
  const count = $derived(
    variants
      ? `Uses: ${picked}`
      : `${on.length} of ${parts.list.length} module${parts.list.length === 1 ? '' : 's'} on`,
  );
  const hint = $derived(
    variants
      ? `Only one can be used at a time. All ${parts.list.length} stay in the mod, so you can switch later without installing again.`
      : 'All modules stay together in one mod. Tick what is on now; you can change it later from the mod list, per profile.',
  );

  const found = $derived(nexus && nexus !== 'busy' ? nexus : null);
  const page = $derived(
    found ? `https://www.nexusmods.com/${found.gameDomain ?? 'crimsondesert'}/mods/${found.modId}` : '',
  );
  const newer = $derived(
    found?.latestVersion && found.fileVersion && found.latestVersion !== found.fileVersion ? found.latestVersion : null,
  );
  let pictureShown = $state(false);

  function answer(yes: boolean) {
    onanswer(yes ? (variants ? { variant: picked } : { modules: on }) : null);
  }
</script>

<Dialog {title} buttons={[{ label: verb, run: () => answer(true) }]} oncancel={() => answer(false)}>
  {#snippet icon()}
    <div class="picture">
      <span class="codicon codicon-package"></span>
      {#if found?.thumbnailUrl}
        <img src={found.thumbnailUrl} alt="" class:shown={pictureShown} onload={() => (pictureShown = true)} />
      {/if}
    </div>
  {/snippet}
  <div class="dialog-message-detail">
    {#if author || version}
      <div class="meta">
        {#if author}<span>{author}</span>{/if}
        {#if version}<span class="version">v{version}</span>{/if}
      </div>
    {/if}
    {#if nexus !== undefined}
      <div class="nexus">
        {#if nexus === 'busy'}
          <span class="codicon codicon-loading codicon-modifier-spin"></span><span>Looking up on Nexus Mods...</span>
        {:else if found?.by === 'hash'}
          <span
            >From <a href={page} onclick={(e) => (e.preventDefault(), onlink(page))}
              >{found.modName ?? `mod ${found.modId}`}</a
            > on Nexus Mods</span
          >
          {#if found.fileVersion}<span>·</span><span>file {found.fileVersion} (id {found.fileId})</span>{/if}
          {#if found.endorsements !== null}<span>·</span><span>{found.endorsements} endorsements</span>{/if}
          {#if newer}<span class="newer">{newer} available</span>{/if}
        {:else if found}
          <span
            ><a href={page} onclick={(e) => (e.preventDefault(), onlink(page))}>Nexus Mods {found.modId}</a>
            ({found.by === 'meta' ? "from the download's notes" : 'from the file name'}; no picture)</span
          >
        {:else}
          <span>Not found on Nexus Mods</span>
        {/if}
      </div>
    {/if}
    {#if description}<div class="description">{description}</div>{/if}
  </div>
  <div class="parts">
    <h2>{variants ? 'Variants' : 'Modules'}</h2>
    <div class="hint">{hint}</div>
    {#each parts.list as part (part.folder)}
      {@const checked = isOn(part.folder)}
      <button
        class="part"
        class:locked={part.required}
        role={variants ? 'radio' : 'checkbox'}
        aria-checked={checked}
        aria-disabled={part.required}
        onclick={() => toggle(part.folder, part.required)}
      >
        <span class="monaco-checkbox" class:radio={variants} class:checked class:locked={part.required}>
          {#if checked && !variants}<span class="codicon codicon-check"></span>{/if}
        </span>
        <span class="part-title"
          >{part.folder}{#if part.required}<span class="required">always on</span>{/if}</span
        >
        {#if part.description}<span class="part-description">{part.description}</span>{/if}
      </button>
    {/each}
    <div class="count">{count}</div>
  </div>
</Dialog>

<style>
  /* The icon's place holds the mod's picture (16:9; a placeholder until there is one). */
  .picture {
    flex: 0 0 128px;
    height: 72px;
    display: grid;
    place-items: center;
    border-radius: var(--radius-s);
    background: var(--checkbox-bg);
    color: var(--fg-description);
  }
  .picture {
    position: relative;
    overflow: hidden;
  }
  .picture .codicon {
    font-size: 24px;
  }
  .picture img {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    object-fit: cover;
    opacity: 0;
    transition: opacity 0.3s ease-out;
  }
  .picture img.shown {
    opacity: 1;
  }
  .nexus {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0 6px;
    font-size: 12px;
  }
  .nexus a {
    color: var(--fg-link);
    text-decoration: none;
  }
  .nexus a:hover {
    text-decoration: underline;
  }
  .nexus .codicon {
    font-size: 14px;
  }
  .newer {
    padding: 0 5px;
    line-height: 18px;
    color: var(--button-fg);
    background: var(--button-bg);
    border-radius: 2px;
  }
  .meta {
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .version {
    padding: 0 5px;
    line-height: 18px;
    font-size: 11px;
    color: var(--badge-fg);
    background: var(--badge-bg);
    border-radius: 2px;
  }
  .description {
    margin-top: 4px;
    white-space: pre-wrap;
  }
  .parts {
    padding-top: 15px;
    user-select: none;
  }
  .parts h2 {
    margin: 0 0 2px;
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    color: var(--fg-description);
  }
  .hint {
    margin-bottom: 6px;
    color: var(--fg-description);
    line-height: 18px;
  }
  /* A part: its box, its name (semibold) and what it does under it. */
  .part {
    display: grid;
    grid-template-columns: 18px 1fr;
    gap: 2px 8px;
    width: 100%;
    padding: 6px 8px;
    text-align: left;
    color: inherit;
    background: none;
    border: 0;
    border-radius: var(--radius-s);
    cursor: pointer;
  }
  .part:hover {
    background: var(--list-hover);
  }
  .part:focus-visible {
    outline: 1px solid var(--focus);
    outline-offset: -1px;
  }
  .part.locked {
    cursor: default;
  }
  .part-title {
    font-weight: 600;
  }
  .required {
    margin-left: 6px;
    font-weight: 400;
    font-size: 12px;
    color: var(--fg-description);
  }
  .part-description {
    grid-column: 2;
    color: var(--fg-description);
  }
  .count {
    margin: 6px 8px 0;
    font-size: 12px;
    color: var(--fg-description);
  }
</style>
