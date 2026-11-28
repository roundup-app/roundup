// A second Extension, written against the same interface: a form whose input value comes back in
// the click's `inputs` and is shown on the next panel.
const panel = (greeting) => ({
  root: "page",
  elements: {
    page: { kind: "stack", children: ["title", "greeting", "who", "greet"] },
    title: { kind: "heading", text: "Greeter" },
    greeting: { kind: "text", text: greeting },
    who: { kind: "input", label: "Who", name: "who" },
    greet: { kind: "button", label: "Greet", action: { name: "greeter.greet", args: {} } },
  },
});

export function register(on) {
  const show = (greeting) => on.show(panel(greeting)).catch(() => {});

  on("click", async (_$, click) => {
    await show(`Hello, ${click.inputs.who}`);
  });
  show("Nobody greeted yet");
}
