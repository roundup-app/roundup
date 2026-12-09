import { createSignal, flush } from "solid-js";

/** CF1a: the longest the screen keeps its last frame before the cut. */
const HOLD_MS = 150;

const releases = new Set<() => void>();

const [deferred, setDeferred] = createSignal(false);

const [holding, setHolding] = createSignal(false);

/** True while an open's hold keeps the last frame: work the view does not need waits until the cut, so the first screen is not behind it. */
export const viewOpening = holding;

const [leaving, setLeaving] = createSignal(false);

/** CF1e: true from a close's hold until two frames after its cut, so the view hides in the hold and unmounts after the cut. */
export const unmountDeferred = leaving;

/** CF1a: true from a hold's start until the task after `apply`, so the view's mount is a task of its own, after the Rail's fold has laid out. */
export const mountDeferred = deferred;

/** CF1a: the Changes view has drawn its first screen: the tree's rows and the landing diff's lines, or its empty state. */
export const firstScreenDrawn = () => { for (const release of releases) release(); };

/** CF1a, CF1e: `apply` runs while the screen keeps its last frame, which cuts once the view's first screen has drawn (`awaitsView`; a close has none to wait for) or after 150 ms; without `startViewTransition` (a test DOM) it applies at once. */
export const holdThenCut = (apply: () => void, awaitsView = true, after?: () => void) => {
  if (!("startViewTransition" in document)) { apply(); after?.();

 return; }

  let transition: ViewTransition | undefined;

  if (awaitsView) setHolding(true);

  transition = document.startViewTransition(async () => {
    let release!: () => void;
    const first = new Promise<void>(resolve => { release = resolve; });

    releases.add(release);

    // The press's own task ends before the change applies, so the two do not add up to one long task.
    await new Promise(resolve => setTimeout(resolve));

    setDeferred(awaitsView);
    setLeaving(!awaitsView);

    let threw = false;

    try { apply(); } catch (error) { threw = true; reportError(error); }

    flush();

    if (threw) {
      setDeferred(false);
      setLeaving(false);
    } else if (awaitsView) {
      await new Promise(resolve => setTimeout(resolve));
      setDeferred(false);
      flush();
      await Promise.race([first, new Promise(resolve => setTimeout(resolve, HOLD_MS))]);
    } else requestAnimationFrame(() => requestAnimationFrame(() => setLeaving(false)));


    releases.delete(release);

    if (awaitsView) { setHolding(false); flush(); }

    // The cut is one frame of the live page; the transition's own frames would repaint the centre and hold `finished` for two more.
    transition?.skipTransition();

    // A task of its own: focusing forces layout, which inside the hold would break CF1a's 50 ms cap.
    if (after) setTimeout(after);
  });
};
