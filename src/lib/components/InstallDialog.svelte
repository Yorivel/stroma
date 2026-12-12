<script lang="ts">
  /*
   * The install dialog (#5): a mod with parts (a DMM pack's modules, or variants) asks which to use before it goes in,
   * and its ⚙ in the mod list asks again (Save). Built as VS Code's custom dialog (base/browser/ui/dialog/dialog.ts,
   * dialog.css with Modern UI's rules, measured from VS Code 1.146's workbench CSS): a 50% black block over the whole
   * window, the box centred on it in the dialog's frosted glass (editorWidget.background), 8 px corners, shadow-xl,
   * 4 px padding; the close button at the top right (8 px in); the message row (16 px 8 px 0) with the icon - here the
   * mod's picture, 128 x 72 - and the message (13 px semibold, 2 px above and 12 px below) over its detail
   * (descriptionForeground, 20 px lines); the buttons at the bottom right (16 px above, 4 px apart). Escape cancels,
   * Tab stays inside, the first button has focus, Left / Right move between the buttons.
   *
   * The content is Stroma's own (the approved preview): author and version, a Nexus Mods line, the description, then
   * the parts as rows - checkboxes for modules (a required one locked on), radios for variants - and a count line.
   * Installing, the dialog opens at once and asks Nexus meanwhile (`nexus`: 'busy', then what was found or null): the
   * page's picture fades in (0.3 s) over the placeholder, and the line names the page, the file, its endorsements and
   * a newer version when there is one.
   */
  import { onMount } from 'svelte';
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

  let box: HTMLElement;
  let buttons: HTMLElement;
  // Focus: the first button (dialog.ts focuses its default button); on closing it goes back where it was. The
  // window's buttons dim as under a modal (TitleBar reads data-modal).
  onMount(() => {
    const before = document.activeElement;
    document.documentElement.dataset.modal = '';
    buttons.querySelector<HTMLElement>('button')?.focus();
    return () => {
      delete document.documentElement.dataset.modal;
      if (before instanceof HTMLElement && before.isConnected) before.focus();
    };
  });

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      answer(false);
    } else if (e.key === 'Tab') {
      // (Tab stays in the dialog, as dialog.ts's focus trap)
      const stops = [...box.querySelectorAll<HTMLElement>('button:not(:disabled)')];
      const at = stops.indexOf(document.activeElement as HTMLElement);
      const next = stops[(at + (e.shiftKey ? -1 : 1) + stops.length) % stops.length];
      if (next) {
        e.preventDefault();
        next.focus();
      }
    } else if ((e.key === 'ArrowLeft' || e.key === 'ArrowRight') && buttons.contains(document.activeElement)) {
      const list = [...buttons.querySelectorAll<HTMLElement>('button')];
      const at = list.indexOf(document.activeElement as HTMLElement);
      list[(at + (e.key === 'ArrowRight' ? 1 : -1) + list.length) % list.length]?.focus();
      e.preventDefault();
    }
    // (the window's shortcuts are held back meanwhile, as under a modal)
    e.stopPropagation();
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions (the block: keys are the dialog's while it is open) -->
<div class="monaco-dialog-modal-block" {onkeydown}>
  <div
    class="monaco-dialog-box glass"
    role="dialog"
    aria-modal="true"
    aria-labelledby="install-dialog-title"
    tabindex="-1"
    bind:this={box}
  >
    <div class="dialog-buttons-row">
      <div class="dialog-buttons" bind:this={buttons}>
        <button class="monaco-button primary" onclick={() => answer(true)}>{verb}</button>
        <button class="monaco-button secondary" onclick={() => answer(false)}>Cancel</button>
      </div>
    </div>
    <div class="dialog-message-row">
      <div class="dialog-icon picture">
        <span class="codicon codicon-package"></span>
        {#if found?.thumbnailUrl}
          <img src={found.thumbnailUrl} alt="" class:shown={pictureShown} onload={() => (pictureShown = true)} />
        {/if}
      </div>
      <div class="dialog-message-container">
        <div class="dialog-message" id="install-dialog-title">{title}</div>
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
                <span class="codicon codicon-loading codicon-modifier-spin"></span><span
                  >Looking up on Nexus Mods...</span
                >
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
      </div>
    </div>
    <div class="dialog-toolbar-row">
      <button class="icon-button" aria-label="Close Dialog" onclick={() => answer(false)}>
        <span class="codicon codicon-close"></span>
      </button>
    </div>
  </div>
</div>

<style>
  /* dialog.css: the block over the whole window, dimmed. */
  .monaco-dialog-modal-block {
    position: fixed;
    inset: 0;
    z-index: 2575;
    display: flex;
    justify-content: center;
    align-items: center;
    background: rgba(0, 0, 0, 0.5);
  }
  /* The box: its parts in reverse (buttons last on screen, first for focus), min 440 px, at most 90% of the window. */
  .monaco-dialog-box {
    position: relative;
    display: flex;
    flex-direction: column-reverse;
    box-sizing: border-box;
    width: 620px;
    min-width: 440px;
    max-width: 90vw;
    max-height: 90vh;
    min-height: 75px;
    padding: 4px;
    overflow: hidden;
    color: var(--fg);
    border-radius: var(--radius-l);
    box-shadow: var(--shadow-xl);
  }
  .monaco-dialog-box:focus {
    outline: none;
  }
  .dialog-toolbar-row {
    position: absolute;
    top: 8px;
    right: 8px;
  }
  .dialog-message-row {
    display: flex;
    flex-grow: 1;
    align-items: flex-start;
    min-height: 0;
    padding: 16px 8px 0;
    overflow: hidden;
  }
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
  .dialog-message-container {
    display: flex;
    flex-direction: column;
    align-self: stretch;
    min-height: 0;
    padding: 0 20px 0 8px;
    overflow: hidden auto;
    word-wrap: break-word;
    user-select: text;
  }
  .dialog-message {
    display: flex;
    align-items: center;
    min-height: 22px;
    margin: 2px 0 12px;
    font-size: 13px;
    font-weight: 600;
  }
  .dialog-message-detail {
    color: var(--fg-description);
    line-height: 20px;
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
  .dialog-buttons-row {
    display: flex;
    align-items: center;
    padding: 16px 0 0;
    overflow: hidden;
    white-space: nowrap;
  }
  .dialog-buttons {
    display: flex;
    justify-content: flex-end;
    width: 100%;
    margin-left: 67px;
    overflow: hidden;
  }
  .dialog-buttons .monaco-button {
    margin: 4px;
    outline-offset: 1px;
  }
</style>
