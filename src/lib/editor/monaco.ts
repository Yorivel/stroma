/**
 * The text editor: Monaco, the editor inside VS Code (MIT), with the parts a mod's text files need and the colours of
 * Stroma's themes. Large, so only ever loaded with `import()` as an editor opens (FileEditor.svelte).
 * Both make theirs here, with its right-click menu, so they work alike.
 */
import * as monaco from 'monaco-editor/editor/editor.api.js';
import 'monaco-editor/features/bracketMatching/register.js';
import 'monaco-editor/features/caretOperations/register.js';
import 'monaco-editor/features/clipboard/register.js';
import 'monaco-editor/features/comment/register.js';
import 'monaco-editor/features/cursorUndo/register.js';
import 'monaco-editor/features/diffEditor/register.js';
import 'monaco-editor/features/dnd/register.js';
import 'monaco-editor/features/find/register.js';
import 'monaco-editor/features/folding/register.js';
import 'monaco-editor/features/gotoLine/register.js';
import 'monaco-editor/features/hover/register.js';
import 'monaco-editor/features/indentation/register.js';
import 'monaco-editor/features/linesOperations/register.js';
import 'monaco-editor/features/links/register.js';
import 'monaco-editor/features/multicursor/register.js';
import 'monaco-editor/features/readOnlyMessage/register.js';
import 'monaco-editor/features/smartSelect/register.js';
import 'monaco-editor/features/stickyScroll/register.js';
import 'monaco-editor/features/unicodeHighlighter/register.js'; // (it starts the service that finds the links, too)
import 'monaco-editor/features/wordHighlighter/register.js';
import 'monaco-editor/features/wordOperations/register.js';
import 'monaco-editor/languages/definitions/bat/register.js';
import 'monaco-editor/languages/definitions/cpp/register.js';
import 'monaco-editor/languages/definitions/css/register.js';
import 'monaco-editor/languages/definitions/html/register.js';
import 'monaco-editor/languages/definitions/ini/register.js';
import 'monaco-editor/languages/definitions/javascript/register.js';
import 'monaco-editor/languages/definitions/lua/register.js';
import 'monaco-editor/languages/definitions/markdown/register.js';
import 'monaco-editor/languages/definitions/xml/register.js';
import 'monaco-editor/languages/definitions/yaml/register.js';
import { jsonDefaults } from 'monaco-editor/languages/features/json/register.js';
import EditorWorker from 'monaco-editor/editor/editor.worker.js?worker';
import JsonWorker from 'monaco-editor/language/json/json.worker.js?worker';
import { colorFrom, hexOf } from '#lib/colors.ts';
import { matcher, type Matcher } from '#lib/find.ts';
import type { MenuEntry } from '#lib/types.ts';
import { EDITOR_THEMES } from './themes.generated';

export { monaco };

self.MonacoEnvironment = { getWorker: (_, label) => (label === 'json' ? new JsonWorker() : new EditorWorker()) };
for (const [name, theme] of Object.entries(EDITOR_THEMES)) monaco.editor.defineTheme(name, theme);
// (what mods name settings files, shown as the kind they are written like)
monaco.languages.register({ id: 'ini', extensions: ['.cfg', '.conf', '.toml', '.reg', '.settings'] });
monaco.languages.register({ id: 'cpp', extensions: ['.fx', '.fxh', '.hlsl', '.glsl'] });

// (mods' JSON is often read by lenient readers: comments are fine in it, a comma too many may not be)
jsonDefaults.setDiagnosticsOptions({ validate: true, comments: 'ignore', trailingCommas: 'warning' });

/** Shows the editor in the theme of the page, also when that changes. Returns what stops it. */
function followTheme(): () => void {
  const show = () => {
    const { theme = 'dark-plus', ownTheme } = document.documentElement.dataset;
    if (!ownTheme) return monaco.editor.setTheme(theme);
    // (the user's own theme: the built-in one's letters on the pages' background)
    const page = document.querySelector('.editor');
    const style = page && getComputedStyle(page);
    const said = (value: string) => colorFrom(style?.getPropertyValue(`--${value}`) ?? '');
    const [background, text, selection] = [said('editor-bg'), said('editor-fg'), said('editor-selection')];
    const built = EDITOR_THEMES[theme];
    monaco.editor.defineTheme('own', {
      ...built,
      colors: {
        ...built.colors,
        ...(background && { 'editor.background': hexOf(background) }),
        ...(text && { 'editor.foreground': hexOf(text) }),
        ...(selection && { 'editor.selectionBackground': hexOf(selection) }),
      },
    });
    monaco.editor.setTheme('own');
  };
  show();
  const changes = new MutationObserver(show);
  changes.observe(document.documentElement, { attributeFilter: ['data-theme', 'data-own-theme'] });
  return () => changes.disconnect();
}

