import type { Ctx } from "@milkdown/kit/ctx";
import { columnResizingPlugin, tableCellSchema, tableHeaderSchema } from "@milkdown/kit/preset/gfm";
import type { Node as DocumentNode, NodeType } from "@milkdown/kit/prose/model";
import { Plugin } from "@milkdown/kit/prose/state";
import { columnResizing, updateColumnsOnResize } from "@milkdown/kit/prose/tables";
import type { EditorView } from "@milkdown/kit/prose/view";
import type { MarkdownNode, NodeSchema, ParserState } from "@milkdown/kit/transformer";
import { $prose, $remark } from "@milkdown/kit/utils";
import type { CrepeBuilder } from "@milkdown/crepe/builder";

/** P9640b: the pixels a whole table draws at before its container stretches it; a share is a column's part of this. */
const basis = 720;

const minimum = 72;

const dashTotal = 100;

const tolerance = 0.005;

const delimiterCell = /^(\s*)(:?)-+(:?)(\s*)$/;

const pipes = (line: string) => [...line.matchAll(/(?<!\\)\|/g)].map((match) => match.index);

/** P9640b: each column's share of the width, from the dash counts of the delimiter row of `table`'s source; null when the counts are equal, or when every row's pipes sit under the delimiter's, which is how a table nobody resized is padded. */
export const delimiterShares = (table: string): number[] | null => {
  const lines = table.split("\n").map((line) => line.replace(/\r$/, ""));
  const row = lines[1] ?? "";
  const dashes = row.split("|").filter((cell) => delimiterCell.test(cell)).map((cell) => cell.replace(/[^-]/g, "").length);

  if (dashes.length < 2 || dashes.every((count) => count === dashes[0])) return null;
  const padded = pipes(row).join();

  if (lines.every((line) => pipes(line).join() === padded)) return null;
  const total = dashes.reduce((sum, count) => sum + count, 0);

  return dashes.map((count) => count / total);
};

/** P9640b: dash counts, three at least, that follow the shares. */
export const dashesOfShares = (shares: number[]): number[] => shares.map((share) => Math.max(3, Math.round(share * dashTotal)));

const sharesOf = (widths: number[]) => {
  const total = widths.reduce((sum, width) => sum + width, 0);

  return widths.map((width) => width / total);
};

/** The column widths in pixels a table's header row holds, null when any column has none. */
export const columnWidths = (table: DocumentNode): number[] | null => {
  const widths: number[] = [];

  table.firstChild?.forEach((cell) => widths.push(cell.attrs.colwidth?.[0] ?? 0));

  return widths.length > 1 && widths.every((width) => width > 0) ? widths : null;
};

/** P9640b: `text` with its delimiter row drawn from the table's widths; the same text when it has none or the row already follows them. */
export const withWidths = (text: string, table: DocumentNode): string => {
  const widths = columnWidths(table);

  if (!widths) return text;
  const match = /^([^\n]*\n)([^\n]*)/.exec(text);
  const row = match?.[2];

  if (!match || row === undefined) return text;
  const wanted = sharesOf(widths);
  const current = delimiterShares(text) ?? wanted.map(() => 1 / wanted.length);

  if (current.length === wanted.length && wanted.every((share, i) => Math.abs(share - (current[i] ?? 0)) < tolerance)) return text;
  const dashes = dashesOfShares(wanted);
  let column = 0;

  const rewritten = row.split("|").map((cell) => {
    const parts = delimiterCell.exec(cell);

    if (!parts || column >= dashes.length) return cell;
    const [, lead = "", left = "", right = "", trail = ""] = parts;

    return `${lead}${left}${"-".repeat((dashes[column++] ?? 3) - left.length - right.length)}${right}${trail}`;
  }).join("|");

  return match[1] + rewritten + text.slice(match[0].length);
};

/** P9640b: the delimiter row of a pipe table is its second line; its dash counts become each cell's width. */
const tableWidthsRemark = $remark("pad-table-widths", () => () => (tree, file) => {
  const source = String(file);

  const visit = (node: MarkdownNode) => {
    if (node.type === "table" && node.position?.start.offset !== undefined && node.position.end.offset !== undefined) {
      const shares = delimiterShares(source.slice(node.position.start.offset, node.position.end.offset));

      if (shares) {
        node.children?.forEach((row) => row.children?.forEach((cell, i) => {
          const share = shares[i];

          if (share !== undefined) cell.colwidth = [Math.max(minimum, Math.round(share * basis))];
        }));
      }
    }

    node.children?.forEach(visit);
  };

  // SAFETY: the remark tree is the mdast root, whose children are the MarkdownNodes the parser consumes.
  visit(tree as MarkdownNode);
});

const cellRunner = (state: ParserState, node: MarkdownNode, type: NodeType) => {
  const paragraph = state.schema.nodes.paragraph;

  if (!paragraph) return;
  state.openNode(type, { alignment: node.align, colwidth: node.colwidth ?? null }).openNode(paragraph).next(node.children).closeNode().closeNode();
};

