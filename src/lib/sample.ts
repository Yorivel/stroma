import type { Instance, ModEntry, Note } from './types';

/** Stand-in data until the Rust core reads a real setup. */
function list(rows: [string, string, string, Note | null][]): ModEntry[] {
  const out: ModEntry[] = [];
  let priority = 1;
  for (const [name, version, category, note] of rows) {
    if (name.endsWith('_separator')) {
      out.push({
        name,
        label: name.replace(/_separator$/, ''),
        isSeparator: true,
        enabled: true,
        priority: null,
        version: '',
        category: '',
        note: null,
      });
    } else {
      out.push({
        name,
        label: name,
        isSeparator: false,
        enabled: name !== 'Splash Screen Swap',
        priority: priority++,
        version,
        category,
        note,
      });
    }
  }
  return out;
}

export const sampleInstance: Instance = {
  gameName: 'Crimson Desert',
  gameVersion: '2.05',
  activeProfile: 'Default',
  profiles: [
    { name: 'Default', enabledCount: 41 },
    { name: 'Testing', enabledCount: 12 },
    { name: 'Vanilla', enabledCount: 0 },
  ],
  categories: [
    { name: 'Core', count: 9 },
    { name: 'Characters', count: 8 },
    { name: 'Gameplay', count: 7 },
    { name: 'User Interface', count: 6 },
    { name: 'Weapons & Armor', count: 6 },
    { name: 'Visuals', count: 5 },
    { name: 'Audio', count: 2 },
  ],
  mods: list([
    ['Core_separator', '', '', null],
    ['Outfit Manager', '0.7.1', 'Core', null],
    ['Mouse and Window Fixes', '1.0.2', 'Core', null],
    ['Quick Save and Reload', '1.8.6', 'Core', null],
    ['Characters_separator', '', '', null],
    ['Barber Unlocked', '5.1.0', 'Characters', { kind: 'merged' }],
    ['NaiK Tattoo 2K (2.05 fix)', '2.5.0', 'Characters', { kind: 'merged' }],
    ['DamiElf - Body', '2.4.5', 'Characters', { kind: 'conflict', files: 2 }],
    ['User Interface_separator', '', '', null],
    ['Mouse Button Icons', '1.1.0', 'User Interface', null],
    ['Dark Mode Map (2.05 fix)', '2.04', 'User Interface', null],
    ['Splash Screen Swap', '1.1.0', 'User Interface', null],
    ['Weapons & Armor_separator', '', '', null],
    ['Weapon Walk + True Double-Jump', '0.7.8', 'Weapons & Armor', null],
    ['Visible Sheathed Gears', '1.0.0', 'Weapons & Armor', { kind: 'conflict', files: 2 }],
    ['Visuals_separator', '', '', null],
    ['Improved Hair Physics', '1.1.0', 'Visuals', { kind: 'update', version: '1.2.0' }],
    ['ReShade', '6.4.1', 'Visuals', null],
  ]),
};
