<script lang="ts">
  /*
   * A Nexus Mods collection's page in the editor (#64), as VS Code's extension page (extensionEditor.ts; the mod
   * page's header and tabs, app.css `.mod-page`): its picture, name, curator, endorsements, downloads and its page on
   * Nexus Mods; its summary; then Mods (what its latest revision installs: optional ones marked) and Description
   * (Markdown as Nexus takes it, drawn as a mod's description). The open profile installed from an earlier revision:
   * Update instead of Install, and the Mods tab marks what the latest adds, changes and removes (#64), to be seen
   * before it is applied.
   */
  import { adultPictures } from '#lib/adult.ts';
  import PageFind from './PageFind.svelte';
  import WorkButton from './WorkButton.svelte';
  import type { Subject, Work } from '#lib/workbench/operations.svelte.ts';
  import LoadState from './LoadState.svelte';
  import { READING, type Loaded } from '#lib/loaded.ts';
  import Description from './Description.svelte';
  import PageTabs from './PageTabs.svelte';
  import { markdownToBBCode } from '#lib/bbcode.ts';
  import { contextmenu } from '#lib/contextmenu.svelte.ts';
  import { copyText, fadeIn } from '#lib/dom.ts';
  import { takesFocus } from '#lib/focus.ts';
  import { keepsFocus } from '#lib/focus.ts';
  import { bytes, plural } from '#lib/format.ts';
  import { hover } from '#lib/hover.ts';
  import { ListState } from '#lib/list.svelte.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import type { CollectionChanges } from '#lib/collections.ts';
  import type {
    AdultContent,
    CollectionCard,
    CollectionDetails,
    CollectionMember,
    CollectionMemberState,
    InstalledCollection,
    MenuEntry,
  } from '#lib/types.ts';

  let {
    card,
    details,
    adult,
    read = READING,
    nexusDomain,
    onlink,
    standing,
    getLabel,
    doing,
    canInstall,
    oninstall,
    onget,
    installed = null,
    progress = null,
    oncontinue,
    onfinish,
    changes = null,
    onupdate,
    showEntries,
    onopen,
  }: {
    /** What the list knew of it: shown until its details come. */
    card: CollectionCard;
    /** Its details; undefined while read, null when Nexus has no such collection any more. */
    details: CollectionDetails | null | undefined;
    /** What the account shows of adult content. */
    adult: AdultContent;
    /** How the reading of them stands. */
    read?: Loaded<unknown>;
    nexusDomain: string | null;
    onlink: (url: string) => void;
    /** Where each mod stands for the game. */
    standing: (m: CollectionMember) => CollectionMemberState;
    /** A mod not downloaded: its button's text (Premium: Install; free: Download). */
    getLabel: string;
    /** What runs on a mod or a file of it now, for its button. */
    doing: (mod: Subject) => Work | undefined;
    /** Its game is the one open (Install works on the open profile's game). */
    canInstall: boolean;
    /** Install: the profile asked, then the mods. */
    oninstall: () => void;
    /** A row's button: its archive installed, or its file got. */
    onget: (m: CollectionMember) => void;
    /** The revision the open profile has of it; null when it hasn't. */
    installed?: number | null;
    /** The revision on its way into the open profile, and what it still waits for. */
    progress?: InstalledCollection['installing'];
    /** Continue: gets what is still to come. */
    oncontinue?: () => void;
    /** Finish Without the Rest. */
    onfinish?: () => void;
    /** What the latest changes against that revision (null while read, or when it is the latest). */
    changes?: CollectionChanges | null;
    /** Update: the latest applied to the open profile. */
    onupdate?: () => void;
    /** The menu entries that show an installed mod (the open profile's, while it is the collection's game's). */
    showEntries?: (mod: string) => MenuEntry[];
    /** A mod opened: its page shows. */
    onopen: (m: CollectionMember) => void;
  } = $props();

  /** Why nothing of it can be installed now. */
  const OTHER_GAME = "Open its game's profile to install it";

  let tab = $state<'mods' | 'description'>('mods');
  let pictureFailed = $state(false);
  const shown = $derived(details ?? card);
  const picture = $derived(shown.adult && !adultPictures(adult) ? null : shown.picture);
  const pageUrl = $derived(
    nexusDomain ? `https://www.nexusmods.com/games/${nexusDomain}/collections/${card.slug}` : null,
  );
  const modUrl = (modId: number) => (nexusDomain ? `https://www.nexusmods.com/${nexusDomain}/mods/${modId}` : null);
  const optional = $derived(details?.members.filter((m) => m.optional).length ?? 0);

  /** The Mods tab's rows, one list as an extension pack's (extensionEditor.ts openExtensionPack): a click or Enter opens
   *  the mod's page. */
  let table = $state<HTMLElement>();
  const uid = $props.id();
  const list = new ListState({
    keys: () => details?.members.map((m) => String(m.fileId)) ?? [],
    labels: () => details?.members.map((m) => m.name) ?? [],
    page: () => Math.max(1, Math.floor((table?.closest('.collection-page')?.clientHeight ?? 240) / 24) - 1),
    place: () => `collection:${card.slug}`,
    reveal: (index) => table?.querySelectorAll('[data-file]')[index]?.scrollIntoView({ block: 'nearest' }),
    onopen: (key) => open(memberOf(key)),
  });
  const memberOf = (key?: string | null) => details?.members.find((m) => String(m.fileId) === key);
  /** The mod's page: beside this one, or on Nexus Mods while another game is open. */
  function open(m?: CollectionMember) {
    const url = m && modUrl(m.modId);
    if (m && canInstall) onopen(m);
    else if (url) onlink(url);
  }

  /** A mod's right-click menu: what its button does (or its row in the mod list, once installed), and its page. */
  function memberMenu(target: Element, keyboard: boolean): MenuEntry[] | null {
    const m = memberOf(
      keyboard && target === table ? list.focused : target.closest<HTMLElement>('[data-file]')?.dataset.file,
    );
    if (!m) return null;
    list.aim(String(m.fileId));
    const s = standing(m);
    const url = modUrl(m.modId);
    return [
      { label: 'Open', keybinding: 'Enter', disabled: !canInstall && !url, run: () => open(m) },
      'separator',
      ...(s.kind !== 'installed'
        ? [{ label: getButton(s), disabled: !canInstall, run: () => onget(m) }]
        : canInstall && showEntries
          ? showEntries(s.name)
          : [{ label: 'Show Mod', disabled: true, run: () => {} }]),
      'separator',
      { label: 'Open on Nexus Mods', disabled: !url, run: () => url && onlink(url) },
      { label: 'Copy Link', disabled: !url, run: () => url && void copyText(url) },
    ];
  }
  /** A mod's button text, for where it stands. */
  const getButton = (s: CollectionMemberState) =>
    s.kind === 'downloaded' ? 'Install' : s.kind === 'other' ? `${getLabel} This File` : getLabel;
  /** An update: the open profile has an earlier revision. */
  const behind = $derived(!progress && installed !== null && !!details && installed < details.revision);