const withColwidth = (prev: (ctx: Ctx) => NodeSchema) => (ctx: Ctx): NodeSchema => {
  const base = prev(ctx);

  return { ...base, parseMarkdown: { ...base.parseMarkdown, runner: cellRunner } };
};

const widthCell = tableCellSchema.extendSchema(withColwidth);

const widthHeader = tableHeaderSchema.extendSchema(withColwidth);

const tables = (doc: DocumentNode) => {
  const found: { node: DocumentNode; pos: number }[] = [];

  doc.descendants((node, pos) => {
    if (node.type.name === "table") found.push({ node, pos });

    return node.type.name === "table" ? false : node.isBlock;
  });

  return found;
};

const before = (row: DocumentNode, column: number) => {
  let size = 0;

  for (let i = 0; i < column; i++) size += row.child(i).nodeSize;

  return size;
};

/** The `table` element whose body holds the rows of the table at `pos`; Crepe's block also holds a hidden `.drag-preview` table. */
const tableElement = (view: EditorView, pos: number) => {
  const block = view.nodeDOM(pos);
  const table = block instanceof HTMLElement ? block.querySelector("tbody[data-content-dom]")?.parentElement : null;

  return table instanceof HTMLTableElement ? table : null;
};

const colgroupOf = (table: HTMLTableElement) => {
  const first = table.firstElementChild;

  return first instanceof HTMLTableColElement && first.nodeName === "COLGROUP" ? first : null;
};

/** The colgroup Crepe's table lacks, so the drag's own preview and the saved widths draw on the same columns; a table with no widths keeps it empty, so the preview never writes into the table body. */
const paint = (node: DocumentNode, table: HTMLTableElement) => {
  const colgroup = colgroupOf(table) ?? table.insertBefore(document.createElement("colgroup"), table.firstChild);

  if (columnWidths(node)) {
    updateColumnsOnResize(node, colgroup, table, minimum);

    return;
  }

  colgroup.replaceChildren();
  table.style.width = "";
  table.style.minWidth = "";
};

const draw = (view: EditorView, missingOnly = false) => {
  for (const { node, pos } of tables(view.state.doc)) {
    const table = tableElement(view, pos);

    if (table && !(missingOnly && colgroupOf(table))) paint(node, table);
  }
};

/** P9640a: after a drag every column of the table holds a width, a column with none taking its drawn width; P9640b: the colgroup follows the widths. */
const columns = () => {
  let current: EditorView | undefined;

  return new Plugin({
    view: (view) => {
      current = view;
      draw(view);
      // The table block's Vue app replaces its `table` element after content changes, taking the colgroup with it.
      const observer = new MutationObserver(() => draw(view, true));

      observer.observe(view.dom, { childList: true, subtree: true });

      return {
        update: (next, previous) => { if (next.state.doc !== previous.doc) draw(next); },
        destroy: () => observer.disconnect(),
      };
    },
    appendTransaction: (transactions, _old, state) => {
      if (!transactions.some((transaction) => transaction.docChanged)) return null;
      const tr = state.tr;

      for (const { node, pos } of tables(state.doc)) {
        const header = node.firstChild;

        if (!header || header.childCount < 2) continue;
        const own: number[] = [];
        header.forEach((cell) => own.push(cell.attrs.colwidth?.[0] ?? 0));
        const known = own.filter((width) => width > 0);

        if (known.length === 0) continue;
        const fallback = known.reduce((sum, width) => sum + width, 0) / known.length;

        const widths = own.map((width, column) => {
          const cell = width > 0 ? null : current?.nodeDOM(pos + 2 + before(header, column));

          return Math.max(minimum, width > 0 ? width : cell instanceof HTMLElement && cell.offsetWidth > 0 ? cell.offsetWidth : fallback);
        });

        node.forEach((row, rowOffset) => row.forEach((cell, cellOffset, column) => {
          if (cell.attrs.colwidth?.[0] === widths[column]) return;
          tr.setNodeMarkup(pos + 2 + rowOffset + cellOffset, null, { ...cell.attrs, colwidth: [widths[column]] });
        }));
      }

      return tr.docChanged ? tr : null;
    },
  });
};

const resizing = $prose(() => columnResizing({ cellMinWidth: minimum, defaultCellMinWidth: minimum, View: null }));

const columnsPlugin = $prose(columns);

/** P9640a: Crepe's table view has no colgroup, so the library's drag preview would write its columns into the table body; this swaps in the same `columnResizing` with a readable minimum and gives the table the colgroup first. */
export const tableWidths = (crepe: CrepeBuilder): CrepeBuilder => {
  for (const plugin of [columnResizingPlugin, tableCellSchema, tableHeaderSchema]) void crepe.editor.remove(plugin);
  // One instance each: an editor mounted twice (U6249d) must not add a second keyed `columnResizing`.
  crepe.editor.use(widthCell).use(widthHeader).use(tableWidthsRemark).use(resizing).use(columnsPlugin);

  return crepe;
};
