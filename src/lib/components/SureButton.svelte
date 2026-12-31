<script lang="ts">
  /*
   * A button for what isn't to happen by accident: the first press only asks, in the button itself (`sure` in place of
   * `label`), the second one does it. Escape, leaving the button, or anything it is about changing (`about`) takes
   * the question back. A double click and a held Enter are one press.
   */
  import type { ClassValue } from 'svelte/elements';

  let {
    label,
    sure,
    about,
    disabled = false,
    class: classes,
    onsure,
  }: {
    label: string;
    /** What the second press does, as a question: "Move 12 Files?". */
    sure: string;
    /** What the question is about: another value takes it back. */
    about?: unknown;
    disabled?: boolean;
    class?: ClassValue;
    onsure: () => void;
  } = $props();

  let asked = $state(false);
  $effect.pre(() => {
    void [about, disabled];
    asked = false;
  });

  function onclick(e: MouseEvent) {
    if (!asked) asked = true;
    // (a double click's second one)
    else if (e.detail < 2) {
      asked = false;
      onsure();
    }
  }
  function onkeydown(e: KeyboardEvent) {
    if (e.repeat && (e.key === 'Enter' || e.key === ' ')) e.preventDefault();
    if (e.key !== 'Escape' || !asked) return;
    e.preventDefault();
    e.stopPropagation(); // (the card stays)
    asked = false;
  }
  /** (another window in front isn't leaving it) */
  const onblur = () => document.hasFocus() && (asked = false);
</script>

<button class={classes} type="button" {disabled} {onclick} {onkeydown} {onblur}>{asked ? sure : label}</button>
<!-- (a focused button's new name isn't read out by itself) -->
<span class="told" aria-live="polite">{asked ? `${sure} Press again to confirm.` : ''}</span>

<style>
  .told {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
</style>
