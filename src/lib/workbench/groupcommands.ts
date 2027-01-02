/*
 * The commands of the editor's groups (#165) with VS Code's names and keys (workbench/browser/parts/editor/editorActions.ts
 * and editorCommands.ts), and the menu entries that lead to them: a tab's, the strip's, the "..." button's, the View
 * menu's Editor Layout. Split in Group and windows of their own are left out.
 */
import { menuEntry, type Command } from '#lib/commands.ts';
import type { Binding } from '#lib/keybindings.ts';
import type { Arrangement, Side } from '#lib/grouplayout.ts';
import type { MenuEntry } from '#lib/types.ts';
import type { EditorGroup, EditorGroups } from './editorgroups.svelte.ts';

export interface GroupHost {
  readonly groups: EditorGroups;
  /** Closes groups with their tabs (the only one is left empty), asking for what isn't saved; `saved`: only the tabs
   *  without changes. */
  closeGroups(groups: EditorGroup[], saved?: boolean): void;
  /** The group gone to has the keyboard. */
  focus(): void;
}

const SIDES: [Side, string][] = [
  ['left', 'Left'],
  ['right', 'Right'],
  ['up', 'Up'],
  ['down', 'Down'],
];
const ABOVE: Record<Side, string> = { left: 'Left', right: 'Right', up: 'Above', down: 'Below' };
const arrows = { left: 'Left', right: 'Right', up: 'Up', down: 'Down' };
const LAYOUTS: [Arrangement, string, string][] = [
  ['single', 'Single Column Editor Layout', 'Single'],
  ['columns2', 'Two Columns Editor Layout', 'Two Columns'],
  ['columns3', 'Three Columns Editor Layout', 'Three Columns'],
  ['rows2', 'Two Rows Editor Layout', 'Two Rows'],
  ['rows3', 'Three Rows Editor Layout', 'Three Rows'],
  ['grid', 'Grid Editor Layout (2x2)', 'Grid (2x2)'],
  ['rows2Right', 'Two Rows Right Editor Layout', 'Two Rows Right'],
  ['columns2Bottom', 'Two Columns Bottom Editor Layout', 'Two Columns Bottom'],
];
const NTH = ['First', 'Second', 'Third', 'Fourth', 'Fifth', 'Sixth', 'Seventh', 'Eighth'];

