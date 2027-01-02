/*
 * The text of a file that is open (#78): what was typed, with its undo steps, and whether it is saved. It belongs to the
 * file, not to an editor, as VS Code's text models do (textFileEditorModel.ts): the same file in two groups of tabs (#165) is
 * one text, and it stays when its tab goes to another group.
 */
import type { editor } from 'monaco-editor/editor/editor.api.js';
import type { TextView } from '#lib/types.ts';

export interface FileTextHost {
  /** Its file name (which language it is in). */
  readonly name: string;
  readonly readOnly: boolean;
  read(): Promise<TextView>;
  /** Reads the file it is compared with; undefined: none. */
  readOther(): Promise<TextView> | undefined;
  /** Reads it once more, for Revert File; null: it couldn't be (the user knows why). */
  readAgain(): Promise<TextView | null>;
  /** Saves it: its new stamp; null when it wasn't saved (the user knows why). */
  write(text: string, view: TextView): Promise<string | null>;
}

/** Counts the texts opened: two files of one name (two mods' settings.ini) are two models to Monaco, which refuses a
 *  second one of the same address. */
let opened = 0;

export class FileText {
  /** It has changes that aren't saved. */
  dirty = $state(false);
  /** Why it can't be read. */
  failed = $state('');
  /** The text, and the one it is compared with; null: it is still being read, or can't be. */
  models = $state.raw<{ own: editor.ITextModel; other?: editor.ITextModel } | null>(null);
  /** The editor the user was in last: where another one starts. */
  editor: editor.IStandaloneCodeEditor | null = null;
  /** Where the last one was left. */
  place: editor.ICodeEditorViewState | null = null;
  #host: FileTextHost;
  #view: TextView | undefined;
  #saved = 0;
  #reading: Promise<void> | undefined;
  #gone = false;

  constructor(host: FileTextHost) {
    this.#host = host;
  }

  /** Reads it when the first editor shows it. */
  open = () => (this.#reading ??= this.#read());

  async #read() {
    try {
      const { monaco } = await import('#lib/editor/monaco.ts');
      const [view, other] = await Promise.all([this.#host.read(), this.#host.readOther()]);
      if (this.#gone) return;
      const modelOf = (text: string) =>
        monaco.editor.createModel(
          text,
          undefined,
          monaco.Uri.from({ scheme: 'stroma', path: `/${opened++}/${this.#host.name}` }),
        );
      const own = modelOf(view.text);
      this.#view = view;
      this.#saved = own.getAlternativeVersionId();
      // (undoing back to what was saved makes it unchanged again)
      own.onDidChangeContent(() => (this.dirty = own.getAlternativeVersionId() !== this.#saved));
      this.models = { own, other: other && modelOf(other.text) };
    } catch (e) {
      this.failed = String(e);
    }
  }

  /** Saves the changes; whether there are none left. */
  async save(): Promise<boolean> {
    const own = this.models?.own;
    if (!own || !this.#view || !this.dirty || this.#host.readOnly) return !this.dirty;
    const version = own.getAlternativeVersionId();
    const stamp = await this.#host.write(own.getValue(), this.#view);
    if (stamp === null) return false;
    this.#view = { ...this.#view, stamp };
    this.#saved = version;
    // (closed meanwhile: its text is gone)
    this.dirty = !this.#gone && own.getAlternativeVersionId() !== version;
    return true;
  }

  /** Reads the file again, what was typed given up (Revert File). */
  async revert() {
    const fresh = await this.#host.readAgain();
    const own = this.models?.own;
    if (!fresh || !own || this.#gone) return;
    this.#view = fresh;
    own.setValue(fresh.text);
    this.#saved = own.getAlternativeVersionId();
    this.dirty = false;
  }

  /** Its last tab was closed. */
  dispose() {
    this.#gone = true;
    this.models?.own.dispose();
    this.models?.other?.dispose();
    this.models = null;
  }
}
