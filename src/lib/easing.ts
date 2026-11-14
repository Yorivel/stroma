/**
 * CSS timing functions as easings for Svelte transitions, so a transition copied from VS Code's CSS moves on exactly
 * its curve (Svelte's own easings are different curves: `cubicOut` is not CSS `ease-out`).
 */

/** CSS `cubic-bezier(x1, y1, x2, y2)`: the progress at time `t` (0..1). */
export function cubicBezier(x1: number, y1: number, x2: number, y2: number): (t: number) => number {
  const at = (s: number, a: number, b: number) => 3 * (1 - s) ** 2 * s * a + 3 * (1 - s) * s * s * b + s ** 3;
  return (t) => {
    if (t <= 0) return 0;
    if (t >= 1) return 1;
    // (x(s) only grows, so halving finds the s whose x is t; 30 steps are far below a pixel)
    let lo = 0;
    let hi = 1;
    for (let i = 0; i < 30; i++) {
      const mid = (lo + hi) / 2;
      if (at(mid, x1, x2) < t) lo = mid;
      else hi = mid;
    }
    return at((lo + hi) / 2, y1, y2);
  };
}

/** CSS `ease-out` (VS Code's pane open / close, paneview.css:121-136). */
export const easeOut = cubicBezier(0, 0, 0.58, 1);
