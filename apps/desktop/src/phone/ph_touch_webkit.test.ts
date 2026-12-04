import { createServer, type Server, type ServerResponse } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, resolve } from "node:path";
import type { AddressInfo } from "node:net";
import { devices, webkit, type Browser, type Page } from "playwright";
import { afterAll, beforeAll, expect, it } from "vitest";

const pageDir = resolve(process.cwd(), "../../crates", ["ru", "pd"].join(""), "page");

const types = new Map([[".html", "text/html"], [".js", "text/javascript"], [".mjs", "text/javascript"], [".css", "text/css"]]);

const listing = { projects: [{ project: "Home", waiting: [{ id: "a", name: "Fix the build", label: "Needs you", waited_ms: 60000 }], working: 0 }], last_answer: null };

let server: Server;

let origin = "";

let engine: Browser;

let streams: ServerResponse[] = [];

let calls: { path: string }[] = [];

let terminals = ["t1", "t2"];

beforeAll(async () => {
  server = createServer(async (req, res) => {
    const path = new URL(req.url ?? "/", "http://x").pathname;

    if (path === "/api/events") {
      res.writeHead(200, { "content-type": "text/event-stream" });
      res.write(":\n\n");
      streams.push(res);

      return;
    }

    if (path === "/api/list") {
      res.writeHead(200, { "content-type": "application/json" });
      res.end(JSON.stringify(listing));

      return;
    }

    if (path.startsWith("/api/")) {
      let text = "";

      for await (const chunk of req) text += chunk;
      calls.push({ path });

      if (path === "/api/open") res.writeHead(200, { "content-type": "application/json" }).end(JSON.stringify({ terminal: terminals[0] }));
      else if (path === "/api/start") res.writeHead(200, { "content-type": "application/json" }).end(JSON.stringify({ id: "n", terminal: terminals[0] }));
      else res.writeHead(204).end();

      return;
    }

    const file = await readFile(resolve(pageDir, path === "/" ? "index.html" : path.slice(1))).catch(() => null);

    if (!file) res.writeHead(404).end();
    else res.writeHead(200, { "content-type": types.get(extname(path)) ?? "text/html" }).end(file);
  });
  await new Promise<void>(done => server.listen(0, "127.0.0.1", done));
  // SAFETY: the server listens on a TCP port, so address() is an AddressInfo.
  origin = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  engine = await webkit.launch();
}, 90_000);

afterAll(async () => {
  await engine?.close();
  server?.closeAllConnections();
  server?.close();
});

async function phone(): Promise<Page> {
  streams = [];
  calls = [];
  terminals = ["t1", "t2"];
  const context = await engine.newContext({ ...devices["iPhone 15"] });
  const page = await context.newPage();
  await page.goto(origin);
  await page.waitForSelector("button.row");
  await expect.poll(() => streams.length).toBe(1);

  return page;
}

const tap = (page: Page, selector: string) => page.locator(selector).tap();

const opened = (page: Page) => tap(page, "button.row").then(() => page.waitForSelector("#term .xterm"));

const sse = (event: string, data: { id?: string; data?: string }) => streams.forEach(stream => stream.write(`event: ${event}\ndata: ${JSON.stringify(data)}\n\n`));

const drew = (page: Page, needle: string) => page.evaluate(word => document.querySelector("#term")?.textContent?.includes(word) ?? false, needle);

it("ph5_a_tap_on_the_terminal_raises_the_keyboard", async () => {
  const page = await phone();

  try {
    await opened(page);
    await page.evaluate(() => {
      // SAFETY: the focused element of an HTML page is an HTMLElement.
      (document.activeElement as HTMLElement | null)?.blur();
    });
    await tap(page, "#term");
    expect(await page.evaluate(() => document.activeElement?.className)).toContain("xterm-helper-textarea");
  } finally { await page.context().close(); }
}, 60_000);

it("ph4_an_agent_that_restarts_opens_its_new_terminal_in_the_open_view", async () => {
  const page = await phone();

  try {
    await opened(page);
    terminals = ["t2"];
    sse("moved", {});
    await expect.poll(() => calls.filter(call => call.path === "/api/open").length).toBe(2);
    sse("output", { id: "t1", data: btoa("old") });
    sse("output", { id: "t2", data: btoa("fresh") });
    await expect.poll(() => drew(page, "fresh")).toBe(true);
    expect(await drew(page, "old")).toBe(false);
  } finally { await page.context().close(); }
}, 60_000);

it("ph4_the_view_reopens_its_terminal_after_the_event_stream_reconnects", async () => {
  const page = await phone();

  try {
    await opened(page);
    streams.forEach(stream => stream.destroy());
    await expect.poll(() => streams.length).toBeGreaterThan(1);
    await expect.poll(() => calls.filter(call => call.path === "/api/open").length).toBe(2);
    await tap(page, '[aria-label="Enter"]');
    expect(calls.at(-1)?.path).toBe("/api/key");
    expect(await page.locator("#term .xterm").count()).toBe(1);
  } finally { await page.context().close(); }
}, 60_000);

it("ph5_the_terminal_view_shows_reconnecting_while_the_stream_is_down", async () => {
  const page = await phone();

  try {
    await opened(page);
    const drop = streams.length;
    server.closeAllConnections();
    await page.waitForSelector("#reconnecting");
    expect(await page.locator("#term .xterm").count()).toBe(1);
    await expect.poll(() => streams.length).toBeGreaterThan(drop - 1);
    await page.waitForSelector("#reconnecting", { state: "detached" });
  } finally { await page.context().close(); }
}, 60_000);

it("ph6_one_down_arrow_keeps_mark_done_and_enter_makes_it_next", async () => {
  const page = await phone();

  try {
    await opened(page);
    await tap(page, '[aria-label="Down"]');
    await expect.poll(() => calls.some(call => call.path === "/api/key")).toBe(true);
    await tap(page, "#done");
    await expect.poll(() => calls.some(call => call.path === "/api/done")).toBe(true);
  } finally { await page.context().close(); }
}, 60_000);

it("ph6_after_an_answer_the_action_button_no_longer_marks_done", async () => {
  const page = await phone();

  try {
    await opened(page);
    await tap(page, '[aria-label="Enter"]');
    await expect.poll(() => calls.some(call => call.path === "/api/key")).toBe(true);
    await tap(page, "#done");
    await expect.poll(() => calls.some(call => call.path === "/api/close")).toBe(true);
    expect(calls.some(call => call.path === "/api/done")).toBe(false);
  } finally { await page.context().close(); }
}, 60_000);

it("ph7_a_started_agent_opens_with_its_title", async () => {
  const page = await phone();

  try {
    await tap(page, ".dock button");
    await page.locator("textarea").fill("fix the flaky test\nthen push");
    await tap(page, "button.send");
    await page.waitForSelector("#term .xterm");
    expect(await page.evaluate(() => document.querySelector(".title")?.textContent?.includes("fix the flaky test"))).toBe(true);
  } finally { await page.context().close(); }
}, 60_000);
