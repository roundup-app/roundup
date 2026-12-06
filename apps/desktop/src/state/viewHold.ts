import { flush } from "solid-js";

/** CF1a: the longest the screen keeps its last frame before the cut. */
const HOLD_MS = 150;

const releases = new Set<() => void>();

/** CF1a: the Changes view has drawn its first screen: the tree's rows and the landing diff's lines, or its empty state. */
export const firstScreenDrawn = () => { for (const release of releases) release(); };

/** CF1a, CF1e: `apply` runs while the screen keeps its last frame, which cuts once the view's first screen has drawn (`awaitsView`; a close has none to wait for) or after 150 ms; without `startViewTransition` (a test DOM) it applies at once. */
export const holdThenCut = (apply: () => void, awaitsView = true) => {
  if (!("startViewTransition" in document)) return apply();

  void document.startViewTransition(async () => {
    let release!: () => void;
    const first = new Promise<void>(resolve => { release = resolve; });

    releases.add(release);

    apply();
    flush();

    if (awaitsView) await Promise.race([first, new Promise(resolve => setTimeout(resolve, HOLD_MS))]);

    releases.delete(release);
  });
};
