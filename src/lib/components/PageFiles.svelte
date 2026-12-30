<script lang="ts">
  /*
   * The files of a mod's page (the side bar's ModPage, the mod window's NexusTab), as VS Code's extension page lists its
   * additional details (a 120 % title, 90 % entries): what the page lists as required (as it stands in the open
   * profile), then its files, each once: installed, downloaded or only on Nexus Mods (#144).
   */
  import LoadState from './LoadState.svelte';
  import WorkButton from './WorkButton.svelte';
  import type { Subject, Work } from '#lib/workbench/operations.svelte.ts';
  import { valueOf, type Loaded } from '#lib/loaded.ts';
  import { contextmenu } from '#lib/contextmenu.svelte.ts';
  import { bytes, currentFiles, shortDate } from '#lib/format.ts';
  import { FILE_KINDS, filesOf, type PageFile } from '#lib/pagefiles.ts';
  import { requirementActions } from '#lib/types.ts';
  import { POSSIBLE, updateLabel } from '#lib/updates.ts';
  import type {
    Download,
    DownloadArchive,
    DownloadUpdate,
    MenuEntry,
    ModFile,
    Requirement,
    RequirementAction,
  } from '#lib/types.ts';

  let {
    download,
    files: read,
    updates,
    getLabel,
    doing,
    oninstall,
    onget,
    onupdate,
    onpossible,
    requirements = [],
    onrequirement,
    archiveMenu,
  }: {
    download: Download;
    /** Its page's files, newest first. */
    files: Loaded<ModFile[]>;
    /** Its installed files' updates, when checked: those files say Update. */
    updates?: DownloadUpdate[];
    /** The button of a file that isn't downloaded yet. */
    getLabel: string;
    /** What runs on a mod or a file of it now, for its button. */
    doing: (mod: Subject) => Work | undefined;
    /** Install (or install again) one of the archives. */
    oninstall: (archive: DownloadArchive) => void;
    onget: (file: ModFile) => void;
    onupdate: (update: DownloadUpdate) => void;
    /** Asks whether a newer file is an installed one's update. */
    onpossible: (update: DownloadUpdate) => void;
    /** What its page lists as required, as it stands in the open profile (its installed mod's). */
    requirements?: Requirement[];
    onrequirement?: (r: Requirement, action: RequirementAction) => void;
    /** A downloaded file's right-click menu, `first` being its button. */
    archiveMenu: (archive: DownloadArchive, first: MenuEntry) => MenuEntry[];
  } = $props();

  const ACTION_LABELS: Record<RequirementAction, string> = {
    'switch-on': 'Turn On',
    get: 'Get',
    ignore: 'Ignore',
    warn: 'Warn Again',
    open: 'Open',
  };
  /** Where a requirement stands, in words. */
  const STATES: Record<Requirement['state'], string> = {
    met: 'Installed',
    off: 'Turned off in this profile',
    missing: 'Not installed',
    ignored: 'Ignored',
    included: 'Included in this mod',
    'by-stroma': 'Not needed: Stroma does this itself',
    unchecked: 'Not checked',
  };
  const ICONS: Record<Requirement['state'], string> = {
    met: 'check',
    off: 'warning',
    missing: 'circle-large-outline',
    ignored: 'circle-slash',
    included: 'check',
    'by-stroma': 'check',
    unchecked: 'info',
  };

  /** Its files, each once (lib/pagefiles.ts); the older downloads are folded at the end. */
  const all = $derived(filesOf(download, valueOf(read) ?? undefined, updates));
  const current = $derived(all.filter((f) => !f.older));
  const older = $derived(all.filter((f) => f.older));
  let openedOf = $state<string | null>(null);
  const opened = $derived(openedOf === download.key);

  const LOOKS: Record<PageFile['state'], [icon: string, says: string]> = {
    installed: ['check', 'Installed'],
    downloaded: ['archive', 'Downloaded'],
    online: ['cloud', 'On Nexus Mods'],
  };
  const about = ({ state, archive, file, newer, possible }: PageFile) =>
    [
      ...(possible?.file ? [`${possible.file.name} came out on ${shortDate(possible.file.date)}`] : []),
      ...(newer
        ? [`${newer.file?.version ?? 'A newer file'} is out${newer.file ? ` since ${shortDate(newer.file.date)}` : ''}`]
        : []),
      ...(file ? [FILE_KINDS[file.category] ?? 'File'] : read.state === 'there' ? ['Not on Nexus Mods'] : []),
      ...(archive ? [bytes(archive.size)] : file?.size ? [bytes(file.size * 1024)] : []),
      ...(newer
        ? []
        : state === 'online' && file
          ? [shortDate(file.date)]
          : archive
            ? [shortDate(archive.modified)]
            : []),
    ].join(' · ');
  const actionOf = ({ state, archive, file, newer, possible }: PageFile): [label: string, run: () => void] | null => {
    if (newer) return [updateLabel(newer.version), () => onupdate(newer)];
    if (possible) return [POSSIBLE, () => onpossible(possible)];
    if (archive) return [state === 'installed' ? 'Reinstall' : 'Install', () => oninstall(archive)];
    if (file && currentFiles([file]).length) return [state === 'installed' ? 'Reinstall' : getLabel, () => onget(file)];
    return null;
  };
