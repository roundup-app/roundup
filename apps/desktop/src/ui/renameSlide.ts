import { motion, type FoldEngine } from "./fold";
import { durationMs, easingOutCurve } from "./reorderMotion";

/** Whether `name` leaves its place among `names` when it takes `renamed`: the neighbours it sorts between change (U8132d). */
export const rowMoves = (names: readonly string[], name: string, renamed: string) => {
  const at = names.indexOf(name);
  const before = names[at - 1];
  const after = names[at + 1];

  return (before !== undefined && before > renamed) || (after !== undefined && after < renamed);
};

/** The App commits the final order once and Motion projects the row from where it was drawn; reduced motion lands it at once with a short opacity fade (M5, M10). */
export const slideRenamed = async (scope: Element, row: Element | null, reduced: boolean, update: () => Promise<void>, { animate, animateLayout }: FoldEngine = motion) => {
  const root = scope.ownerDocument.documentElement;

  if (reduced) {
    await update();
    row?.isConnected && animate(row, { opacity: [0, 1] }, { duration: durationMs("--duration-reduced", root) / 1000 });

    return;
  }

  const rows = [...scope.querySelectorAll("[data-shelf-row]")];

  for (const each of rows) each.setAttribute("data-layout", "position");

  try {
    await animateLayout(scope, update, { duration: durationMs("--duration-layout", root) / 1000, ease: easingOutCurve(root) });
  } finally {
    for (const each of rows) each.removeAttribute("data-layout");
  }
};
