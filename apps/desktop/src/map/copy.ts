import { copy as sharedCopy } from "../sharedCopy";

export const copy = {
  map: sharedCopy.map,
  close: sharedCopy.close,
  crumbs: "Map location",
  reading: "Reading the Project…",
  readFailed: (error: string) => `Could not read the Project; the reason is ${error}.`,
  smaller: (count: number) => `+${count} smaller`,
  lines: (count: number) => `${count.toLocaleString("en-US")} ${count === 1 ? "line" : "lines"}`,
  files: (count: number) => `${count.toLocaleString("en-US")} ${count === 1 ? "file" : "files"}`,
};