</script>

{#if requirements.length}
  <section class="additional">
    <h2>Requirements</h2>
    {#each requirements as r, i (i)}
      {const actions = $derived(requirementActions(r))}
      <!-- (one its author calls optional is never a warning: switched off, it looks as one not installed) -->
      {const look = $derived(r.optional && r.state === 'off' ? 'missing' : r.state)}
      <div
        class="file"
        {@attach contextmenu(() => actions.map((a) => ({ label: ACTION_LABELS[a], run: () => onrequirement?.(r, a) })))}
      >
        <span class="codicon codicon-{ICONS[look]} requirement-{look}"></span>
        <div class="file-text">
          <div class="file-name">
            {r.name}{#if r.dlc}<span class="label-description">DLC</span>{/if}
          </div>
          <div class="file-meta">
            {r.optional ? 'Optional · ' : ''}{STATES[r.state]}{r.notes ? ` · ${r.notes}` : ''}
          </div>
        </div>
        {#each actions as action, i (action)}
          <button
            class={['label', { prominent: i === 0 && action !== 'ignore' }]}
            onclick={() => onrequirement?.(r, action)}
          >
            {ACTION_LABELS[action]}
          </button>
        {/each}
      </div>
    {/each}
  </section>
{/if}
{#if all.length}
  <section class="additional">
    {#each current as f (f.key)}{@render file(f)}{/each}
    {#if older.length}
      <button class="older" aria-expanded={opened} onclick={() => (openedOf = opened ? null : download.key)}>
        <span class="codicon codicon-chevron-{opened ? 'down' : 'right'}"></span>Older Versions
        <span class="label-description">{older.length}</span>
      </button>
      {#if opened}{#each older as f (f.key)}{@render file(f)}{/each}{/if}
    {/if}
  </section>
{/if}
{#if read.state !== 'there'}
  <LoadState of={read} what="the mod's files" />
{:else if !all.length}
  <p class="placeholder">The mod has no files to download on Nexus Mods.</p>
{/if}

{#snippet file(f: PageFile)}
  {const [icon, says] = $derived(LOOKS[f.state])}
  {const action = $derived(actionOf(f))}
  {const work = $derived(
    doing({ modId: download.modId, fileId: f.archive?.fileId ?? f.file?.fileId, files: f.archive && [f.archive.file] }),
  )}
  <!-- (its button also in its right-click menu) -->
  <div
    class="file"
    {@attach contextmenu(() => {
      const button = action ? [{ label: action[0], disabled: !!work, run: action[1] }] : [];
      return f.archive && action ? archiveMenu(f.archive, button[0]) : button;
    })}
  >
    <span class={['codicon', `codicon-${icon}`, 'state', { installed: f.state === 'installed' }]} aria-hidden="true"
    ></span>
    <div class="file-text">
      <div class="file-name">
        {f.name}{#if f.version && !f.name.includes(f.version)}<span class="label-description">{f.version}</span>{/if}
      </div>
      <div class="file-meta"><span class="says">{says}</span> · {about(f)}</div>
    </div>
    {#if action}
      <WorkButton {work} class={['label', { prominent: !!f.newer }]} onclick={action[1]}>{action[0]}</WorkButton>
    {/if}
  </div>
{/snippet}

<style>
  .additional + .additional {
    margin-top: 20px;
  }
  .additional h2 {
    margin: 0;
    padding-bottom: 12px;
    font-size: 120%;
    font-weight: normal;
  }
  .file {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 0;
    font-size: 90%;
  }
  .file-text {
    flex: 1;
    min-width: 0;
  }
  .file-name {
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .file-meta {
    color: var(--fg-description);
  }
  .file :global(.label) {
    margin: 0;
  }
  .file > .codicon {
    flex: none;
  }
  .state {
    color: var(--fg-description);
  }
  .state.installed {
    color: var(--git-added);
  }
  .says {
    color: var(--fg);
  }
  .older {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
    padding: 6px 0;
    font-size: 90%;
    text-align: left;
  }
  /* (the mod list's warning colour for what it warns about; the rest quiet) */
  .requirement-off {
    color: var(--warning);
  }
  .requirement-met,
  .requirement-missing,
  .requirement-ignored,
  .requirement-included,
  .requirement-by-stroma,
  .requirement-unchecked {
    color: var(--fg-description);
  }
  .placeholder {
    margin: 4px 8px;
    color: var(--fg-description);
  }
</style>
