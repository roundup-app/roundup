import type { Terminal } from "@xterm/xterm";

/** U7889a: a printed command on screen: the view row it starts on, the rows it wraps over and its text. */
export type PlayLine = { row: number; span: number; command: string };

/** The command a screen line spells, or null when it spells none of `commands`; an indent and a leading `$ ` are not part of it. */
const spelled = (text: string, commands: ReadonlySet<string>): string | null => {
  const line = text.trim();

  for (const candidate of [line, line.replace(/^\$ /, "")]) if (candidate !== "" && commands.has(candidate)) return candidate;

  return null;
};

/**
 * U7889a: the view's lines that equal a printed command, a wrapped long line as one. A line that equals none, however it is
 * coloured, gets nothing: the commands come from the Agent's record, never from how the screen looks.
 */
export const playLines = (terminal: Pick<Terminal, "buffer" | "rows">, printed: readonly string[]): PlayLine[] => {
  if (printed.length === 0) return [];

  const commands = new Set(printed);
  const buffer = terminal.buffer.active;
  const logical: { first: number; last: number; text: string }[] = [];
  let first = buffer.viewportY;

  while (first > 0 && buffer.getLine(first)?.isWrapped) first--;

  const end = buffer.viewportY + terminal.rows;

  while (first < end) {
    let last = first;
    // A row that continues into the next fills the pane, so every row but the last keeps its trailing cells.
    let text = "";

    for (let next = buffer.getLine(last + 1); next?.isWrapped; next = buffer.getLine(last + 1)) {
      text += buffer.getLine(last)?.translateToString(false) ?? "";
      last++;
    }

    text += buffer.getLine(last)?.translateToString(true) ?? "";
    logical.push({ first, last, text });
    first = last + 1;
  }

  const found: PlayLine[] = [];

  for (let at = 0; at < logical.length; at++) {
    const start = logical[at];

    if (!start) continue;

    // A line ending in `\` joins the next, as the record's command does; the longest chain that spells a command wins.
    let joined = "";
    let match: { upTo: number; command: string } | null = null;

    for (let to = at; to < logical.length; to++) {
      const text = (logical[to]?.text ?? "").trim();
      const open = text.endsWith("\\");
      const part = (to === at ? text : text.replace(/^\$ /, "")).replace(/\\$/, "").trim();

      joined = to === at ? part : `${joined} ${part}`;

      const command = open ? null : spelled(joined, commands);

      if (command !== null) match = { upTo: to, command };

      if (!open) break;
    }

    const last = match === null ? start.last : (logical[match.upTo]?.last ?? start.last);
    const single = match === null || match.upTo === at ? spelled(start.text, commands) : null;
    const command = single ?? match?.command ?? null;
    const top = Math.max(start.first, buffer.viewportY);

    if (command !== null && last >= buffer.viewportY) found.push({ row: top - buffer.viewportY, span: Math.min(last, end - 1) - top + 1, command });

    if (command !== null && match !== null) at = match.upTo;
  }

  return found;
};
