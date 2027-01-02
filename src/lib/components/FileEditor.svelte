<script lang="ts">
  /*
   * A file in an editor tab (#78): Stroma's Settings.toml, Keybindings.toml, a game's Game.toml (VS Code's settings and
   * keybindings JSON files, opened in its own editor), or a file of the game's folder, read only. VS Code's editor
   * (editor/monaco.ts); Ctrl+S saves, the tab shows a dot while there are
   * changes, and closing it asks (Workbench).
   */
  import { onDestroy, onMount } from 'svelte';
  import type { editor } from 'monaco-editor/editor/editor.api.js';
  import { takesFocus } from '#lib/focus.ts';
  import { contextmenu } from '#lib/contextmenu.svelte.ts';
  import type { MenuEntry } from '#lib/types.ts';
  import type { FileText } from '#lib/workbench/filetext.svelte.ts';

  let {
    active,
    quiet = false,
    readOnly,
    note,
    text,
    onlink,
  }: {
    /** Its tab shows. */
    active: boolean;
    /** It shows without taking the focus. */
    quiet?: boolean;
    /** It can only be read (`note` says why). */
    readOnly: boolean;
    /** A line over the editor: what the file is, or why it can only be read. */
    note: string;
    /** What was typed, which other editors may show too. */
    text: FileText;
    onlink: (url: string) => void;
  } = $props();

  let lib: typeof import('#lib/editor/monaco.ts') | undefined;
  let box: HTMLDivElement;
  let ed = $state.raw<editor.IStandaloneCodeEditor>();
  /** The editor of both, for a file that is compared with another. */
  let diff: editor.IStandaloneDiffEditor | undefined;
  let dispose = () => {};
  let gone = false;

  onMount(async () => {
    [lib] = await Promise.all([import('#lib/editor/monaco.ts'), text.open()]);
    const { models } = text;
    if (gone || !models) return;
    if (models.other) {
      const made = lib.createDiff(box, onlink, note);
      ({ dispose, diff, editor: ed } = made);
      diff.setModel({ original: models.other, modified: models.own });
    } else {
      const { editor: made, dispose: end } = lib.createEditor(box, onlink, note);
      ed = made;
      // (the text stays: its tab may have gone to another group)
      dispose = () => {
        if (text.editor === made) [text.place, text.editor] = [made.saveViewState(), null];
        end();
      };
      made.setModel(models.own);
      made.restoreViewState(text.editor?.saveViewState() ?? text.place);
      text.editor = made;
      made.onDidFocusEditorWidget(() => (text.editor = made));
    }
    if (document.activeElement === box) ed.focus();
  });
  onDestroy(() => {
    gone = true;
    dispose();
  });

  $effect(() => ed?.updateOptions({ readOnly }));
  $effect(() => {
    if (active && !quiet) ed?.focus();
  });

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
      { label: 'Save', keybinding: 'Ctrl+S', disabled: !text.dirty || readOnly, run: () => void text.save() },
      { label: 'Revert File', disabled: !text.dirty, run: () => void text.revert() },
    ]);
  };

  function onkeydown(e: KeyboardEvent) {
    if (diff && e.key === 'F5' && e.altKey && !e.ctrlKey) {
      e.preventDefault();
      return diff.goToDiff(e.shiftKey ? 'previous' : 'next'); // (diffEditor.commands.ts)
    }
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions (the tab's shortcuts) -->
<div class="file-editor" hidden={!active} {onkeydown}>
  <p class="note"><span class="codicon codicon-info"></span>{note}</p>
  {#if text.failed}<p class="message">{text.failed}</p>{/if}
  <!-- svelte-ignore a11y_no_static_element_interactions (the focus it gets goes on to the editor) -->
  <div
    class="monaco-box"
    hidden={!!text.failed}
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
