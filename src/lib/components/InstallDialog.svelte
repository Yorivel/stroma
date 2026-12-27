<script lang="ts">
  /*
   * The install dialog (#5): a mod with parts (a DMM pack's modules, or variants) asks which to use before it goes in,
   * and its ⚙ in the mod list asks again (Save). VS Code's custom dialog (Dialog.svelte), the icon's place holding the
   * mod's picture, 128 x 72.
   *
   * The content is Stroma's own (the approved preview): author and version, a Nexus Mods line, the description, then
   * the parts as rows - checkboxes for modules (a required one locked on, one of a set at a time), radios for variants - and a count line.
   * Installing, the dialog opens at once and asks Nexus meanwhile (`nexus`: 'busy', then what was found or null): the
   * page's picture fades in (0.3 s) over the placeholder, and the line names the page, the file, its endorsements and
   * a newer version when there is one.
   */
  import { pictured } from '#lib/adult.ts';
  import { choiceKeys } from '#lib/keys.ts';
  import { partNote, ticked } from '#lib/modules.ts';
  import Dialog from '#lib/components/Dialog.svelte';
  import PackageMeta from '#lib/components/PackageMeta.svelte';
  import PackagePicture from '#lib/components/PackagePicture.svelte';
  import type { AdultContent, Choice, NexusFound, Part, PartsView } from '#lib/types.ts';

  let {
    title,
    author = null,
    version = null,
    description = null,
    parts,
    verb,
    nexus,
    adult,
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
    /** What the account shows of adult content. */
    adult: AdultContent;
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
  function toggle(part: Part) {
    if (variants) picked = part.folder;
    else on = ticked(parts.list, on, part);
  }
  const count = $derived(
    variants
      ? `Uses: ${picked}`
      : `${on.length} of ${parts.list.length} module${parts.list.length === 1 ? '' : 's'} on`,
  );
  const hint = $derived(
    variants
      ? `Only one can be used at a time. All ${parts.list.length} stay in the mod, so you can switch later without installing again.`
      : `All modules stay together in one mod. Tick what is on now; you can change it later from the mod list, per profile.${
          parts.list.some((part) => part['one-of']) ? ' Of those marked "one of", ticking one takes the other off.' : ''
        }`,
  );

  const found = $derived(nexus && nexus !== 'busy' ? pictured(nexus, adult) : null);
  const page = $derived(found?.gameDomain ? `https://www.nexusmods.com/${found.gameDomain}/mods/${found.modId}` : '');
  const newer = $derived(
    found?.latestVersion && found.fileVersion && found.latestVersion !== found.fileVersion ? found.latestVersion : null,
  );

  function answer(yes: boolean) {
    onanswer(yes ? (variants ? { variant: picked } : { modules: on }) : null);
  }
</script>

<!-- (plain words when it isn't known which game's page it is) -->
{#snippet toPage(name: string)}
  {#if page}<a href={page} onclick={(e) => (e.preventDefault(), onlink(page))}>{name}</a>{:else}{name}{/if}
{/snippet}

<Dialog {title} buttons={[{ label: verb, run: () => answer(true) }]} oncancel={() => answer(false)}>
  {#snippet icon()}
    <PackagePicture src={found?.thumbnailUrl} />
  {/snippet}
  <div class="dialog-message-detail">
    {#if author || version}
      <PackageMeta {author} {version} />
    {/if}
    {#if nexus !== undefined}
      <div class="nexus">
        {#if nexus === 'busy'}
          <span class="codicon codicon-loading codicon-modifier-spin"></span><span>Looking up on Nexus Mods...</span>
        {:else if found?.by === 'hash'}
          <span>
            From {@render toPage(found.modName ?? `mod ${found.modId}`)} on Nexus Mods
          </span>
          {#if found.fileVersion}<span>·</span><span>file {found.fileVersion} (id {found.fileId})</span>{/if}
          {#if found.endorsements !== null}<span>·</span><span>{found.endorsements} endorsements</span>{/if}
          {#if newer}<span class="newer">{newer} available</span>{/if}
        {:else if found}
          <span>
            {@render toPage(`Nexus Mods ${found.modId}`)}
            ({found.by === 'meta' ? "from the download's notes" : 'from the file name'}; no picture)
          </span>
        {:else}
          <span>Not found on Nexus Mods</span>
        {/if}
      </div>
    {/if}
    {#if description}<div class="description">{description}</div>{/if}
  </div>
  <div class="choices">
    <h2>{variants ? 'Variants' : 'Modules'}</h2>
    <div class="hint">{hint}</div>
    <!-- svelte-ignore a11y_no_static_element_interactions (its buttons have the focus; the arrows go among them) -->
    <div
      role={variants ? 'radiogroup' : 'group'}
      aria-label={variants ? 'Variants' : 'Modules'}
      onkeydown={(e) => choiceKeys(e, e.currentTarget, variants)}
    >
      {#each parts.list as part, i (part.folder)}
        {const checked = $derived(isOn(part.folder))}
        <button
          class={['choice', { locked: part.required }]}
          role={variants ? 'radio' : 'checkbox'}
          tabindex={!variants || checked || (i === 0 && !parts.list.some((p) => isOn(p.folder))) ? 0 : -1}
          aria-checked={checked}
          aria-disabled={part.required}
          onclick={() => toggle(part)}
        >
          <span class={['monaco-checkbox', { radio: variants, checked, locked: part.required }]}>
            {#if checked && !variants}<span class="codicon codicon-check"></span>{/if}
          </span>
          <span class="choice-title">
            {part.folder}{#if partNote(part)}<span class="required">{partNote(part)}</span>{/if}
          </span>
          {#if part.description}<span class="choice-description">{part.description}</span>{/if}
        </button>
      {/each}
    </div>
    <div class="count">{count}</div>
  </div>
</Dialog>

<style>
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
  .description {
    margin-top: 4px;
    white-space: pre-wrap;
  }
  .count {
    margin: 6px 8px 0;
    font-size: 12px;
    color: var(--fg-description);
  }
</style>