/** The part of Monaco's find state (findState.ts) that is used here; its own types leave contributions open. */
interface FindState {
  isRevealed: boolean;
  searchString: string;
  isRegex: boolean;
  wholeWord: boolean;
  matchCase: boolean;
  onFindReplaceStateChange(listener: () => void): monaco.IDisposable;
}

/** Tells what the editor's find box searches for, as it changes (closed: nothing). */
export function onFind(editor: monaco.editor.ICodeEditor, listener: (query: Matcher) => void) {
  const find = editor.getContribution('editor.contrib.findController') as unknown as { getState(): FindState };
  const state = find.getState();
  let last = '';
  state.onFindReplaceStateChange(() => {
    const { isRegex: regex, wholeWord, matchCase } = state;
    const text = state.isRevealed ? state.searchString : '';
    const now = JSON.stringify([text, regex, wholeWord, matchCase]);
    if (now === last) return; // (only its position moved)
    last = now;
    listener(matcher(text, { regex, wholeWord, matchCase }));
  });
}

/** What both editors are made with: as VS Code sets Monaco up for a file. `readOnlyMessage`: what typing into it while
 *  it can only be read says. */
const optionsFor = (readOnlyMessage: string) => ({
  automaticLayout: true,
  contextmenu: false, // (Stroma's own menu)
  fixedOverflowWidgets: true,
  fontFamily: getComputedStyle(document.documentElement).getPropertyValue('--font-editor'),
  fontSize: 14,
  minimap: { enabled: false },
  readOnlyMessage: { value: readOnlyMessage },
  unicodeHighlight: { ambiguousCharacters: false }, // (mods in other scripts)
  unusualLineTerminators: 'off' as const,
});

/** Follows the page's theme, hands links to `onlink`, and puts the cursor where a right-click is unless that is on
 *  selected text (contextmenu.ts). What undoes it. */
function settle(editors: monaco.editor.ICodeEditor[], onlink: (url: string) => void): () => void {
  const opener = monaco.editor.registerLinkOpener({
    open: (uri) => {
      onlink(uri.toString(true));
      return true;
    },
  });
  const theme = followTheme();
  for (const editor of editors)
    editor.onContextMenu(({ target }) => {
      editor.focus();
      const { position } = target;
      if (position && !editor.getSelections()?.some((s) => s.containsPosition(position))) editor.setPosition(position);
    });
  return () => {
    theme();
    opener.dispose();
  };
}

/** Stroma's editor in `box` ([`editorMenu`] is its right-click menu), and what disposes it. */
export function createEditor(
  box: HTMLElement,
  onlink: (url: string) => void,
  readOnlyMessage: string,
): { editor: monaco.editor.IStandaloneCodeEditor; dispose: () => void } {
  const editor = monaco.editor.create(box, { ...optionsFor(readOnlyMessage), model: null });
  const undo = settle([editor], onlink);
  return {
    editor,
    dispose: () => {
      undo();
      editor.dispose();
    },
  };
}

/** The diff editor in `box`, as VS Code's: the file compared with at the left, only to be read, the file at the right
 *  (`editor`); one below the other where there is no room (its `diffEditor.*` defaults). */
export function createDiff(
  box: HTMLElement,
  onlink: (url: string) => void,
  readOnlyMessage: string,
): { diff: monaco.editor.IStandaloneDiffEditor; editor: monaco.editor.IStandaloneCodeEditor; dispose: () => void } {
  const diff = monaco.editor.createDiffEditor(box, { ...optionsFor(readOnlyMessage), originalEditable: false });
  const editor = diff.getModifiedEditor();
  const undo = settle([diff.getOriginalEditor(), editor], onlink);
  return {
    diff,
    editor,
    dispose: () => {
      undo();
      diff.dispose();
    },
  };
}

/** The editor's right-click menu: VS Code's Cut, Copy, Paste, Find, Replace and Change All Occurrences (those that
 *  change the text off while it can only be read: `readOnly`), then `more` (Save, Revert File). */
export function editorMenu(editor: monaco.editor.ICodeEditor, readOnly: boolean, more: MenuEntry[]): MenuEntry[] {
  const command = (label: string, keybinding: string, id: string, changes = false): MenuEntry => ({
    label,
    keybinding,
    disabled: changes && readOnly,
    run: () => {
      editor.focus();
      editor.trigger('menu', id, null);
    },
  });
  return [
    command('Cut', 'Ctrl+X', 'editor.action.clipboardCutAction', true),
    command('Copy', 'Ctrl+C', 'editor.action.clipboardCopyAction'),
    command('Paste', 'Ctrl+V', 'editor.action.clipboardPasteAction', true),
    'separator',
    command('Find', 'Ctrl+F', 'actions.find'),
    command('Replace', 'Ctrl+H', 'editor.action.startFindReplaceAction', true),
    command('Change All Occurrences', 'Ctrl+F2', 'editor.action.changeAll', true),
    ...(more.length ? ['separator' as const, ...more] : []),
  ];
}
