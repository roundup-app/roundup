import { filesOf, isItem } from "./notes";
import type { ChangedFile } from "@contracts/agent/ChangedFile";
import type { Item, ItemNote, Note } from "./notes";
import type { ModuleGroup } from "./modules";

/** U7691a: what a note on an item names: the item's kind and `name`, the words it shows, and the files it holds now. */
export type ItemTarget = {
  kind: Item["kind"];
  name: string;
  title: string;
  files: readonly ChangedFile[];
};

/** U7691a: a module of a lens takes a note. */
export const groupTarget = (group: ModuleGroup): ItemTarget => ({
  kind: "module",
  name: group.name,
  title: group.name,
  files: group.files,
});

export const sameItem = (
  left: Pick<Item, "kind" | "name">,
  right: Pick<Item, "kind" | "name">,
) => left.kind === right.kind && left.name === right.name;

/** What a note records of an item: each file's `blob` now (#7680), the signal for Outdated. */
export const itemOf = (target: ItemTarget): Item => ({
  kind: target.kind,
  name: target.name,
  title: target.title,
  blobs: Object.fromEntries(target.files.map((file) => [file.path, file.blob])),
});

/** The item notes of one Agent's batch. */
export const itemNotes = (notes: readonly Note[]) => notes.filter(isItem);

/** U7691c: a Sent item note is Outdated when a file it recorded lists another `blob` or no longer lists. */
export const outdatedItem = (note: ItemNote, files: readonly ChangedFile[]) =>
  note.sent !== undefined &&
  filesOf(note.item).some(
    (path) =>
      files.find((file) => file.path === path)?.blob !== note.item.blobs[path],
  );

/** U7691d: how many item notes a row counts: those on its item. */
export const countFor = (
  notes: readonly ItemNote[],
  group: Pick<ModuleGroup, "name">,
) => notes.filter((note) => note.item.name === group.name).length;
