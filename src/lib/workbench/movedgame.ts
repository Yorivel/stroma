/**
 * The id of a tab after its game moved to another library, by the id alone: the tabs saved in State.toml, which aren't open yet.
 * Open ones are renamed by who has them (Workbench.svelte's `followGame`).
 */
export function movedTabId(tab: string, old: string, id: string): string {
  // (the ids' parts are apart by a : or a |, which no name in Windows has)
  return tab
    .split(/([:|])/)
    .map((part) => (part === old ? id : part))
    .join('');
}
