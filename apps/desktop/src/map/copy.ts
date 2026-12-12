import { copy as sharedCopy } from "../sharedCopy";

export const copy = {
  map: sharedCopy.map,
  close: sharedCopy.close,
  crumbs: "Map location",
  reading: "Reading the Project…",
  readFailed: (error: string) => `Could not read the Project; the reason is ${error}.`,
  switches: { metric: "Size by", lens: "Group by" },
  metrics: { lines: "Lines", files: "Files" },
  lenses: { folders: "Folders", kinds: "Kinds" },
  kinds: { code: "Code", tests: sharedCopy.tests, docs: "Docs", config: "Build and config", styling: "Styling", data: "Data", scripts: "Scripts", media: "Media", vendored: "Vendored", generated: sharedCopy.generated, other: "Other" },
  describe: (count: number) => `Describe ${count} ${count === 1 ? "folder" : "folders"}`,
  describeTitle: "Describe folders",
  describePrompt: "Prompt for the Agent",
  cancel: sharedCopy.cancel,
  startAgent: "Start Agent",
  starting: sharedCopy.starting,
  smaller: (count: number) => `+${count} smaller`,
  lines: (count: number) => `${count.toLocaleString("en-US")} ${count === 1 ? sharedCopy.lineOne : sharedCopy.lineMany}`,
  files: (count: number) => `${count.toLocaleString("en-US")} ${count === 1 ? sharedCopy.fileOne : sharedCopy.fileMany}`,
};
