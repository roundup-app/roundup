import { type FoldEngine, motion } from "./fold";
import { durationMs, easingOutCurve } from "./reorderMotion";

const tag = "data-layout";

/**
 * A row whose place changes slides there (U8132d): the final order is committed once by `update`, and Motion projects the rows from where they were drawn over `--duration-layout` (M5). Reduced motion lands at once, fading the moved row over `--duration-reduced` (M10). The row's own children, its highlight among them, ride with it.
 */
export const slideRow = async (options: { scope: Element; rows: string; moved: () => Element | null | undefined; update: () => Promise<void>; reduced: boolean; engine?: FoldEngine }) => {
  const { scope, rows, update, reduced, engine = motion } = options;
  const root = scope.ownerDocument.documentElement;

  if (reduced) {
    await update();
    const row = options.moved();

    if (row) engine.animate(row, { opacity: [0, 1] }, { duration: durationMs("--duration-reduced", root) / 1000 });

    return;
  }

  const projected = [...scope.querySelectorAll(rows)];

  for (const row of projected) row.setAttribute(tag, "position");
  const group = await engine.animateLayout(scope, update, { duration: durationMs("--duration-layout", root) / 1000, ease: easingOutCurve(root) });

  await group.finished.finally(() => { for (const row of scope.querySelectorAll(rows)) row.removeAttribute(tag); });
};
