import { copy as sharedCopy } from "../sharedCopy";

export const copy = {
  map: sharedCopy.map,
  close: sharedCopy.close,
  crumbs: "Map location",
  reading: "Reading the Project…",
  readFailed: (error: string) => `Could not read the Project; the reason is ${error}.`,
  smaller: (count: number) => `+${count} smaller`,
  lines: (count: number) => `${count.toLocaleString("en-US")} ${count === 1 ? sharedCopy.lineOne : sharedCopy.lineMany}`,
  totals: (lines: number, files: number) => `${copy.lines(lines)} · ${copy.files(files)}`,
  files: (count: number) => `${count.toLocaleString("en-US")} ${count === 1 ? sharedCopy.fileOne : sharedCopy.fileMany}`,
};
