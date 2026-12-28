<script lang="ts">
  /*
   * A FOMOD installer's questions (#61, the approved preview A): VS Code's custom dialog (Dialog.svelte), one step at a
   * time with Back and Next, Install on the last. The icon's place holds the installer's picture of the mod (128 x 72,
   * as the install dialog's); beside the options, the picture of the option under the pointer, else of the one chosen
   * in the step, with its name. The rows are the install dialog's (app.css `.choices`): radios for a group that takes
   * one, checkboxes otherwise; a required option is locked on, one that isn't usable can't be chosen.
   *
   * Each change asks the core again (`evaluate`): it keeps the answers as they hold (a group that needs one has one)
   * and shows the steps the answers' flags call for, so the step count can change while answering. Answers of a step
   * that is hidden again are kept here, for when it shows again.
   */
  import { choiceKeys } from '#lib/keys.ts';
  import { scrollbar } from '#lib/scrollbar.ts';
  import { confirm } from '#lib/tauri.ts';
  import { tick } from 'svelte';
  import Dialog from '#lib/components/Dialog.svelte';
  import PackageMeta from '#lib/components/PackageMeta.svelte';
  import PackagePicture from '#lib/components/PackagePicture.svelte';
  import type { FomodAnswer, FomodQuestion, FomodState } from '#lib/types.ts';

  let {
    title,
    author = null,
    version = null,
    question,
    evaluate,
    picture,
    onanswer,
  }: {
    title: string;
    author?: string | null;
    version?: string | null;
    question: FomodQuestion;
    /** The installer for these answers (the core's `fomod_state`); null: it failed. */
    evaluate: (answers: FomodAnswer[]) => Promise<FomodState | null>;
    /** A picture of the archive's, as an address the page can show; null: it can't be read. */
    picture: (path: string) => Promise<string | null>;
    /** The answers (Install), or null (Cancel, Escape, the close button). */
    onanswer: (answers: FomodAnswer[] | null) => void;
  } = $props();

  // (the installer as it is now, and every answer given, those of hidden steps too)
  let now = $state<FomodState>({ steps: [], answers: [], nothing: false });
  let given = $state<FomodAnswer[]>([]);
  let at = $state(0);
  let choices = $state<HTMLElement>();
  /** Another step starts at its top, on what is chosen in its first group. */
  function goTo(next: number) {
    at = next;
    void tick().then(() => {
      choices?.scrollTo(0, 0);
      const usable = [...(choices?.querySelectorAll<HTMLElement>('.choice:not([aria-disabled="true"])') ?? [])];
      const group = usable[0]?.parentElement;
      (usable.find((c) => c.parentElement === group && c.ariaChecked === 'true') ?? usable[0])?.focus();
    });
  }
  /** The option under the pointer, and the one with the focus: its picture shows. */
  let pointed = $state<string | null>(null);
  let focused = $state<string | null>(null);
  const optionKey = (group: string, name: string) => `${group}\u0000${name}`;
  $effect.pre(() => {
    now = { steps: question.steps, answers: question.answers, nothing: question.nothing };
    given = question.answers;
  });
  const step = $derived(now.steps[Math.min(at, now.steps.length - 1)]);
  const last = $derived(at >= now.steps.length - 1);
  /** The choices install no file (patches for other mods, none of them picked). */
  const nothing = $derived(last && now.nothing);
  const chosenIn = (stepName: string, group: string, answers = now.answers) =>
    answers.find((a) => a.step === stepName && a.group === group)?.chosen ?? [];

  const HINTS = {
    exactlyOne: 'pick one',
    atMostOne: 'pick one or none',
    atLeastOne: 'pick at least one',
    all: 'all are installed',
    any: 'pick any',
  };

  async function toggle(group: FomodState['steps'][number]['groups'][number], option: string) {
    const kind = group.options.find((o) => o.name === option)?.kind;
    if (!step || kind === 'required' || kind === 'notUsable' || group.kind === 'all') return;
    touched = true;
    // (what was ticked last, not what the core has answered to yet: two quick ticks both count)
    const was = chosenIn(step.name, group.name, given);
    const on = was.includes(option);
    const chosen =
      group.kind === 'exactlyOne'
        ? [option]
        : group.kind === 'atMostOne'
          ? on
            ? []
            : [option]
          : on
            ? was.filter((c) => c !== option)
            : [...was, option];
    given = merge(given, [{ step: step.name, group: group.name, chosen }]);
    const asked = given;
    const next = await evaluate(asked);
    // (an answer to a tick before the last is out of date)
    if (next && asked === given) {
      now = next;
      given = merge(given, next.answers);
    }
  }

  /** The user has chosen something. */
  let touched = false;
  /** Cancel, Escape: asked first once there are choices to lose. */
  async function cancel() {
    const sure =
      (at === 0 && !touched) ||
      (await confirm(
        `Are you sure you want to stop installing '${title}'?`,
        'Your choices so far are lost.',
        '&Stop Installing',
      ));
    if (sure) onanswer(null);
  }

  /** `base` with the answers of `over` in place of its own for the same groups. */
  function merge(base: FomodAnswer[], over: FomodAnswer[]): FomodAnswer[] {
    const key = (a: FomodAnswer) => `${a.step}\u0000${a.group}`;
    const all = new Map(base.map((a) => [key(a), a]));
    for (const a of over) all.set(key(a), a);
    return [...all.values()];
  }

  // (pictures, read once each)
  let pictures = $state<Record<string, string | null>>({});
  function load(path: string | null | undefined) {
    if (!path || path in pictures) return;
    pictures[path] = null;
    void picture(path).then((url) => (pictures[path] = url));
  }
  const shown = $derived.by(() => {
    if (!step) return null;
    const options = step.groups.flatMap((g) => g.options.map((o) => ({ ...o, group: g.name })));
    const keyed = (key: string | null) => options.find((o) => o.image && optionKey(o.group, o.name) === key);
    const at =
      keyed(pointed) ?? keyed(focused) ?? options.find((o) => o.image && chosenIn(step.name, o.group).includes(o.name));
    return at ? { name: at.name, image: at.image } : null;
  });
  $effect(() => {
    load(question.image);
    load(shown?.image);
  });
