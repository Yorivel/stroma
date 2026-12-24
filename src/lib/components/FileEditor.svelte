<script module lang="ts">
  /** Counts the files opened: two of one name (two mods' settings.ini) are two models to Monaco, which refuses a second
   *  one of the same address. */
  let opened = 0;
</script>

<script lang="ts">
  /*
   * A file in an editor tab (#78): Stroma's Settings.toml, Keybindings.toml, a game's Game.toml (VS Code's settings and
   * keybindings JSON files, opened in its own editor), or a file of the game's folder, read only. VS Code's editor
   * (editor/monaco.ts), as the mod window's Text Files has it; Ctrl+S saves, the tab shows a dot while there are
   * changes, and closing it asks (Workbench).
   */
  import { onDestroy, onMount } from 'svelte';
  import type { editor } from 'monaco-editor/editor/editor.api.js';
  import { takesFocus } from '#lib/focus.ts';
  import { contextmenu } from '#lib/contextmenu.svelte.ts';
  import type { MenuEntry, TextView } from '#lib/types.ts';

  let {
    name,
    active,
    quiet = false,
    readOnly,
    note,
    read,
    readOther,
    readAgain,
    write,
    onlink,
    dirty = $bindable(false),
  }: {
    /** Its file name (which language it is in). */
    name: string;
    /** Its tab shows. */
    active: boolean;
    /** It shows without taking the focus. */
    quiet?: boolean;
    /** It can only be read (`note` says why). */
    readOnly: boolean;
    /** A line over the editor: what the file is, or why it can only be read. */
    note: string;
    read: () => Promise<TextView>;
    /** Reads the file it is compared with, at its left. */
    readOther?: () => Promise<TextView>;
    /** Reads it once more, for Revert File; null: it couldn't be (the user knows why). */
    readAgain: () => Promise<TextView | null>;
    /** Saves it: its new stamp; null when it wasn't saved (the user knows why). */
    write: (text: string, view: TextView) => Promise<string | null>;
    onlink: (url: string) => void;
    /** It has changes that aren't saved. */
    dirty?: boolean;
  } = $props();

  let lib: typeof import('#lib/editor/monaco.ts') | undefined;
  let box: HTMLDivElement;
  let ed = $state.raw<editor.IStandaloneCodeEditor>();
  let model: editor.ITextModel | undefined;
  /** The file compared with, and the editor of both. */
  let other: editor.ITextModel | undefined;
  let diff: editor.IStandaloneDiffEditor | undefined;
  let view: TextView | undefined;
  let saved = 0;
  let failed = $state('');
  let dispose = () => {};
  let gone = false;

  onMount(async () => {
    let otherView: TextView | undefined;
    try {
      lib = await import('#lib/editor/monaco.ts');
      [view, otherView] = await Promise.all([read(), readOther?.()]);
    } catch (e) {
      failed = String(e);
      return;
    }
    if (gone) return;
    const { editor: monacoEditor, Uri } = lib.monaco;
    const modelOf = (text: string) =>
      monacoEditor.createModel(text, undefined, Uri.from({ scheme: 'stroma', path: `/${opened++}/${name}` }));
    model = modelOf(view.text);
    saved = model.getAlternativeVersionId();
    // (undoing back to what was saved makes it unchanged again)
    model.onDidChangeContent(() => (dirty = model!.getAlternativeVersionId() !== saved));
    if (otherView) {
      const made = lib.createDiff(box, onlink, note);
      ({ dispose, diff, editor: ed } = made);
      other = modelOf(otherView.text);
      diff.setModel({ original: other, modified: model });
    } else {
      ({ dispose, editor: ed } = lib.createEditor(box, onlink, note));
      ed.setModel(model);
    }
    if (document.activeElement === box) ed.focus();
  });
  onDestroy(() => {
    gone = true;
    dispose();
    model?.dispose();
    other?.dispose();
  });

  $effect(() => ed?.updateOptions({ readOnly }));
  $effect(() => {
    if (active && !quiet) ed?.focus();
  });

  /** Saves the changes; whether there are none left. */
  export async function save(): Promise<boolean> {
    if (!model || !view || !dirty || readOnly) return !dirty;
    const version = model.getAlternativeVersionId();
    const stamp = await write(model.getValue(), view);
    if (stamp === null) return false;
    view = { ...view, stamp };
    saved = version;
    dirty = model.getAlternativeVersionId() !== version;
    return true;
  }

  /** Reads the file again, what was typed given up (Revert File). */
  async function revert() {
    const fresh = await readAgain();
    if (!fresh || !model) return;
    view = fresh;
    model.setValue(fresh.text);
    saved = model.getAlternativeVersionId();
    dirty = false;
  }

  const menu = (target: Element): MenuEntry[] | null => {
    if (!ed || !lib) return null;
    const changes: MenuEntry[] = diff
      ? [
          { label: 'Next Change', keybinding: 'Alt+F5', run: () => diff?.goToDiff('next') },
          { label: 'Previous Change', keybinding: 'Shift+Alt+F5', run: () => diff?.goToDiff('previous') },
          'separator',
        ]
      : [];
    const original = diff?.getOriginalEditor();
    if (original?.getDomNode()?.contains(target)) return lib.editorMenu(original, true, changes.slice(0, -1));
    return lib.editorMenu(ed, readOnly, [
      ...changes,
      { label: 'Save', keybinding: 'Ctrl+S', disabled: !dirty || readOnly, run: () => void save() },
      { label: 'Revert File', disabled: !dirty, run: () => void revert() },
    ]);
  };

  function onkeydown(e: KeyboardEvent) {
    if (diff && e.key === 'F5' && e.altKey && !e.ctrlKey) {
      e.preventDefault();
      return diff.goToDiff(e.shiftKey ? 'previous' : 'next'); // (diffEditor.commands.ts)
    }
    if (e.defaultPrevented || !e.ctrlKey || e.altKey || e.shiftKey || e.key.toLowerCase() !== 's') return;
    e.preventDefault();
    void save();
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions (the tab's shortcuts) -->
<div class="file-editor" hidden={!active} {onkeydown}>
  <p class="note"><span class="codicon codicon-info"></span>{note}</p>
  {#if failed}<p class="message">{failed}</p>{/if}
  <!-- svelte-ignore a11y_no_static_element_interactions (the focus it gets goes on to the editor) -->
  <div
    class="monaco-box"
    hidden={!!failed}
    tabindex="-1"
    bind:this={box}
    onfocus={() => ed?.focus()}
    {@attach takesFocus()}
    {@attach contextmenu(menu)}
  ></div>
</div>

<style>
  .file-editor {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }
  .file-editor[hidden] {
    display: none;
  }
  /* (as the mod window's Text Files' note line) */
  .note {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0;
    padding: 3px 12px;
    color: var(--fg-description);
  }
  .message {
    margin: 0;
    padding: 5px 12px;
  }
  .monaco-box {
    flex: 1;
    min-height: 0;
  }
</style>
