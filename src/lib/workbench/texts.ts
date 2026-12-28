/*
 * Saving a text from Stroma's editors (the mod window's Text Files, the file tabs) and leaving one with changes: VS
 * Code's questions, asked alike by both. And the words of a deletion, the same in every question.
 */
import { choose, confirm } from '#lib/tauri.ts';

/** What sorts a mod's or a download's files (#55), in every menu. */
export const CHOOSE_PLACES = 'Choose Where Its Files Go...';

/** The button of every question before files go to the Recycle Bin (fileActions.ts); "Delete" is for what is gone for
 *  good. */
export const TO_BIN = '&Move to Recycle Bin';
/** Whether what the bin doesn't take is asked about once more (the setting `confirm-permanent-delete`). */
let asksForGood = true;
/** Follows that setting. */
export const askForGood = (on: boolean) => (asksForGood = on);
/** Its question's last sentence, for `count` things; `saves` are asked about once more whatever the setting is. */
export const fromBin = (count: number, saves = false) =>
  `You can restore ${count === 1 ? 'it' : 'them'} from the Recycle Bin.` + (saves ? '' : pastBin());
/** What happens to what the bin doesn't take, where nothing asks about it again. */
export const pastBin = () =>
  asksForGood ? '' : " What it doesn't take (it is turned off, or too small) is deleted for good.";

/** Saves with `save(stamp)` (the core's answer: the new stamp; null: the file changed on the disk since `stamp`, and
 *  wasn't saved); changed meanwhile, only if the user says to overwrite it. The new stamp; null: not saved. A failure
 *  is thrown. */
export async function saveText(
  name: string,
  stamp: string,
  save: (stamp: string | null) => Promise<string | null>,
): Promise<string | null> {
  const saved = await save(stamp);
  if (saved !== null) return saved;
  const sure = await confirm(
    `'${name}' has changed since you opened it. Do you want to overwrite it?`,
    'What changed in it meanwhile is lost then.',
    '&Overwrite',
    'warning',
    null,
  );
  return sure ? save(null) : null;
}

/** Texts with changes that aren't saved: their names, and saving them all (whether they are). */
export interface UnsavedTexts {
  names: string[];
  save: () => Promise<boolean>;
  /** Gives the changes up, for those kept beyond the window (mod lists); whether they are. */
  discard?: () => Promise<boolean>;
}

/** Several of them, for one question. */
export function joined(all: UnsavedTexts[]): UnsavedTexts {
  const each = async (work: (of: UnsavedTexts) => Promise<boolean> | undefined) => {
    for (const of of all) if ((await work(of)) === false) return false;
    return true;
  };
  return {
    names: all.flatMap((of) => of.names),
    save: () => each((of) => of.save()),
    discard: () => each((of) => of.discard?.()),
  };
}

/** Files with changes about to go (`names`): saved (`saveAll`, whether they all were) or given up, as the user says.
 *  Whether they can go. */
export async function leaveTexts({ names, save, discard }: UnsavedTexts): Promise<boolean> {
  if (!names.length) return true;
  const one = names.length === 1;
  const choice = await choose(
    one
      ? `Do you want to save the changes you made to ${names[0]}?`
      : `Do you want to save the changes to the following ${names.length} files?`,
    `${one ? '' : `${names.join('\n')}\n\n`}Your changes will be lost if you don't save them.`,
    [one ? '&Save' : '&Save All', "Do&n't Save"],
    'warning',
  );
  if (choice === null) return false;
  return choice === 0 ? save() : ((await discard?.()) ?? true);
}
