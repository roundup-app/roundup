import { cleanup, fireEvent, render, screen, waitFor, within } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import { AppSettings } from "./AppSettings";
import { appSettings } from "./preferences";
import { connectProject } from "../state/connectedProject";
import { createFakeApp } from "../testing/fakeApp";
import { ToastHost } from "../testing/toastHost";

afterEach(() => { cleanup(); localStorage.clear(); });

it("u6372f_links_header_defaults_on_and_the_choice_rides_every_open_tab", async () => {
  const app = createFakeApp();
  const connected = await connectProject(app, { name: "p", path: "/p" }, () => false, () => 0);

  render(() => <ToastHost><AppSettings app={app} project={() => "/p"} /></ToastHost>);
  window.dispatchEvent(new Event("open-app-settings"));
  fireEvent.click(await screen.findByRole("tab", { name: "Editor" }));
  const panel = within(await screen.findByLabelText("Editor", { selector: '[role="tabpanel"]' }));
  const row = await waitFor(() => panel.getByRole("switch", { name: "Links header" }));

  expect(row.closest(".app-switch")!.querySelector(".app-switch-track")!.hasAttribute("data-checked")).toBe(true);
  expect(panel.getByText("Show each Agent's links above its Terminal.")).toBeTruthy();
  await waitFor(() => expect(app.calls.filter(call => call.method === "agent.linksHeader").map(call => call.params)).toEqual([{ on: true }]));

  fireEvent.click(row);
  await waitFor(() => expect(appSettings().linksHeader).toBe(false));
  expect(JSON.parse(localStorage.getItem("roundup:app-settings")!)).toEqual({ linksHeader: false });
  await waitFor(() => expect(app.calls.filter(call => call.method === "agent.linksHeader").map(call => call.params)).toEqual([{ on: true }, { on: false }]));
  connected.stopTerminalScheme();
});
