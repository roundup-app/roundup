import type { Browser, BrowserContext, Page } from "playwright";
import { SURFACES } from "./startMeasure";
import type { StartPair, StartReadings, Surface } from "./startMeasure";

declare global {
  interface Window {
    __firstRailRow?: number;
  }
}

/** How each surface opens in the harness (a double click, as `OpenRow` and `Pads` listen) and what its final layout is. */
const OPEN: Record<Surface, { target: string; ready: string; event: "dblclick" | "click"; prepare: "todos" | "pads" | "changes" }> = {
  todo: { target: '.todo-row[data-todo="1"]', ready: ".todo-detail", event: "dblclick", prepare: "todos" },
  pad: { target: "[data-shelf-row][data-pad]", ready: "[data-walk], .ProseMirror", event: "dblclick", prepare: "pads" },
  changes: { target: ".changes-icon", ready: ".changes-side .changes-tree [data-row]", event: "click", prepare: "changes" },
};

const HARNESS = "harness.html?seed=tree-40&view=workstreams&items=1&tabs=1&idle-chunks=1";

/** Click to the first layout read of the ready element: the click dispatches in the page, so no DevTools round trip is in the time. */
const timeOpen = (page: Page, { target, ready, event }: (typeof OPEN)[Surface]) => page.evaluate(({ target, ready, event }) => new Promise<number>((resolve, reject) => {
  const element = document.querySelector(target);

  if (!element) return reject(new Error(`no ${target} to open`));
  const start = performance.now();

  const settled = () => {
    const found = document.querySelector(ready);

    if (!found) return false;
    found.getBoundingClientRect();
    resolve(performance.now() - start);

    return true;
  };

  const watch = new MutationObserver(() => { if (settled()) watch.disconnect(); });

  watch.observe(document, { childList: true, subtree: true, attributes: true });
  setTimeout(() => { watch.disconnect(); reject(new Error(`${ready} never laid out`)); }, 5000);
  element.dispatchEvent(new MouseEvent(event, { bubbles: true, cancelable: true, detail: event === "dblclick" ? 2 : 1 }));

  if (settled()) watch.disconnect();
}), { target, ready, event });

const PROBE = () => {
  localStorage.clear();
  new MutationObserver((_records, watch) => {
    if (!document.querySelector(".rail-row")) return;
    window.__firstRailRow = performance.now();
    watch.disconnect();
  }).observe(document, { childList: true, subtree: true });
};

/** One fresh page start in a warm browser cache (the App's files are local), then one first open once idle has passed. */
const measureLoad = async (context: BrowserContext, origin: string, surface: Surface) => {
  const page = await context.newPage();

  try {
    await page.goto(new URL(HARNESS, origin).href);
    await page.waitForSelector(".rail-row");
    await page.waitForLoadState("networkidle");
    // The merge base's harness never loads the chunks on idle, so its page gives up on a PadContent entry once the page is 5 s old.
    await page.waitForFunction(() => performance.now() > 5000 || performance.getEntriesByType("resource").some(entry => entry.name.includes("PadContent")));
    await page.waitForSelector("#shelf-tab-pads");

    const firstRailRow = await page.evaluate(() => window.__firstRailRow);

    if (firstRailRow === undefined) throw new Error("the page never showed a Rail row");

    const { prepare } = OPEN[surface];

    if (prepare !== "changes") await page.evaluate(tab => document.querySelector<HTMLElement>(`#shelf-tab-${tab}`)?.click(), prepare);

    if (prepare === "changes") {
      await page.evaluate(() => {
        window.__fake.app.handlers["agent.ownedChanges"] = () => ({ groups: [{ repo: "/p", checkout: "/p", branch: "main", base: "main", files: [{ path: "a.ts", status: "modified", line: 1, counts: { added: 3, removed: 1 }, blob: null }] }] });
        window.__fake.setStatus("agent-1", "idle", "idle");
      });
    }

    await page.waitForSelector(OPEN[surface].target, { state: "attached" });

    return { firstRailRow, open: await timeOpen(page, OPEN[surface]) };
  } finally {
    await page.close();
  }
};

/** R8935d: `loads` page starts of each surface in Chromium against the built harnesses of the merge-base and of head, one warm-up start of each first, the two interleaved, the order swapped on each load (base, head, head, base, …) so neither side always follows the other's page close and a slow stretch of the host weighs on both. */
export const measureStart = async (browser: Browser, origins: { base: string; head: string }, loads: number): Promise<StartPair> => {
  const context = await browser.newContext({ viewport: { width: 1512, height: 950 } });
  const empty = (): StartReadings => ({ firstRailRowMs: [], clickToLayoutMs: { pad: [], todo: [], changes: [] } });
  const pair: StartPair = { base: empty(), head: empty() };

  try {
    await context.addInitScript(PROBE);
    await measureLoad(context, origins.base, "todo");
    await measureLoad(context, origins.head, "todo");

    for (const surface of SURFACES) {
      for (let load = 0; load < loads; load++) {
        for (const side of load % 2 === 0 ? (["base", "head"] as const) : (["head", "base"] as const)) {
          const { firstRailRow, open } = await measureLoad(context, origins[side], surface);

          pair[side].firstRailRowMs.push(firstRailRow);
          pair[side].clickToLayoutMs[surface].push(open);
        }
      }
    }
  } finally {
    await context.close();
  }

  return pair;
};
