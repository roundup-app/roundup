import { copy } from "./copy";

/** PM4b: the first prompt of the Agent that describes `folders`, each a path relative to the Project folder. */
export const describePrompt = (project: string, folders: readonly string[]): string => `Describe ${folders.length === 1 ? "this 1 folder" : `these ${folders.length} folders`} of ${project} in one line each, so the Project map shows what each one holds:

${folders.map(folder => `- ${folder}`).join("\n")}

For each folder, read its files, then write one sentence under 100 characters that says what it holds:
- If a mod.rs, lib.rs or main.rs sits in the folder, or a <folder name>.rs beside it, make the sentence that file's first \`//!\` line.
- Otherwise, if the folder has a README.md, make the sentence its first line after the title.
- Otherwise, create a README.md in the folder holding only the sentence.

Change nothing else, then land your change.`;

export const describeName = copy.describeTitle;
