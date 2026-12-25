<script lang="ts">
  /*
   * The files of a mod's page (the side bar's ModPage, the mod window's NexusTab), as VS Code's extension page lists its
   * additional details (a 120 % title, 90 % entries): what the page lists as required (as it stands in the open
   * profile), the downloaded ones, then the others Nexus Mods has.
   */
  import LoadState from './LoadState.svelte';
  import WorkButton from './WorkButton.svelte';
  import type { Subject, Work } from '#lib/workbench/operations.svelte.ts';
  import { valueOf, type Loaded } from '#lib/loaded.ts';
  import { contextmenu } from '#lib/contextmenu.svelte.ts';
  import { bytes, currentFiles, shortDate } from '#lib/format.ts';
  import { requirementActions } from '#lib/types.ts';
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
    update,
    getLabel,
    doing,
    oninstall,
    onget,
    onupdate,
    requirements = [],
    onrequirement,
    archiveMenu,
  }: {
    download: Download;
    /** Its page's files, newest first. */
    files: Loaded<ModFile[]>;
    /** Its installed file's update, when checked: that file says Update. */
    update?: DownloadUpdate;
    /** The button of a file that isn't downloaded yet. */
    getLabel: string;
    /** What runs on a mod or a file of it now, for its button. */
    doing: (mod: Subject) => Work | undefined;
    /** Install (or install again) one of the archives. */
    oninstall: (archive: DownloadArchive) => void;
    onget: (file: ModFile) => void;
    onupdate: () => void;
    /** What its page lists as required, as it stands in the open profile (its installed mod's). */
    requirements?: Requirement[];
    onrequirement?: (r: Requirement, action: RequirementAction) => void;
    /** A downloaded file's right-click menu, `first` being its button. */
    archiveMenu: (archive: DownloadArchive, first: MenuEntry) => MenuEntry[];
  } = $props();

  const files = $derived(valueOf(read));

  const ACTION_LABELS: Record<RequirementAction, string> = {
    'switch-on': 'Switch On',
    get: 'Get',
    ignore: 'Ignore',
    warn: 'Warn Again',
    open: 'Open',
  };
  /** Where a requirement stands, in words. */
  const STATES: Record<Requirement['state'], string> = {
    met: 'Installed',
    off: 'Switched off in this profile',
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

  /** Nexus's file categories, as its pages name them. */
  const KINDS: Record<string, string> = {
    MAIN: 'Main file',
    UPDATE: 'Update file',
    OPTIONAL: 'Optional file',
    MISCELLANEOUS: 'Miscellaneous file',
  };

  /** The page's files not downloaded yet (a download whose Nexus file isn't known goes by its name and version). */
  const offered = $derived(
    currentFiles(files ?? []).filter(
      (f) =>
        !download.archives.some((a) =>
          a.fileId === null ? a.title === f.name && a.version === f.version : a.fileId === f.fileId,
        ),
    ),
  );
  const updates = (fileId: number | null) =>
    fileId !== null && update?.update.kind === 'available' && update.update.fileId === fileId;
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
{#if download.archives.length}
  <section class="additional">
    <h2>Downloaded Files</h2>
    {#each download.archives as archive (archive.file)}
      {const newer = $derived(updates(archive.fileId))}
      {@render file(
        archive.title,
        archive.version,
        `${bytes(archive.size)} · ${shortDate(archive.modified)}${archive.installed.length ? ' · installed' : ''}`,
        newer ? 'Update' : archive.installed.length ? 'Reinstall' : 'Install',
        newer,
        () => (newer ? onupdate() : oninstall(archive)),
        doing({ modId: download.modId, fileId: archive.fileId, files: [archive.file] }),
        archive,
      )}
    {/each}
  </section>
{/if}
{#if offered.length}
  <section class="additional">
    <h2>{download.archives.length ? 'More Files' : 'Files'} on Nexus Mods</h2>
    {#each offered as f (f.fileId)}
      {const newer = $derived(updates(f.fileId))}
      {const mine = $derived(download.installed.some((i) => i.fileId === f.fileId))}
      {@render file(
        f.name,
        f.version,
        `${KINDS[f.category] ?? 'File'} · ${shortDate(f.date)}${mine ? ' · installed' : ''}`,
        newer ? 'Update' : getLabel,
        newer,
        () => (newer ? onupdate() : onget(f)),
        doing({ modId: download.modId, fileId: f.fileId }),
      )}
    {/each}
  </section>
{:else if read.state !== 'there'}
  <LoadState of={read} what="the mod's files" />
{:else if !download.archives.length}
  <p class="placeholder">The mod has no files to download on Nexus Mods.</p>
{/if}

{#snippet file(
  title: string,
  version: string | null,
  meta: string,
  action: string,
  prominent: boolean,
  run: () => void,
  work: Work | undefined,
  archive?: DownloadArchive,
)}
  <!-- (its button also in its right-click menu) -->
  <div
    class="file"
    {@attach contextmenu(() => {
      const button = { label: action, disabled: !!work, run };
      return archive ? archiveMenu(archive, button) : [button];
    })}
  >
    <div class="file-text">
      <div class="file-name">
        {title}{#if version && !title.includes(version)}<span class="label-description">{version}</span>{/if}
      </div>
      <div class="file-meta">{meta}</div>
    </div>
    <WorkButton {work} class={['label', { prominent }]} onclick={run}>{action}</WorkButton>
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
