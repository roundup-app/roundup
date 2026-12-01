// The Phone page: the list, the live Terminal with its key row, and Start.
import { Terminal } from "./vendor/xterm.mjs";
import { FitAddon } from "./vendor/addon-fit.mjs";
import { createState } from "./state.js";
import { createInput, keyRow } from "./input.js";
import { createDraft } from "./draft.js";

const app = document.getElementById("app");

const model = createState();

const draft = createDraft();

let events;

let term;

let terminalId = "";

let sheet = false;

let undo = null;

async function call(path, body) {
  const response = await fetch(path, {
    method: body === undefined ? "GET" : "POST",
    credentials: "same-origin",
    headers: body === undefined ? {} : { "content-type": "application/json" },
    body: body === undefined ? undefined : JSON.stringify(body),
  });

  if (!response.ok) throw new Error(String(response.status));

  return response.status === 204 ? null : response.json();
}

const input = createInput((path, body) => call(path, body).catch(() => {}), () => model.state.connected);

function el(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);

  return node;
}

function minutes(ms) {
  const m = Math.max(0, Math.round(ms / 60000));

  return m < 1 ? "just now" : m < 60 ? `${m} min` : `${Math.floor(m / 60)} h ${m % 60} min`;
}

async function refresh() {
  model.listing(await call("/api/list"));
  render();
}

function connect() {
  events = new EventSource("/api/events");
  events.onopen = () => {
    model.connection(true);
    refresh().catch(() => {});
  };

  events.onerror = () => {
    model.connection(false);
    render();
  };

  events.addEventListener("list", () => refresh().catch(() => {}));
  events.addEventListener("output", event => {
    const { id, data } = JSON.parse(event.data);

    if (term && id === terminalId) term.write(Uint8Array.from(atob(data), c => c.charCodeAt(0)));
  });
  events.addEventListener("ended", event => {
    leaveTerminal();
    model.ended(JSON.parse(event.data).message);
    render();
  });
}

function leaveTerminal() {
  term?.dispose();
  term = undefined;
  terminalId = "";
}

async function back() {
  await call("/api/close", {}).catch(() => {});
  leaveTerminal();
  model.close();
  await refresh().catch(() => {});
}

/** The Terminal takes the phone's columns once; the keyboard never resizes it. */
function mount(container) {
  const fit = new FitAddon();
  term = new Terminal({ fontSize: 13, scrollback: 0, disableStdin: false });
  term.loadAddon(fit);
  term.open(container);
  term.onData(data => input.text(data));
  const size = fit.proposeDimensions() ?? { cols: 40, rows: 20 };
  term.resize(size.cols, size.rows);

  return size;
}

async function openAgent(id) {
  model.open(id);
  render();
  const size = mount(document.getElementById("term"));

  try {
    terminalId = (await call("/api/open", { id, ...size })).terminal;
  } catch {
    await back();
  }
}

async function markDone(id) {
  await call("/api/done", { id });
  undo = id;
  await refresh();
  setTimeout(() => {
    if (undo === id) {
      undo = null;
      render();
    }
  }, 6000);
}

function swipeable(row, id) {
  let start = null;
  row.addEventListener("pointerdown", event => (start = event.clientX));
  row.addEventListener("pointermove", event => {
    if (start !== null) row.style.transform = `translateX(${Math.min(0, event.clientX - start)}px)`;
  });

  const end = event => {
    if (start === null) return;
    const dx = event.clientX - start;
    start = null;
    row.style.transform = "";

    if (dx < -80) markDone(id).catch(() => {});
  };

  row.addEventListener("pointerup", end);
  row.addEventListener("pointercancel", () => {
    start = null;
    row.style.transform = "";
  });
}

function listView() {
  const nodes = [];

  if (!model.state.connected) nodes.push(el("div", { className: "banner", role: "status" }, "Reconnecting…"));

  if (model.empty()) {
    const last = model.state.listing.last_answer;
    nodes.push(
      el(
        "div",
        { className: "empty" },
        el("h1", {}, "Nothing needs you"),
        ...model.working().map(w => el("p", {}, `${w.project}: ${w.count} working`)),
        last ? el("p", {}, `Last answer: ${last.name}`) : "",
      ),
    );
  }

  for (const group of model.groups()) {
    nodes.push(el("h2", {}, group.project));

    for (const row of group.rows) {
      const button = el("button", { className: "row", type: "button" }, el("span", {}, row.name), el("small", {}, `${row.label} · ${minutes(row.waited_ms)}`));
      button.onclick = () => openAgent(row.id);
      swipeable(button, row.id);
      nodes.push(button);
    }
  }

  if (undo) {
    const undoButton = el("button", { type: "button" }, "Undo");
    undoButton.onclick = async () => {
      await call("/api/undo", { id: undo });
      undo = null;
      await refresh();
    };

    nodes.push(el("div", { className: "banner", role: "status" }, "Marked done ", undoButton));
  }

  const start = el("button", { type: "button" }, "Start");
  start.onclick = () => {
    sheet = true;
    render();
  };

  nodes.push(el("div", { className: "dock" }, start));

  return nodes;
}

function sheetView() {
  const select = el("select", { "aria-label": "Project" }, ...model.state.listing.projects.map(g => el("option", { value: g.project }, g.project)));

  if (!draft.project() && select.options.length) draft.pick(select.options[0].value);
  select.value = draft.project();
  select.onchange = () => draft.pick(select.value);
  const area = el("textarea", { placeholder: "What should the Agent do?", value: draft.prompt() });
  area.oninput = () => draft.set(area.value);
  const send = el("button", { type: "button" }, "Send");
  send.onclick = async () => {
    if (!draft.project() || !draft.prompt().trim()) return;
    sheet = false;
    model.open("");
    render();
    const size = mount(document.getElementById("term"));

    try {
      await draft.send(async (project, prompt) => {
        const started = await call("/api/start", { project, prompt, ...size });
        terminalId = started.terminal;
        model.state.open = started.id;
      });
    } catch {
      sheet = true;
      leaveTerminal();
      model.close();
      render();
    }
  };

  const cancel = el("button", { type: "button" }, "Cancel");
  cancel.onclick = () => {
    sheet = false;
    render();
  };

  return [el("div", { className: "sheet" }, select, area, send, cancel)];
}

function terminalView() {
  const bar = el("div", { className: "bar" });
  const backButton = el("button", { type: "button" }, "Back");
  backButton.onclick = back;
  const done = el("button", { type: "button", className: "grow" }, model.markLabel());
  done.onclick = async () => {
    if (model.state.answered) {
      const next = model.next();
      await back();

      if (next) openAgent(next);
    } else {
      await markDone(model.state.open).catch(() => {});
      await back();
    }
  };

  bar.append(backButton, done);
  const nodes = [bar];

  if (!model.state.connected) nodes.push(el("div", { className: "banner", role: "status" }, "Reconnecting…"));
  nodes.push(el("div", { className: "term", id: "term" }), keyRow(document, input));

  return nodes;
}

function render() {
  if (model.state.view === "terminal" && term) return;

  if (model.state.view === "ended") {
    const ok = el("button", { type: "button" }, "OK");
    ok.onclick = () => {
      model.close();
      render();
    };

    app.replaceChildren(el("div", { className: "empty" }, el("h1", {}, model.state.ended), ok));

    return;
  }

  app.replaceChildren(...(model.state.view === "terminal" ? terminalView() : sheet ? sheetView() : listView()));
}

connect();
