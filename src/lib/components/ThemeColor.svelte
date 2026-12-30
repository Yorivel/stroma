<script lang="ts">
  /*
   * One colour on the Theme Designer's page (ThemeDesigner.svelte): its chip opens Windows' colour picker, the field beside
   * it takes a colour typed or pasted, and a set one has a button that lets it go again.
   */
  import { colorFrom, hexOf } from '#lib/colors.ts';
  import { hover } from '#lib/hover.ts';

  let {
    label,
    of,
    value,
    isSet,
    says,
    back,
    onpick,
    onfinish,
    onreset,
    onpoint,
  }: {
    label: string;
    /** The part it is in, for its accessible name. */
    of: string;
    /** The colour it has now. */
    value: string;
    /** The user set it (it doesn't follow another, and isn't the theme's it is based on). */
    isSet: boolean;
    /** What it follows ("Follows Background"). */
    says?: string;
    /** What its Reset does ("Back to Dark+'s"). */
    back: string;
    /** Changed, perhaps not for the last time yet (a drag through the picker). */
    onpick: (to: string) => void;
    onfinish: () => void;
    onreset: () => void;
    /** The pointer or the keyboard is on it, or left it. */
    onpoint: (on: boolean) => void;
  } = $props();

  const color = $derived(colorFrom(value) ?? { red: 0, green: 0, blue: 0, alpha: 0 });
  const hex = $derived(hexOf(color));
  /** What is typed in the field and isn't taken yet. */
  let typed = $state<string | null>(null);
  const read = (text: string) => colorFrom(text) ?? colorFrom(`#${text.trim()}`);
  const isWrong = $derived(typed !== null && !read(typed));
  let field = $state<HTMLInputElement>();

  function take() {
    const to = typed === null ? null : read(typed);
    typed = null;
    if (!to || hexOf(to) === hex) return;
    onpick(hexOf(to));
    onfinish();
  }
  function keydown(e: KeyboardEvent) {
    if (e.key === 'Enter') {
      if (isWrong) return;
      take();
    } else if (e.key === 'Escape' && typed !== null) typed = null;
    else return;
    e.preventDefault();
    e.stopPropagation();
  }
</script>

<div
  class={['theme-color', { row: says !== undefined }]}
  role="group"
  aria-label="{of}: {label}"
  onpointerenter={() => onpoint(true)}
  onpointerleave={() => onpoint(false)}
  onfocusin={(e) => e.target instanceof Element && e.target.matches(':focus-visible') && onpoint(true)}
  onfocusout={() => onpoint(false)}
>
  <label class="chip" style:--c={hex} {@attach hover({ text: 'Choose a Color' })}>
    <input
      type="color"
      aria-label={label}
      value={hexOf({ ...color, alpha: 1 })}
      oninput={(e) => onpick(e.currentTarget.value)}
      onchange={onfinish}
    />
  </label>
  <span class="label">{label}</span>
  {#if says !== undefined}<span class="says">{says}</span>{/if}
  <input
    class={['hex', { wrong: isWrong }]}
    aria-label="{label}, as #rrggbb"
    aria-invalid={isWrong}
    spellcheck="false"
    autocomplete="off"
    maxlength="40"
    bind:this={field}
    value={typed ?? hex}
    {@attach hover({ text: isWrong ? 'Not a color: type it as #rrggbb' : '' })}
    onfocus={() => field?.select()}
    oninput={(e) => (typed = e.currentTarget.value)}
    onblur={take}
    onkeydown={keydown}
  />
  <button
    class={['icon-button small codicon codicon-discard', { off: !isSet }]}
    disabled={!isSet}
    aria-label="Reset {label}"
    {@attach hover({ text: back })}
    onclick={onreset}
  ></button>
</div>

<style>
  .theme-color {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
  }
  .chip {
    position: relative;
    flex: none;
    width: 22px;
    height: 22px;
    border: 1px solid var(--checkbox-border);
    border-radius: var(--radius-s);
    /* (squares behind one that lets something through) */
    background:
      linear-gradient(var(--c), var(--c)),
      repeating-conic-gradient(#888 0 25%, #ccc 0 50%) 0 / 10px 10px;
  }
  .chip:focus-within {
    outline: 1px solid var(--focus);
    outline-offset: 1px;
  }
  .chip input {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
    opacity: 0;
    cursor: pointer;
  }
  .label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .hex {
    flex: none;
    width: 74px;
    height: 22px;
    padding: 0 6px;
    background: var(--input-bg);
    color: var(--fg);
    border: 1px solid var(--input-border);
    border-radius: var(--radius-s);
    font-size: 12px;
  }
  .hex.wrong {
    border-color: var(--validation-error-border);
    background: var(--validation-error-bg);
  }
  .off {
    visibility: hidden;
  }
  .row .label {
    flex: 1 1 240px; /* (its name before what it follows) */
  }
  .says {
    flex: 0 100 150px;
    overflow: hidden;
    color: var(--fg-description);
    font-size: 12px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
