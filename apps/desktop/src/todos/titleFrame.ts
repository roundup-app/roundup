import { useContext } from "solid-js";
import { ReducedMotionContext } from "../app/reducedMotion";
import { markUserRename } from "../ui/RenameShell";
import { renamedAttr } from "../ui/renameMark";

/** The rename frame's attributes and the highlight for one Todo's title; a body edit is no rename (U8132). */
export const useTitleFrame = (id: () => number, body: () => boolean) => {
  const reduced = useContext(ReducedMotionContext);
  const object = () => `todo-title:${id()}`;

  return {
    attrs: () => ({ "data-rename-shell": "", "data-reduced": reduced?.() ? "" : undefined, "data-renamed": renamedAttr(object()) }),
    mark: (value: string, base: string) => { if (!body() && value.trim() !== base) markUserRename(object(), reduced?.() === true); },
  };
};
