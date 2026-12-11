import { cleanup, fireEvent, render, screen } from "@solidjs/testing-library";
import { createSignal } from "solid-js";
import { afterEach, expect, it, vi } from "vitest";
import { notices } from "../testing/notices";
import { connectProject, ConnectedProjectContext } from "../state/connectedProject";
import { createFakeApp } from "../testing/fakeApp";
import { OpenItem } from "./OpenItem";
import { ToastHost } from "../testing/toastHost";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

it.each(["read", "render"].flatMap(failure => ["retry", "switch"].map(action => ({ failure, action }))))("p3557c_failure_lifetime_open_item_$failure_$action", async ({ failure, action }) => {
  localStorage.clear();
  let fixed = false;
  const app = createFakeApp();
  const connected = await connectProject(app, { name: "p", path: "/p" }, () => true, () => 0);
  const draft = connected.drafts.edit({ surface: "orders", object: "other", recipient: "b" }, { ask: "  unfinished é\n雪  " }, null, "ordinary").draft;
  const [item, setItem] = createSignal("original");

  const open = async () => {
    if (item() === "original" && failure === "read" && !fixed) throw new Error("opening refused");

    return item();
  };

  render(() => <ToastHost><ConnectedProjectContext value={connected}>
    <OpenItem item={item()} read={open}>
      {value => {
        if (value === "original" && failure === "render" && !fixed) throw new Error("opening refused");

        return <p>{value}</p>;
      }}
    </OpenItem>
  </ConnectedProjectContext></ToastHost>);
  await screen.findByText("opening refused");

  if (action === "retry") {
    fixed = true;
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    await screen.findByText("original");
    expect(notices("alert")).toEqual([]);
  } else {
    setItem("next item");
    await screen.findByText("next item");
    expect(notices("alert")).toEqual([]);
  }

  expect(connected.drafts.list()).toEqual([draft]);
});
