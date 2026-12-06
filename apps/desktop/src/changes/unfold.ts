import type { CallStatus } from "@contracts/agent/CallStatus";
import { copy } from "./copy";
import type { Done } from "./callPaths";
import type { Lens } from "./lens";
import type { ModuleGroup } from "./modules";
import type { DiffTarget } from "./NoteBatch";
import { entriesOf, kindWords, type Entry } from "./symbols";

/** U8032c: where a click or Enter on an unfolded row aims the scroll: a line of a file. */
export type Aim = { target: DiffTarget };

/** U8032a, U8032b: one row unfolded under the open item: its name, its mark, the words it says aloud and the rows below it. */
export type Unfold = { value: string; name: string; mark?: "+" | "−" | undefined; words: string; aim?: Aim | undefined; children: Unfold[] };

/** U8032b: `+` for an added function, `−` for a removed one, none for a changed or unchanged one. */
const markOf = (status: CallStatus | undefined) => status === "added" ? "+" : status === "removed" ? "−" : undefined;

const spoken = (status: CallStatus | undefined) => status === undefined || status === "unchanged" ? undefined : copy.callStatus[status];

/** U8032b: the aloud name of a row: its name and its status. */
const said = (name: string, ...parts: (string | undefined)[]) => parts.reduce<string>((text, part) => part ? copy.rowLabel(text, part) : text, name);

/** U8032c: the changed functions and types of the open Logic item, one row each, with the mark of a call row and the kind and status aloud. */
export const symbolRows = (entries: readonly Entry[]): Unfold[] => entries.map((entry, at) => ({ value: `s${at}`, name: entry.name, mark: markOf(entry.status), words: said(entry.name, kindWords(entry.kind), entry.status === "changed" ? undefined : spoken(entry.status)), aim: { target: { path: entry.path, side: entry.side, line: entry.span.start, span: entry.span } }, children: [] }));

/** U8032c: what the open item's row unfolds into: the changed functions and types of a Logic item; none in another lens. */
export const unfoldedRows = (lens: Lens, item: ModuleGroup, done: readonly Done[]): Unfold[] => lens === "logic" ? symbolRows(entriesOf(done, item.files)) : [];