</script>

<PageFind>
  <div class="mod-page collection-page" tabindex="-1" {@attach scrollbar({ smooth: 125 })} {@attach takesFocus()}>
    <header>
      {#if picture && !pictureFailed}
        <img class="picture" src={picture} alt="" {@attach fadeIn(picture)} onerror={() => (pictureFailed = true)} />
      {/if}
      <h1>{shown.name}</h1>
      <div class="subtitle">
        <span class="subtitle-entry">{shown.author}</span>
        <span class="subtitle-entry" {@attach hover({ text: 'Endorsements' })}>
          <span class="codicon codicon-thumbsup"></span>{shown.endorsements.toLocaleString()}
        </span>
        <span class="subtitle-entry" {@attach hover({ text: 'Downloads' })}>
          <span class="codicon codicon-cloud-download"></span>{shown.downloads.toLocaleString()}
        </span>
        {#if pageUrl}
          <button class="subtitle-entry link" onclick={() => pageUrl && onlink(pageUrl)}>
            Revision {shown.revision}
          </button>
        {/if}
      </div>
      {#if shown.summary}<div class="description">{shown.summary}</div>{/if}
      <div class="actions">
        {#if behind}
          <button
            class="label prominent"
            disabled={!changes}
            {@attach hover({ text: changes ? '' : 'Reading what the new revision changes...' })}
            onclick={onupdate}
          >
            Update to Revision {details?.revision}
          </button>
        {/if}
        {#if progress}
          <button class="label prominent" onclick={oncontinue}>Continue</button>
          <button
            class="label"
            {@attach hover({ text: `Leave out the ${plural(progress.waiting.length, 'mod')} still to come` })}
            onclick={onfinish}
          >
            Finish Without the Rest
          </button>
        {/if}
        <button
          class={['label', { prominent: !behind && !progress }]}
          disabled={!details || !canInstall}
          {@attach hover({ text: canInstall ? '' : OTHER_GAME })}
          onclick={oninstall}
        >
          Install
        </button>
      </div>
      <div class="status-line">
        {plural(shown.mods, 'mod')}{optional ? ` (${optional} optional)` : ''} · {bytes(shown.size)}{shown.adult
          ? ' · Adult content'
          : ''}{' '}{#if progress}
          · Revision {progress.revision}: {progress.mods - progress.waiting.length} of {plural(progress.mods, 'mod')} in this
          profile{:else if installed !== null}
          · Revision {installed} in this profile{#if behind && changes}: {[
              changes.added.size && `${changes.added.size} added`,
              changes.changed.size && `${changes.changed.size} changed`,
              changes.removed.length && `${changes.removed.length} removed`,
            ]
              .filter(Boolean)
              .join(', ') || 'the same mods'}{/if}{/if}
      </div>
    </header>
    <PageTabs
      tabs={[
        ['mods', 'Mods'],
        ['description', 'Description'],
      ]}
      bind:value={tab}
      label={'Collection page'}
    />
    <div class="content">
      {#if details === null}
        <p class="view-message">Nexus Mods has no such collection any more.</p>
      {:else if details === undefined}
        <LoadState of={read} what="the collection" />
      {:else if tab === 'description'}
        {#if details.installation}
          <h2>Installation</h2>
          <p class="installation">{details.installation}</p>
        {/if}
        <Description source={markdownToBBCode(details.description)} {onlink} />
      {:else}
        <div
          class={['members list-rows', { 'element-focused': list.focused !== null }]}
          role="grid"
          aria-label="Mods"
          aria-activedescendant={memberOf(list.focused) ? `${uid}-${list.focused}` : undefined}
          tabindex="0"
          bind:this={table}
          onfocus={() => {
            if (list.focused === null && details?.members[0]) list.focus(String(details.members[0].fileId));
          }}
          onkeydown={(e) => e.target === table && list.keydown(e)}
          {@attach keepsFocus()}
          {@attach contextmenu(memberMenu)}
        >
          <div class="member head" role="row">
            <span role="columnheader">Mod</span><span role="columnheader">Author</span><span role="columnheader">
              Version
            </span><span role="columnheader">Size</span><span role="columnheader">State</span>
          </div>
          {#each details.members as m (m.fileId)}
            {const s = $derived(standing(m))}
            {const key = $derived(String(m.fileId))}
            <!-- svelte-ignore a11y_click_events_have_key_events (the table takes the keys) -->
            <div
              id="{uid}-{key}"
              class={['member list-row', { selected: list.selection.has(key), focused: key === list.focused }]}
              role="row"
              aria-selected={list.selection.has(key)}
              tabindex="-1"
              data-file={m.fileId}
              onclick={(e) => {
                if ((e.target as Element).closest('button')) list.aim(key);
                else if (list.click(e, key)) open(m);
              }}
            >
              <span role="cell" class="name">
                <span {@attach hover({ text: m.fileName })}>{m.name}</span>
                {#if m.optional}<span class="tag">Optional</span>{/if}
                {#if changes?.added.has(m.fileId)}<span class="tag">New</span>{/if}
                {#if changes?.changed.has(m.fileId)}<span
                    class="tag"
                    {@attach hover({ text: `Was ${changes.changed.get(m.fileId)?.version || 'another file'}` })}
                  >
                    Changed
                  </span>{/if}
              </span>
              <span role="cell">{m.author}</span>
              <span role="cell">{m.version}</span>
              <span role="cell">{bytes(m.size)}</span>
              <span role="cell" class="state">
                {#if s.kind === 'installed'}
                  <span class="installed" {@attach hover({ text: s.name })}>Installed</span>
                {:else}
                  <span
                    {@attach hover({
                      text: !canInstall
                        ? OTHER_GAME
                        : s.kind === 'other'
                          ? `Another file of it is installed: ${s.name}`
                          : '',
                    })}
                  >
                    <WorkButton
                      work={doing({ modId: m.modId, fileId: m.fileId })}
                      class="extension-action"
                      disabled={!canInstall}
                      onclick={() => onget(m)}
                    >
                      {getButton(s)}
                    </WorkButton>
                  </span>
                {/if}
              </span>
            </div>
          {/each}
          {#each changes?.removed ?? [] as m (m.fileId)}
            <div class="member removed" role="row">
              <span role="cell" class="name">{m.name}<span class="tag">Removed</span></span>
              <span role="cell">{m.author}</span>
              <span role="cell">{m.version}</span>
              <span role="cell">{bytes(m.size)}</span>
              <span role="cell"></span>
            </div>
          {/each}
        </div>
      {/if}
    </div>
  </div>
</PageFind>

<style>
  .collection-page {
    height: 100%;
    overflow: hidden auto;
    user-select: text;
  }
  header {
    padding: 20px 20px 12px;
    font-size: 14px;
  }
  .picture {
    display: block;
    width: 100%;
    max-width: 480px;
    aspect-ratio: 16 / 9;
    object-fit: cover;
    border-radius: 2px;
    margin-bottom: 12px;
  }
  .description {
    margin-top: 10px;
    line-height: 18.2px;
  }
  .status-line {
    margin-top: 8px;
    font-size: 13px;
    color: var(--fg-description);
  }
  .content {
    padding: 12px 20px;
  }
  h2 {
    margin: 0 0 6px;
    font-size: 1.2em;
    font-weight: 600;
  }
  .installation {
    margin: 0 0 16px;
    white-space: pre-wrap;
  }
  /* The mods: a table as the settings' and keybindings' (24 px rows, the header dimmed). */
  .members {
    display: grid;
    grid-template-columns: minmax(0, 3fr) minmax(0, 2fr) minmax(0, 1fr) auto auto;
  }
  .member {
    display: grid;
    grid-template-columns: subgrid;
    grid-column: 1 / -1;
    border-radius: var(--radius-s);
    user-select: none;
  }
  .member > span {
    padding: 0 8px;
    line-height: 24px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .member.head > span {
    font-weight: 600;
    color: var(--fg-description);
  }
  .member > span:nth-child(4) {
    text-align: right;
  }
  .installed {
    color: var(--fg-description);
  }
  .removed > span {
    color: var(--fg-description);
    text-decoration: line-through;
  }
  /* (inline-block: a removed row's line-through stops at it) */
  .tag {
    display: inline-block;
    margin-left: 6px;
    padding: 0 4px;
    font-size: 11px;
    line-height: 16px;
    border-radius: var(--radius-s);
    background: var(--badge-bg);
    color: var(--badge-fg);
  }
</style>
