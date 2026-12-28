import { describe, expect, it } from 'vitest';
import type { Game } from '#lib/types.ts';
import { gameCommands, playEntries } from './gamecommands';

const alba = { id: 'l/Alba', profile: 'Main', install: 'C:\\Alba' } as unknown as Game;

describe("a game's commands", () => {
  const stopped: string[] = [];
  const entries = (running: string[], starting: string[]) =>
    playEntries(
      gameCommands({
        running,
        starting,
        launchGame: () => {},
        playVanilla: () => {},
        checkGameFiles: () => {},
        findFaultyMod: () => {},
        stopWaiting: (game) => void stopped.push(game.id),
      }),
      alba,
    ).flatMap((e) => (typeof e === 'object' ? [e] : []));
  const shown = (running: string[], starting: string[]) =>
    entries(running, starting).map((e) => [e.label, !!e.disabled]);

  it('offer to stop waiting only while Steam is starting it', () => {
    const [launch, vanilla] = ["Launch 'Main'", 'Play Without Mods'];
    expect(shown([], [])).toEqual([
      [launch, false],
      [vanilla, false],
    ]);
    expect(shown(['l/Alba'], [])).toEqual([
      [launch, true],
      [vanilla, true],
    ]);
    expect(shown(['l/Alba'], ['l/Alba'])).toEqual([
      [launch, true],
      [vanilla, true],
      ['Stop Waiting', false],
    ]);
    entries(['l/Alba'], ['l/Alba'])[2].run();
    expect(stopped).toEqual(['l/Alba']);
  });
});