export function groupCommands({ groups, closeGroups, focus }: GroupHost): Command[] {
  const several = () => groups.several;
  const hasTab = () => !!groups.active.shown;
  /** What changes the groups, and then the keyboard is in the active one. */
  const go = (does: () => void) => () => {
    does();
    focus();
  };
  const goTo = (group: () => EditorGroup | undefined) => go(() => ((g) => g && groups.activate(g))(group()));
  /** The tab shown goes to a group; `missing`: the side a new one is made at when there is none. */
  const moveTo = (to: () => EditorGroup | undefined, missing?: Side) =>
    go(() => {
      const { active } = groups;
      // (a group's only tab to a new group beside it would change nothing but the group)
      const group = to() ?? (missing && groups.add(missing));
      if (group && group !== active) groups.put(active.shown, active, group);
    });
  return [
    {
      id: 'split-editor', // (workbench.action.splitEditor)
      label: 'View: Split Editor',
      keys: ['Ctrl+\\'],
      run: go(() => groups.split('right')),
    },
    {
      id: 'split-editor-orthogonal',
      label: 'View: Split Editor Orthogonal',
      keys: ['Ctrl+K Ctrl+\\'],
      run: go(() => groups.split('down')),
    },
    ...SIDES.map(([side, name]) => ({
      id: `split-editor-${side}`,
      label: `View: Split Editor ${name}`,
      menuLabel: `Split ${name}`,
      run: go(() => groups.split(side)),
    })),
    {
      id: 'join-two-groups',
      label: 'View: Join Editor Group with Next Group',
      enabled: several,
      // (joinTwoGroups: the one at the right, else below, left, above)
      run: go(() => {
        const next = (['right', 'down', 'left', 'up'] as const).map((side) => groups.beside(side)).find((g) => g);
        if (next) groups.join(groups.active, next);
      }),
    },
    {
      id: 'join-all-groups',
      label: 'View: Join All Editor Groups',
      enabled: several,
      run: go(() => groups.joinAll()),
    },
    // --- Where the keyboard goes
    ...SIDES.map(([side]) => ({
      id: `focus-group-${side}`, // (workbench.action.focusLeftGroup ...)
      label: `View: Focus ${ABOVE[side]} Editor Group`,
      keys: [`Ctrl+K Ctrl+${arrows[side]}`],
      enabled: several,
      run: goTo(() => groups.beside(side)),
    })),
    ...NTH.map((name, i) => ({
      id: `focus-group-${i + 1}`, // (workbench.action.focusFirstEditorGroup ...)
      label: `View: Focus ${name} Editor Group`,
      keys: [`Ctrl+${i + 1}`],
      hidden: i > 0,
      run: go(() => groups.goTo(i)),
    })),
    {
      id: 'focus-group-last',
      label: 'View: Focus Last Editor Group',
      enabled: several,
      run: goTo(() => groups.all.at(-1)),
    },
    {
      id: 'focus-group-next',
      label: 'View: Focus Next Editor Group',
      enabled: several,
      run: goTo(() => groups.next(1)),
    },
    {
      id: 'focus-group-previous',
      label: 'View: Focus Previous Editor Group',
      enabled: several,
      run: goTo(() => groups.next(-1)),
    },
    // --- The tab shown goes to another group
    {
      id: 'move-editor-next-group',
      label: 'View: Move Editor into Next Group',
      keys: ['Ctrl+Alt+Right'],
      enabled: hasTab,
      run: moveTo(() => groups.next(1, false), 'right'),
    },
    {
      id: 'move-editor-previous-group',
      label: 'View: Move Editor into Previous Group',
      keys: ['Ctrl+Alt+Left'],
      enabled: hasTab,
      run: moveTo(() => groups.next(-1, false), 'left'),
    },
    {
      id: 'move-editor-first-group',
      label: 'View: Move Editor into First Group',
      keys: ['Shift+Alt+1'],
      enabled: () => hasTab() && several(),
      run: moveTo(() => groups.all[0]),
    },
    {
      id: 'move-editor-last-group',
      label: 'View: Move Editor into Last Group',
      keys: ['Shift+Alt+9'],
      enabled: () => hasTab() && several(),
      run: moveTo(() => groups.all.at(-1)),
    },
    ...SIDES.map(([side]) => ({
      id: `move-editor-group-${side}`,
      label: `View: Move Editor into ${ABOVE[side]} Group`,
      enabled: hasTab,
      run: moveTo(() => groups.beside(side), side),
    })),
    // --- The group itself
    ...SIDES.map(([side, name]) => ({
      id: `move-group-${side}`,
      label: `View: Move Editor Group ${name}`,
      keys: [`Ctrl+K ${arrows[side]}`],
      enabled: several,
      run: go(() => groups.move(side)),
    })),
    ...SIDES.map(([side, name]) => ({
      id: `duplicate-group-${side}`,
      label: `View: Duplicate Editor Group ${name}`,
      run: go(() => groups.duplicate(side)),
    })),
    {
      id: 'maximize-group', // (workbench.action.toggleMaximizeEditorGroup)
      label: 'View: Toggle Maximize Editor Group',
      menuLabel: 'Maximize Group',
      keys: ['Ctrl+K Ctrl+M'],
      enabled: several,
      checked: () => !!groups.maximized,
      run: go(() => (groups.maximized = groups.maximized ? null : groups.active)),
    },
    {
      id: 'lock-group', // (workbench.action.toggleEditorGroupLock)
      label: 'View: Toggle Editor Group Lock',
      menuLabel: 'Lock Group',
      checked: () => groups.active.locked,
      run: () => (groups.active.locked = !groups.active.locked),
    },
    {
      id: 'even-groups', // (workbench.action.evenEditorWidths)
      label: 'View: Reset Editor Group Sizes',
      keys: ['Ctrl+K ='],
      enabled: several,
      run: () => groups.even(),
    },
    // --- Closing
    {
      id: 'close-group-editors', // (workbench.action.closeEditorsInGroup)
      label: 'View: Close All Editors in Group',
      menuLabel: 'Close All',
      keys: ['Ctrl+K W'],
      enabled: () => !!groups.active.tabs.length,
      run: () => closeGroups([groups.active]),
    },
    {
      id: 'close-saved-editors', // (workbench.action.closeUnmodifiedEditors)
      label: 'View: Close Saved Editors in Group',
      menuLabel: 'Close Saved',
      keys: ['Ctrl+K U'],
      enabled: () => groups.active.tabs.some((t) => !t.dirty),
      run: () => closeGroups([groups.active], true),
    },
    {
      id: 'close-group', // (workbench.action.closeGroup)
      label: 'View: Close Editor Group',
      enabled: several,
      run: () => closeGroups([groups.active]),
    },
    {
      id: 'close-other-groups', // (workbench.action.closeEditorsInOtherGroups)
      label: 'View: Close Editors in Other Groups',
      enabled: several,
      run: () => closeGroups(groups.others),
    },
    // --- Ready-made layouts
    ...LAYOUTS.map(([how, label, menuLabel]) => ({
      id: `editor-layout-${how.toLowerCase()}`,
      label: `View: ${label}`,
      menuLabel,
      run: go(() => groups.arrange(how)),
    })),
    {
      id: 'editor-layout-flip', // (workbench.action.toggleEditorGroupLayout)
      label: 'View: Toggle Vertical/Horizontal Editor Layout',
      menuLabel: 'Flip Layout',
      keys: ['Shift+Alt+0'],
      enabled: several,
      run: go(() => groups.turn()),
    },
  ];
}

