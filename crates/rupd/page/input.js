// PH5: typed text and the key row reach the open Terminal; nothing is sent, or queued, while the connection is down.

const KEYS = ["Esc", "Tab", "Up", "Down", "Left", "Right", "Ctrl-C", "Enter"];

const LABELS = { "Ctrl-C": "^C", Up: "↑", Down: "↓", Left: "←", Right: "→" };

export function createInput(send, connected) {
  return {
    key(name) {
      if (!connected()) return false;
      send("/api/key", { name });

      return true;
    },
    text(text) {
      if (!connected() || !text) return false;
      send("/api/write", { text });

      return true;
    },
  };
}

/** Typed text and Enter answer the Agent; the arrows, Tab, Esc and Ctrl-C only move or stop. */
export function isAnswer(path, body) {
  return path === "/api/key" ? body.name === "Enter" : path === "/api/write" && !body.text.startsWith("\x1b");
}

/** The key row: its buttons never take focus, so the keyboard stays up. */
export function keyRow(document, input) {
  const row = document.createElement("div");
  row.className = "keys";

  for (const name of KEYS) {
    const button = document.createElement("button");
    button.type = "button";
    button.tabIndex = -1;
    button.textContent = LABELS[name] ?? name;
    button.setAttribute("aria-label", name);

    for (const type of ["mousedown", "pointerdown", "touchstart"]) button.addEventListener(type, event => event.preventDefault());
    button.addEventListener("click", () => input.key(name));
    row.append(button);
  }

  return row;
}
