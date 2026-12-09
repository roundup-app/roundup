import "./pickBlock.css";
import { copy } from "./copy";
import type { VisualKind, VisualMount } from "./visualBlocks";

type PickOption = { letter: string; caption: string; kind: string; body: string };

type Parsed = { agent: string | null; options: PickOption[] } | { error: string };

const FENCE = /^(`{3,}|~{3,})\s*(\S*)\s*$/;

/** The option's content as one block: a fence (its info string is the kind) or a table. */
const contentOf = (content: string): { kind: string; body: string } | null => {
  const lines = content.split("\n");
  const open = FENCE.exec(lines[0] ?? "");

  if (open) {
    const fence = open[1] ?? "```";
    const last = lines.length - 1;
    const closing = lines[last]?.trim() ?? "";

    if (last < 1 || closing.length < fence.length || closing !== fence.charAt(0).repeat(closing.length)) return null;

    return { kind: (open[2] ?? "").toLowerCase() || "code", body: lines.slice(1, last).join("\n") };
  }

  return lines.every((line) => line.trim().startsWith("|")) ? { kind: "table", body: content } : null;
};

/** PK1: the block's text as 2 to 6 options, or the first failure in words. */
export const readPick = (text: string): Parsed => {
  const lines = text.split("\n");
  const agent = /^agent:\s*(.+?)\s*$/.exec(lines[0] ?? "")?.[1] ?? null;
  const groups: { caption: string; lines: string[] }[] = [];

  for (const line of lines.slice(agent === null ? 0 : 1)) {
    const heading = /^--- (.*)$/.exec(line);

    if (heading) groups.push({ caption: (heading[1] ?? "").trim(), lines: [] });
    else groups.at(-1)?.lines.push(line);
  }

  if (groups.length < 2 || groups.length > 6) return { error: copy.pickOptionCount(groups.length) };
  const options: PickOption[] = [];

  for (const [at, group] of groups.entries()) {
    const letter = String.fromCharCode(65 + at);
    const content = group.lines.join("\n").trim();

    if (group.caption === "") return { error: copy.pickNoCaption(letter) };

    if (content === "") return { error: copy.pickNoContent(letter) };
    const drawn = contentOf(content);

    if (!drawn) return { error: copy.pickNoKind(letter) };
    options.push({ letter, caption: group.caption, ...drawn });
  }

  return { agent, options };
};

const element = <Tag extends keyof HTMLElementTagNameMap>(tag: Tag, className?: string, text?: string) => {
  const node = document.createElement(tag);

  if (className) node.className = className;

  if (text !== undefined) node.textContent = text;

  return node;
};

const cells = (line: string) => line.trim().replace(/^\||\|$/g, "").split("|").map((cell) => cell.trim());

const tableOf = (body: string) => {
  const rows = body.split("\n").filter((line) => !/^\s*\|?[\s:|-]+\|?\s*$/.test(line) || !line.includes("-"));
  const table = element("table", "pick-table");

  rows.forEach((line, at) => {
    const row = table.appendChild(element("tr"));

    for (const text of cells(line)) row.appendChild(element(at === 0 ? "th" : "td", undefined, text));
  });

  return table;
};

/** PK1 to PK3: the options of a `pick` block in one row, one selected at a time; a second click or Enter on the selected one picks it. `kinds` draws each option's content as the Pad draws it alone. */
export const mountPick = (kinds: () => ReadonlyMap<string, VisualKind>, onPick: (agent: string | null, letter: string) => void): VisualMount => (host, { text }) => {
  const parsed = readPick(text);
  const releases: (() => void)[] = [];

  host.classList.add("visual-pick");

  if ("error" in parsed) {
    const line = element("p", "visual-error", parsed.error);

    line.setAttribute("role", "alert");
    host.replaceChildren(element("pre", undefined, text), line);

    return () => {};
  }

  const row = element("div", "pick-row");
  const buttons: HTMLElement[] = [];
  let selected = -1;

  const mark = (at: number) => {
    selected = at;
    buttons.forEach((button, index) => {
      button.setAttribute("aria-pressed", String(index === at));
      button.classList.toggle("is-selected", index === at);

      if (index !== at) button.classList.remove("is-picked");
    });
  };

  const pick = (at: number) => {
    buttons[at]?.classList.add("is-picked");
    onPick(parsed.agent, parsed.options[at]?.letter ?? "");
  };

  const choose = (at: number) => {
    if (selected === at) pick(at);
    else mark(at);
  };

  parsed.options.forEach((option, at) => {
    const cell = element("div", "pick-option");
    const body = element("div", "pick-content");
    const caption = element("span", "pick-caption", option.caption);
    const kind = kinds().get(option.kind);

    cell.setAttribute("role", "button");
    cell.tabIndex = 0;
    cell.setAttribute("aria-pressed", "false");
    cell.setAttribute("aria-label", copy.pickOption(option.letter, option.caption));
    cell.style.setProperty("--pick-column", String(at));
    caption.title = option.caption;
    cell.append(element("span", "pick-letter", option.letter), caption, body);

    if (kind) releases.push(kind.mount(body, { text: option.body, readonly: true, replace: () => {} }));
    else if (option.kind === "table") body.appendChild(tableOf(option.body));
    else body.appendChild(element("pre", undefined, option.body));

    // listener-owner: the cell belongs to this block's host, which the Pad drops with it.
    cell.addEventListener("click", () => choose(at));
    // listener-owner: as the click above.
    cell.addEventListener("keydown", (event) => {
      if (event.key === "Enter" || event.key === " ") {
        event.preventDefault();
        choose(at);
      } else if (event.key === "ArrowRight" || event.key === "ArrowLeft") {
        event.preventDefault();
        buttons[(at + (event.key === "ArrowRight" ? 1 : buttons.length - 1)) % buttons.length]?.focus();
      } else if (event.key === "Escape" && selected >= 0) {
        event.stopPropagation();
        mark(-1);
      }
    });
    buttons.push(cell);
    row.appendChild(cell);
  });

  host.replaceChildren(row);

  const outside = (event: Event) => {
    // SAFETY: a pointerdown's target is a Node or null.
    if (!host.contains(event.target as Node | null)) mark(-1);
  };

  // listener-owner: removed by the release below.
  document.addEventListener("pointerdown", outside);

  return () => {
    document.removeEventListener("pointerdown", outside);
    releases.forEach((release) => release());
  };
};
