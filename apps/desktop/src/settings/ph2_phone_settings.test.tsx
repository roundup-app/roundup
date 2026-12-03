import { cleanup, fireEvent, render, screen, waitFor, within } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import type { PhoneSession } from "@contracts/phone/PhoneSession";
import { AppSettings } from "./AppSettings";
import { createFakeApp } from "../testing/fakeApp";
import { connectEvents } from "../app/events";
import { ToastHost } from "../testing/toastHost";
import { RpcError } from "../app/seam";
import type { ConnectedProject } from "../state/connectedProject";

afterEach(cleanup);

const actor = { kind: "user", id: "user", parent: null } as const;

const ana: PhoneSession = { id: 1, name: "Ana's iPhone", open: { agent: "a", name: "alpha" }, last_seen_secs: 5 };

const bo: PhoneSession = { id: 2, name: "Bo's iPhone", open: null, last_seen_secs: 400 };

const open = async (on: boolean) => {
  const app = createFakeApp();
  let switchOn = on;
  let phones = [ana];

  app.handlers["phone.state"] = () => ({ on: switchOn });
  app.handlers["phone.setOn"] = params => {
    switchOn = params.on;

    return null;
  };

  app.handlers["phone.list"] = () => phones;
  app.handlers["phone.signOut"] = params => {
    phones = phones.filter(phone => phone.id !== params.id);

    return null;
  };

  app.handlers["phone.add"] = () => ({ certificate_url: "http://192.168.1.2:8080/ca.pem", sign_in_code: "c0de", sign_in_url: "https://192.168.1.2:8443/in#c0de", fingerprint: "AA:BB" });
  const events = await connectEvents(app);

  // SAFETY: the pane reads only `events` of the connection.
  const connection = { events } as ConnectedProject;

  render(() => <ToastHost><AppSettings app={app} project={() => "/p"} connectionOf={() => connection} /></ToastHost>);
  await Promise.resolve();
  window.dispatchEvent(new Event("open-app-settings"));
  fireEvent.click(await screen.findByRole("tab", { name: "Phone" }));

  return { app, change: (next: PhoneSession[]) => {
    phones = next;
    app.emit({ name: "phone.changed", actor });
  } };
};

const setOnCalls = (app: Awaited<ReturnType<typeof open>>["app"]) => app.calls.filter(call => call.method === "phone.setOn").map(call => call.params);

it("ph1_the_switch_reads_and_sets_phone_state", async () => {
  const { app } = await open(false);
  const toggle = await screen.findByRole("switch", { name: "Answer from your phone" });

  expect(toggle.getAttribute("aria-checked")).toBe("false");
  fireEvent.click(toggle);
  await waitFor(() => expect(setOnCalls(app)).toEqual([{ on: true }]));
});

it("ph2_settings_lists_phones_with_sign_out", async () => {
  const { app, change } = await open(true);
  const list = await screen.findByRole("list", { name: "Signed-in phones" });

  await waitFor(() => expect(within(list).getAllByRole("listitem")).toHaveLength(1));
  change([ana, bo]);
  await waitFor(() => expect(within(list).getAllByRole("listitem")).toHaveLength(2));

  fireEvent.click(within(list).getByRole("button", { name: "Sign out Ana's iPhone" }));
  await waitFor(() => expect(within(list).getAllByRole("listitem")).toHaveLength(1));
  expect(app.calls.filter(call => call.method === "phone.signOut").map(call => call.params)).toEqual([{ id: 1 }]);
});

it("ph2_add_a_phone_shows_the_certificate_code_then_the_sign_in_code", async () => {
  const { app } = await open(true);

  fireEvent.click(await screen.findByRole("button", { name: "Add a phone" }));
  const section = await screen.findByRole("region", { name: "Add a phone" });

  expect(within(section).getAllByRole("img")).toHaveLength(1);
  expect(within(section).getAllByRole("img").map(code => code.getAttribute("aria-label"))).toEqual(["Certificate QR code"]);
  fireEvent.click(within(section).getByRole("button", { name: "Certificate installed" }));
  expect(within(section).getAllByRole("img").map(code => code.getAttribute("aria-label"))).toEqual(["Sign in QR code"]);
  expect(app.calls.filter(call => call.method === "phone.add")).toHaveLength(1);
});

const failTurningOn = async (error: Error, sentence: string) => {
  const { app } = await open(false);

  app.handlers["phone.setOn"] = () => { throw error; };

  fireEvent.click(await screen.findByRole("switch", { name: "Answer from your phone" }));
  expect(await screen.findByText(sentence)).toBeTruthy();
  expect(screen.getByRole("switch", { name: "Answer from your phone" }).getAttribute("aria-checked")).toBe("false");
};

it("ph12_settings_shows_on_in_a_second_project", async () => {
  await open(true);

  expect((await screen.findByRole("switch", { name: "Answer from your phone" })).getAttribute("aria-checked")).toBe("true");
});

it("ph13_a_port_in_use_by_another_process_names_it_and_the_switch_stays_off", () => {
  const sentence = "Port 7443 is in use by Zoom. Quit it, then turn this on again.";

  return failTurningOn(new RpcError(-32603, sentence), sentence);
});

it("ph13_the_away_message_names_the_service", () => failTurningOn(new Error("ipc closed"), "roundup's background service isn't running. Restart roundup."));

it("ph13_each_cause_has_its_own_sentence_and_action", () => {
  const sentence = "Can't read /x/authority.key: bad. Delete it, then turn this on again.";

  return failTurningOn(new RpcError(-32603, sentence), sentence);
});

it("ph13_an_uncurated_service_error_shows_a_sentence_with_an_action", () => failTurningOn(new RpcError(-32601, "no handler for phone.list"), "roundup couldn't finish that. Close Settings, open it again, then retry."));
