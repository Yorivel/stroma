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
  import Dialog from '$lib/components/Dialog.svelte';
  import type { FomodAnswer, FomodQuestion, FomodState } from '$lib/types';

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
  let now = $state<FomodState>({ steps: [], answers: [] });
  let given = $state<FomodAnswer[]>([]);
  let at = $state(0);
  let pointed = $state<string | null>(null);
  $effect.pre(() => {
    now = { steps: question.steps, answers: question.answers };
    given = question.answers;
  });
  const step = $derived(now.steps[Math.min(at, now.steps.length - 1)]);
  const last = $derived(at >= now.steps.length - 1);
  const chosenIn = (stepName: string, group: string) =>
    now.answers.find((a) => a.step === stepName && a.group === group)?.chosen ?? [];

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
    const was = chosenIn(step.name, group.name);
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
    const next = await evaluate(given);
    if (next) {
      now = next;
      given = merge(given, next.answers);
    }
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
    const at =
      options.find((o) => o.name === pointed && o.image) ??
      options.find((o) => o.image && chosenIn(step.name, o.group).includes(o.name));
    return at ? { name: at.name, image: at.image } : null;
  });
  $effect(() => {
    load(question.image);
    load(shown?.image);
  });
  let iconShown = $state(false);
</script>

<Dialog
  {title}
  width={780}
  buttons={[
    { label: 'Back', secondary: true, disabled: at === 0, run: () => (at = Math.max(0, at - 1)) },
    { label: last ? 'Install' : 'Next', primary: true, run: () => (last ? onanswer(now.answers) : (at += 1)) },
  ]}
  oncancel={() => onanswer(null)}
>
  {#snippet icon()}
    <div class="picture">
      <span class="codicon codicon-package"></span>
      {#if question.image && pictures[question.image]}
        <img src={pictures[question.image]} alt="" class:shown={iconShown} onload={() => (iconShown = true)} />
      {/if}
    </div>
  {/snippet}
  <div class="dialog-message-detail">
    <div class="meta">
      {#if author}<span>{author}</span>{/if}
      {#if version}<span class="version">v{version}</span>{/if}
      {#if question.name && question.name !== title}<span>{question.name}</span>{/if}
    </div>
  </div>
  {#if step}
    <div class="step">
      <div class="choices">
        <h3>{step.name}</h3>
        {#each step.groups as group (group.name)}
          <h2>{group.name} <span class="kind">({HINTS[group.kind]})</span></h2>
          {#each group.options as option (option.name)}
            {@const radio = group.kind === 'exactlyOne' || group.kind === 'atMostOne'}
            {@const checked = chosenIn(step.name, group.name).includes(option.name)}
            {@const locked = option.kind === 'required' || option.kind === 'notUsable' || group.kind === 'all'}
            <button
              class="choice"
              class:locked
              class:unusable={option.kind === 'notUsable'}
              role={radio ? 'radio' : 'checkbox'}
              aria-checked={checked}
              aria-disabled={locked}
              onclick={() => void toggle(group, option.name)}
              onpointerenter={() => (pointed = option.name)}
              onpointerleave={() => (pointed = null)}
            >
              <span class="monaco-checkbox" class:radio class:checked class:locked>
                {#if checked && !radio}<span class="codicon codicon-check"></span>{/if}
              </span>
              <span class="choice-title"
                >{option.name}{#if option.kind === 'required'}<span class="required">always on</span
                  >{:else if option.kind === 'recommended'}<span class="tag">Recommended</span
                  >{:else if option.kind === 'notUsable'}<span class="required">not usable here</span
                  >{:else if option.kind === 'couldBeUsable'}<span class="required">may not work here</span>{/if}</span
              >
              {#if option.description}<span class="choice-description">{option.description}</span>{/if}
            </button>
          {/each}
        {/each}
      </div>
      <div class="shown">
        {#if shown?.image && pictures[shown.image]}
          <img src={pictures[shown.image]} alt="" />
          <div class="caption">{shown.name}</div>
        {/if}
      </div>
    </div>
    <div class="count">Step {Math.min(at, now.steps.length - 1) + 1} of {now.steps.length}</div>
  {/if}
</Dialog>

<style>
  /* The icon's place holds the installer's picture (16:9; a placeholder until there is one), as the install dialog's. */
  .picture {
    position: relative;
    flex: 0 0 128px;
    height: 72px;
    display: grid;
    place-items: center;
    overflow: hidden;
    border-radius: var(--radius-s);
    background: var(--checkbox-bg);
    color: var(--fg-description);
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
  /* The step: its options (scrolling when they are many) and the picture beside them. */
  .step {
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
