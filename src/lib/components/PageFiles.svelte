<script lang="ts">
  /*
   * The files of a mod's page (the side bar's ModPage, the mod window's NexusTab), as VS Code's extension page lists its
   * additional details (a 120 % title, 90 % entries): the downloaded ones, then the others Nexus Mods has.
   */
  import { bytes, currentFiles, shortDate } from '$lib/format';
  import type { Download, DownloadArchive, DownloadUpdate, ModFile } from '$lib/types';

  let {
    download,
    files,
    update,
    getLabel,
    oninstall,
    onget,
    onupdate,
  }: {
    download: Download;
    /** Its page's files, newest first (null while they are read). */
    files: ModFile[] | null;
    /** Its installed file's update, when checked: that file says Update. */
    update?: DownloadUpdate;
    /** The button of a file that isn't downloaded yet. */
    getLabel: string;
    /** Install (or install again) one of the archives. */
    oninstall: (archive: DownloadArchive) => void;
    onget: (file: ModFile) => void;
    onupdate: () => void;
  } = $props();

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

{#if download.archives.length}
  <section class="additional">
    <h2>Downloaded Files</h2>
    {#each download.archives as archive (archive.file)}
      {@const newer = updates(archive.fileId)}
      {@render file(
        archive.title,
        archive.version,
        `${bytes(archive.size)} · ${shortDate(archive.modified)}${archive.installed.length ? ' · installed' : ''}`,
        newer ? 'Update' : archive.installed.length ? 'Reinstall' : 'Install',
        newer,
        () => (newer ? onupdate() : oninstall(archive)),
      )}
    {/each}
  </section>
{/if}
{#if offered.length}
  <section class="additional">
    <h2>{download.archives.length ? 'More Files' : 'Files'} on Nexus Mods</h2>
    {#each offered as f (f.fileId)}
      {@const newer = updates(f.fileId)}
      {@const mine = download.installed.some((i) => i.fileId === f.fileId)}
      {@render file(
        f.name,
        f.version,
        `${KINDS[f.category] ?? 'File'} · ${shortDate(f.date)}${mine ? ' · installed' : ''}`,
        newer ? 'Update' : getLabel,
        newer,
        () => (newer ? onupdate() : onget(f)),
      )}
    {/each}
  </section>
{:else if !download.archives.length}
  <p class="placeholder">
    {files === null ? 'Reading the files...' : 'The mod has no files to download on Nexus Mods.'}
  </p>
{/if}

{#snippet file(
  title: string,
  version: string | null,
  meta: string,
  action: string,
  prominent: boolean,
  run: () => void,
)}
  <div class="file">
    <div class="file-text">
      <div class="file-name">
        {title}{#if version && !title.includes(version)}<span class="label-description">{version}</span>{/if}
      </div>
      <div class="file-meta">{meta}</div>
    </div>
    <button class="label" class:prominent onclick={run}>{action}</button>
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
  .file .label {
    margin: 0;
  }
  .placeholder {
    margin: 4px 8px;
    color: var(--fg-description);
  }
</style>
