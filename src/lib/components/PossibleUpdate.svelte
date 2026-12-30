<script lang="ts">
  /*
   * Whether a newer file of a mod's page is the installed one's update (#145): Nexus Mods doesn't link the two, so only the
   * user can tell. The two files one above the other, with what tells them apart; closing it changes nothing.
   */
  import Dialog from './Dialog.svelte';
  import { bytes, shortDate } from '#lib/format.ts';
  import { hover } from '#lib/hover.ts';
  import { FILE_KINDS } from '#lib/pagefiles.ts';
  import { stillOffered } from '#lib/updates.ts';
  import type { DownloadUpdate, ModFile } from '#lib/types.ts';

  let { update, answer }: { update: DownloadUpdate; answer: (isUpdate: boolean | null) => void } = $props();

  const gone = $derived(!!update.mine && !stillOffered(update.mine));
  const files = $derived<[label: string, file: ModFile | null][]>([
    ['Installed', update.mine],
    ['Newer file', update.file],
  ]);
  const about = (file: ModFile) =>
    [
      FILE_KINDS[file.category] ?? 'No longer on its page',
      shortDate(file.date),
      ...(file.size ? [bytes(file.size * 1024)] : []),
    ].join(' · ');
</script>

<Dialog
  title="Is this an update of '{update.modName}'?"
  width={520}
  buttons={[
    { label: "It's an &Update", run: () => answer(true) },
    { label: "It's a &Different File", secondary: true, run: () => answer(false) },
  ]}
  oncancel={() => answer(null)}
>
  {#snippet icon()}<span class="codicon codicon-question"></span>{/snippet}
  <div class="dialog-message-detail">
    {gone
      ? "Its page no longer offers the installed file, and Nexus Mods doesn't say what takes its place."
      : "Nexus Mods doesn't say whether the newer file is another version of the installed one or something else."}
  </div>
  <dl>
    {#each files as [label, file] (label)}
      {#if file}
        <div>
          <dt>{label}</dt>
          <dd>
            <div class="name">
              {file.name}{#if file.version}<span class="label-description">{file.version}</span>{/if}
            </div>
            <div class="about">{about(file)}</div>
            {#if file.description}
              <div class="words" {@attach hover({ text: file.description, whenCut: true })}>{file.description}</div>
            {/if}
          </dd>
        </div>
      {/if}
    {/each}
  </dl>
</Dialog>

<style>
  dl {
    display: flex;
    flex-direction: column;
    gap: 14px;
    margin: 14px 0 0;
  }
  dl > div {
    display: grid;
    grid-template-columns: 90px 1fr;
  }
  dt,
  .about {
    color: var(--fg-description);
  }
  dd {
    min-width: 0;
    margin: 0;
  }
  .name {
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  /* (both files stay in sight) */
  .words {
    display: -webkit-box;
    -webkit-box-orient: vertical;
    -webkit-line-clamp: 6;
    line-clamp: 6;
    overflow: hidden;
    margin-top: 4px;
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
</style>
