import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { afterAll, beforeAll, expect, it } from "vitest";
import { appServer } from "../testing/appServer";
import type { AppServer } from "../testing/appServer";
import { editWalk } from "./editWalkBrowser";

const execute = promisify(execFile);

const session = `p9640a-${process.pid}`;

let server: AppServer;

const browser = async (...args: string[]) => {
  const { stdout } = await execute("agent-browser", ["--session", session, ...args], { timeout: 60_000 });

  return stdout;
};

const evaluate = async (source: string) => JSON.parse(await browser("eval", source));

beforeAll(async () => {
  server = await appServer();
  await browser("set", "viewport", "1512", "950");
}, 90_000);

afterAll(async () => {
  try {
    await browser("close");
  } finally {
    await server?.close();
  }
}, 180_000);

const source = "before\n\n| A | B | C |\n| --- | --- | --- |\n| one | two | six |\n\nafter\n";

const open = async () => {
  await browser("open", `${server.resolvedUrls.local[0]}src/ui/u498.html`);
  await browser("eval", "localStorage.clear()");
  await browser("open", `${server.resolvedUrls.local[0]}harness.html?view=workstreams&items=1&tabs=1&seed=tree-40`);
  await browser("wait", "#shelf-tab-pads");
  await browser("eval", `window.__fake.app.rpc('pad.write', ${JSON.stringify({ name: "pad-3", text: source })})`);
  await browser("eval", "(() => { const tab = document.querySelector('#shelf-tab-pads'); if (tab.getAttribute('aria-expanded') !== 'true') tab.click(); })()");
  await browser("wait", "[data-shelf-row] .pad-name");
  await browser("eval", `[...document.querySelectorAll('[data-shelf-row] .pad-name')].find(row => row.textContent === "pad-3").focus()`);
  await browser("wait", "--fn", "document.activeElement?.matches('.pad-name')");
  await browser("press", "Enter");
  await editWalk(browser);
  await browser("wait", "--fn", "!!document.querySelector('.ProseMirror table td')");
};

const handle = () => evaluate(`(() => {
  const cell = document.querySelector('.ProseMirror table tr:first-child > *').getBoundingClientRect();
  const all = [...document.querySelectorAll('.ProseMirror table tr:first-child > *')].map(c => c.getBoundingClientRect().width);
  return { edge: cell.right, middle: (cell.top + cell.bottom) / 2, total: Math.round(all.reduce((a, b) => a + b, 0)), third: Math.round(all[2]) };
})()`);

const widths = () => evaluate("[...document.querySelectorAll('.ProseMirror table tr:first-child > *')].map(cell => Number(cell.getAttribute('data-colwidth')))");

const saved = async () => {
  await browser("click", ".pad-head-name");
  await browser("wait", "--fn", "window.__fake.app.calls.some(c => c.method === 'pad.write')");

  return evaluate("window.__fake.app.rpc('pad.read', { name: 'pad-3' }).then(pad => pad.text)");
};

const dragBy = async (edge: number, y: number, delta: number) => {
  const at = (step: number) => String(Math.round(edge - 2 + (delta * step) / 4));

  await browser("mouse", "move", at(0), String(Math.round(y)));
  await browser("mouse", "down");

  for (let step = 1; step <= 4; step++) await browser("mouse", "move", at(step), String(Math.round(y)));

  await browser("mouse", "up");
};

it("p9640a_drag_resizes_columns_in_place_with_a_minimum", async () => {
  await open();
  const start = await handle();

  await dragBy(start.edge, start.middle, 80);
  const [first = 0, second = 0, third = 0] = await widths();

  expect(first).toBeGreaterThan(second + 40);
  expect(first + second + third).toBe(start.total);
  expect(third).toBe(start.third);
  expect(await evaluate("[...document.querySelectorAll('.ProseMirror > *')].map(block => block.tagName)")).toEqual(["P", "DIV", "P"]);

  const wide = await handle();

  await dragBy(wide.edge, wide.middle, -240);
  expect((await widths())[0]).toBe(72);

  const text = await saved();
  const lines = text.split("\n");

  expect(lines[0]).toBe("before");
  expect(lines.at(-2)).toBe("after");
  expect(text).not.toContain("| --- | --- | --- |");
}, 180_000);