/** View > Editor Layout, as command ids ('-': a line). */
export const LAYOUT_MENU = [
  ...['up', 'down', 'left', 'right'].map((side) => `split-editor-${side}`),
  '-',
  ...LAYOUTS.map(([how]) => `editor-layout-${how.toLowerCase()}`),
  '-',
  'editor-layout-flip',
];

/** The split entries of a tab's menu, or of the strip's own (`tab`: null). They act on `group`. */
export function splitEntries(
  { groups, focus }: Pick<GroupHost, 'groups' | 'focus'>,
  group: EditorGroup,
  tab: string | null,
  key: string | undefined,
): MenuEntry[] {
  const split = (side: Side, name: string): MenuEntry => ({
    label: `Split ${name}`,
    keybinding: side === 'right' ? key : undefined,
    run: () => {
      groups.split(side, { of: group, tab: tab ?? undefined });
      focus();
    },
  });
  const order = (['up', 'down', 'left', 'right'] as const).map((side) => SIDES.find(([s]) => s === side)!);
  if (!tab) return order.map(([side, name]) => split(side, name));
  const moves = order.map(([side]) => ({
    label: `Move ${ABOVE[side]}`,
    run: () => {
      // (the group's only tab has nowhere to move from: VS Code's makes a group beside it and closes this one)
      groups.split(side, { of: group, tab, move: true });
      focus();
    },
  }));
  return [
    split('right', 'Right'),
    {
      label: 'Split & Move',
      run: () => {},
      submenu: [...order.map(([side, name]) => split(side, name)), 'separator', ...moves],
    },
  ];
}

/** The "..." button's menu (MenuId.EditorTitle). */
export function groupMenu(command: (id: string) => Command, bindings: Binding[]): MenuEntry[] {
  const entry = (id: string) => menuEntry(command(id), bindings);
  return [
    entry('show-opened-editors'),
    'separator',
    entry('close-group-editors'),
    entry('close-saved-editors'),
    'separator',
    entry('maximize-group'),
    entry('lock-group'),
  ];
}