</script>

<Dialog
  {title}
  width={780}
  buttons={[
    { label: 'Back', secondary: true, disabled: at === 0, run: () => goTo(Math.max(0, at - 1)) },
    {
      label: last ? 'Install' : 'Next',
      primary: true,
      disabled: nothing,
      run: () => (last ? onanswer(now.answers) : goTo(at + 1)),
    },
  ]}
  oncancel={() => void cancel()}
>
  {#snippet icon()}
    <PackagePicture src={question.image ? pictures[question.image] : null} />
  {/snippet}
  <div class="dialog-message-detail">
    <PackageMeta {author} {version}>
      {#if question.name && question.name !== title}<span>{question.name}</span>{/if}
    </PackageMeta>
  </div>
  {#if step}
    <div class="step">
      <div class="choices" bind:this={choices} {@attach scrollbar()}>
        <h3>{step.name}</h3>
        {#each step.groups as group (group.name)}
          <h2>{group.name} <span class="kind">({HINTS[group.kind]})</span></h2>
          {const one = $derived(group.kind === 'exactlyOne' || group.kind === 'atMostOne')}
          {const chosen = $derived(chosenIn(step.name, group.name))}
          <!-- svelte-ignore a11y_no_static_element_interactions (its buttons have the focus; the arrows go among them) -->
          <div
            role={one ? 'radiogroup' : 'group'}
            aria-label={group.name}
            onkeydown={(e) => choiceKeys(e, e.currentTarget, group.kind === 'exactlyOne')}
          >
            {#each group.options as option, i (option.name)}
              {const checked = $derived(chosen.includes(option.name))}
              {const locked = $derived(
                option.kind === 'required' || option.kind === 'notUsable' || group.kind === 'all',
              )}
              <button
                class={['choice', { locked, unusable: option.kind === 'notUsable' }]}
                role={one ? 'radio' : 'checkbox'}
                tabindex={!one || checked || (!chosen.length && i === 0) ? 0 : -1}
                aria-checked={checked}
                aria-disabled={locked}
                onclick={() => void toggle(group, option.name)}
                onpointerenter={() => (pointed = optionKey(group.name, option.name))}
                onpointerleave={() => (pointed = null)}
                onfocus={() => (focused = optionKey(group.name, option.name))}
                onblur={() => (focused = null)}
              >
                <span class={['monaco-checkbox', { radio: one, checked, locked }]}>
                  {#if checked && !one}<span class="codicon codicon-check"></span>{/if}
                </span>
                <span class="choice-title">
                  {option.name}{#if option.kind === 'required'}<span class="required">
                      always on
                    </span>{:else if option.kind === 'recommended'}<span class="tag">
                      Recommended
                    </span>{:else if option.kind === 'notUsable'}<span class="required">
                      not usable here
                    </span>{:else if option.kind === 'couldBeUsable'}<span class="required">
                      may not work here
                    </span>{/if}
                </span>
                {#if option.description}<span class="choice-description">{option.description}</span>{/if}
              </button>
            {/each}
          </div>
        {/each}
      </div>
      <div class="shown">
        {#if shown?.image && pictures[shown.image]}
          <img src={pictures[shown.image]} alt="" />
          <div class="caption">{shown.name}</div>
        {/if}
      </div>
    </div>
    <div class="count" role="status">
      Step {Math.min(at, now.steps.length - 1) + 1} of {now.steps.length}{#if nothing}. Nothing to install yet: choose
        what you want above{/if}
    </div>
  {/if}
</Dialog>

<style>
  /* The step: its options (scrolling when they are many) and the picture beside them. */
  .step {
    position: relative; /* (holds the scrollbar) */
    display: grid;
    grid-template-columns: minmax(0, 1fr) 240px;
    gap: 16px;
  }
  .choices {
    max-height: 52vh;
    overflow-y: auto;
  }
  h3 {
    margin: 0 0 4px;
    font-size: 13px;
    font-weight: 600;
  }
  .choices h2 {
    margin-top: 10px;
  }
  .kind {
    text-transform: none;
    font-weight: 400;
  }
  .tag {
    margin-left: 6px;
    padding: 0 5px;
    line-height: 18px;
    font-size: 11px;
    font-weight: 400;
    color: var(--badge-fg);
    background: var(--badge-bg);
    border-radius: 2px;
  }
  .unusable .choice-title,
  .unusable .choice-description {
    color: var(--fg-disabled);
  }
  .shown {
    padding-top: 15px;
  }
  .shown img {
    display: block;
    width: 100%;
    max-height: 40vh;
    object-fit: contain;
    border-radius: var(--radius-s);
  }
  .caption {
    margin-top: 6px;
    font-size: 12px;
    color: var(--fg-description);
  }
  .count {
    margin: 8px 8px 0;
    font-size: 12px;
    color: var(--fg-description);
  }
</style>
