/**
 * The text editor: Monaco, the editor inside VS Code (MIT), with the parts a mod's text files need and the colours of
 * Stroma's themes. Large, so only ever loaded with `import()` as an editor opens (TextFiles.svelte).
 */
import * as monaco from 'monaco-editor/editor/editor.api.js';
import 'monaco-editor/features/bracketMatching/register.js';
import 'monaco-editor/features/caretOperations/register.js';
import 'monaco-editor/features/clipboard/register.js';
import 'monaco-editor/features/comment/register.js';
import 'monaco-editor/features/cursorUndo/register.js';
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
import { matcher, type Matcher } from '#lib/find.ts';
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
export function followTheme(): () => void {
  const show = () => monaco.editor.setTheme(document.documentElement.dataset.theme ?? 'dark-plus');
  show();
  const changes = new MutationObserver(show);
  changes.observe(document.documentElement, { attributeFilter: ['data-theme'] });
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
