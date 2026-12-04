// The Phone page: the list, the live Terminal with its key row, and Start.
import { Terminal } from "./vendor/xterm.mjs";
import { FitAddon } from "./vendor/addon-fit.mjs";
import { createOutput, createState } from "./state.js";
import { createInput, isAnswer, keyRow } from "./input.js";
import { createDraft } from "./draft.js";

const app = document.getElementById("app");

const model = createState();

const draft = createDraft();

let events;

let term;

const output = createOutput(bytes => term?.write(bytes));

let size = { cols: 40, rows: 20 };

let down = false;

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

const input = createInput(
  (path, body) =>
    call(path, body)
      .then(() => {
        if (!isAnswer(path, body)) return;
        model.answer();
        const done = document.getElementById("done");

        if (done) done.textContent = model.markLabel();
      })
      .catch(() => {}),
  () => model.state.connected,
);

function el(tag, props = {}, ...children) {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);

  return node;
}

function minutes(ms) {
  const m = Math.max(0, Math.round(ms / 60000));

  return m < 1 ? "just now" : m < 60 ? `${m} min` : m % 60 ? `${Math.floor(m / 60)} h ${m % 60} min` : `${m / 60} h`;
}

async function refresh() {
  model.listing(await call("/api/list"));
  render();
}

function connect() {
  events = new EventSource("/api/events");
  events.onopen = () => {
    model.connection(true);
    banner();
    refresh().catch(() => {});

    if (down) reopen();
    down = false;
  };

  events.onerror = () => {
    down = true;
    model.connection(false);
    banner();
    render();
  };

  events.addEventListener("list", () => refresh().catch(() => {}));
  events.addEventListener("output", event => {
    const { id, data } = JSON.parse(event.data);

    output.feed(id, Uint8Array.from(atob(data), c => c.charCodeAt(0)));
  });
  events.addEventListener("moved", () => reopen());
  events.addEventListener("ended", event => {
    leaveTerminal();
    model.ended(JSON.parse(event.data).message);
    render();
  });
}

/** The Terminal view is never redrawn while it is up, so its Reconnecting banner is kept by hand. */
function banner() {
  const shown = document.getElementById("reconnecting");
  const target = document.getElementById("term");

  if (!target) return;

  if (model.state.connected) shown?.remove();
  else if (!shown) target.before(el("div", { className: "banner", role: "status", id: "reconnecting" }, "Reconnecting…"));
}

/** The server forgot the phone's view (the stream dropped) or the Agent's Terminal changed: open it again. */
async function reopen() {
  const id = model.state.open;

  if (!id || !term) return;

  output.begin();
  term.reset();

  try {
    output.attach((await call("/api/open", { id, ...size })).terminal);
  } catch {
    await back();
  }
}

function leaveTerminal() {
  term?.dispose();
  term = undefined;
  output.leave();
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
  size = fit.proposeDimensions() ?? { cols: 40, rows: 20 };
  term.resize(size.cols, size.rows);
  container.addEventListener("click", () => term?.focus());
  term.focus();

  return size;
}

async function openAgent(id) {
  const info = model.find(id);
  model.open(id, info ? { name: info.name, sub: info.project } : { name: "", sub: "" });
  render();
  mount(document.getElementById("term"));
  output.begin();

  try {
    output.attach((await call("/api/open", { id, ...size })).terminal);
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
    if (start === null) return;
    row.classList.remove("snap");
    row.style.transform = `translateX(${Math.min(0, event.clientX - start)}px)`;
  });

  const end = event => {
    if (start === null) return;
    const dx = event.clientX - start;
    start = null;
    row.classList.add("snap");
    row.style.transform = "";

    if (dx < -80) markDone(id).catch(() => {});
  };

  row.addEventListener("pointerup", end);
  row.addEventListener("pointercancel", () => {
    start = null;
    row.classList.add("snap");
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
      const button = el("button", { className: "row", type: "button" }, el("span", { className: "name" }, row.name), el("span", { className: "wait" }, minutes(row.waited_ms)), el("span", { className: "status" }, row.label));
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

    nodes.push(el("div", { className: "banner", role: "status" }, el("span", {}, "Marked done"), undoButton));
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
  const area = el("textarea", { placeholder: "What should the Agent do?", value: draft.prompt(), spellcheck: false, autocapitalize: "off" });
  area.setAttribute("autocorrect", "off");
  area.oninput = () => draft.set(area.value);
  const send = el("button", { type: "button", className: "send" }, "Send");
  send.onclick = async () => {
    if (!draft.project() || !draft.prompt().trim()) return;
    sheet = false;
    model.open("", { name: draft.prompt().trim().split("\n")[0], sub: draft.project() });
    render();
    mount(document.getElementById("term"));
    output.begin();

    try {
      await draft.send(async (project, prompt) => {
        const started = await call("/api/start", { project, prompt, ...size });
        output.attach(started.terminal);
        model.state.open = started.id;
      });
    } catch {
      sheet = true;
      leaveTerminal();
      model.close();
      render();
    }
  };

  const cancel = el("button", { type: "button", className: "cancel" }, "Cancel");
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
  const done = el("button", { type: "button", className: "action", id: "done" }, model.markLabel());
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

  const info = model.find(model.state.open);
  const kept = model.state.title;
  const title = el("div", { className: "title" }, el("div", {}, info?.name ?? kept.name), el("div", { className: "sub" }, info ? `${info.project} · ${info.label} · ${minutes(info.waited_ms)}` : kept.sub));
  backButton.className = "action";
  bar.append(backButton, title, done);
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
