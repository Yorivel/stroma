/*
 * What a Nexus Mods account can do in Stroma, Free or Premium (#46): the rows of the account card (AccountTiers.svelte).
 * Kept current (the user's standing rule, 12-15): every feature touching the Nexus account updates these rows in the
 * same change (tracked mods #47, Premium's update downloads and Auto Update: built). Only what Stroma does now is
 * listed. The speeds are Nexus's (help.nexusmods.com/article/96, read 2026-12-15).
 */

/** Each row: what a free account gets (null: Premium only) and what Premium gets. */
const ROWS: { free: string | null; premium: string }[] = [
  {
    free: 'Mod Manager Download links download into Stroma',
    premium: 'Mod Manager Download links download into Stroma',
  },
  {
    free: "Downloads with a newer version on Nexus Mods are marked, and Update opens the new file's page",
    premium:
      'Downloads with a newer version on Nexus Mods are marked, and Update downloads and installs it; Auto Update does it by itself',
  },
  {
    free: 'Your tracked mods show in Downloads and, filtered, in the mod list, and Download opens them on Nexus Mods; updates, tracked and endorsed mods are flagged in the mod list',
    premium:
      'Your tracked mods show in Downloads and, filtered, in the mod list, and install from there; updates, tracked and endorsed mods are flagged in the mod list',
  },
  {
    free: 'Track, untrack and endorse mods from their right-click menus, or track every installed mod at once',
    premium: 'Track, untrack and endorse mods from their right-click menus, or track every installed mod at once',
  },
  {
    free: 'The Nexus Mods tab can show which mods you downloaded before, on any PC',
    premium: 'The Nexus Mods tab can show which mods you downloaded before, on any PC',
  },
  {
    free: "Downloads at Nexus Mods' free speed, about 3 MB/s (about 1 MB/s with an ad blocker)",
    premium: 'No download speed cap',
  },
  { free: null, premium: 'No download speed cap' },
];

/** One line of the card: what the account does, or (`locked`, a free account) what Premium adds. */
export interface AccountRow {
  text: string;
  locked: boolean;
}

/** The card's lines for an account: Premium's, or a free account's and then Premium's extras, locked. */
export function accountRows(premium: boolean): AccountRow[] {
  if (premium) return [...new Set(ROWS.map((r) => r.premium))].map((text) => ({ text, locked: false }));
  return [
    ...ROWS.flatMap((r) => (r.free ? [{ text: r.free, locked: false }] : [])),
    ...ROWS.flatMap((r) => (r.free ? [] : [{ text: r.premium, locked: true }])),
  ];
}
