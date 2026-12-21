/* What is asked when a tool wrote an order for the mods' archives that changes who wins (#56; core: tool_order.rs). */
import { plural } from './format.ts';

export interface ToolOrder {
  /** The profile the tool ran with. */
  profile: string;
  picks: { name: string; over: string[] }[];
  /** Files that would come from another mod, the most first. */
  changes: { winner: string; loser: string; files: number }[];
  /** Files whose winner in the tool's order can't be had by picking winners. */
  missed: number;
}

/** So many changes are named; the rest are counted. */
const NAMED = 8;

export function orderQuestion(tool: string, order: ToolOrder): { message: string; detail: string } {
  const { changes, missed } = order;
  const lines = changes
    .slice(0, NAMED)
    .map((c) => `• ${c.winner} would win ${plural(c.files, 'file')} over ${c.loser}`);
  if (changes.length > NAMED) lines.push(`• ... and ${changes.length - NAMED} more`);
  const parts = [lines.join('\n')];
  if (missed) parts.push(`For ${plural(missed, 'file')} the tool's order can't be followed.`);
  parts.push("Use This Order picks these winners in Stroma. Cancel discards the tool's order.");
  return { message: `${tool} wrote a load order that changes which mods win. Use it?`, detail: parts.join('\n\n') };
}
