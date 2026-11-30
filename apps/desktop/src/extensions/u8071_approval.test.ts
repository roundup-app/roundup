import { afterEach, expect, it } from "vitest";
import type { Capability } from "@contracts/extension/Capability";
import type { ExtensionCapabilities } from "@contracts/extension/ExtensionCapabilities";
import type { Event } from "@contracts/Event";
import type { NativeQuestion } from "../app/seam";
import { createFakeApp } from "../testing/fakeApp";
import { RpcError } from "../app/seam";
import { watchApprovals } from "./approval";

const stops: (() => void)[] = [];

afterEach(() => {
  stops.splice(0).forEach(stop => stop());
});

const listing = (dir: string, waiting: Capability[], name = dir, hasSwitch = false): ExtensionCapabilities => ({ dir, name, asked: waiting, granted: [], waiting, switch: hasSwitch });

let projects = 0;

// SAFETY: the watcher reads only `name`; the rest of the Event is never looked at.
const problem: Event = { name: "action.userChanged", actor: { kind: "user", id: "you" } } as Event;

const settle = () => new Promise(resolve => setTimeout(resolve, 0));

const harness = (list: () => ExtensionCapabilities[], answer: (question: NativeQuestion) => boolean, refuse?: string, isShown: () => boolean = () => true) => {
  const app = createFakeApp();
  const approvals: object[] = [];
  const failures: string[] = [];
  const listeners: ((event: Event) => void)[] = [];

  app.handlers["extension.capabilities"] = list;
  app.handlers["extension.approve"] = params => {
    approvals.push(params);

    if (refuse !== undefined) throw new RpcError(-32603, refuse);

    return null;
  };

  app.ask = async question => {
    app.questions.push(question);

    return answer(question);
  };

  const events = { subscribe: (listener: (event: Event) => void) => {
      listeners.push(listener);

      return () => {};
    },
  };

  const door = { app, events, project: { path: `/p${projects++}` } };

  const watch = watchApprovals(door, (name, line) => failures.push(`${name}: ${line}`), isShown);

  stops.push(watch);

  return { asked: app.questions, approvals, failures, settle, watch, refresh: async () => { listeners.forEach(each => each(problem)); await settle(); } };
};

it("u8071_one_waiting_extension_opens_one_ask_naming_its_folder_name_and_capabilities", async () => {
  const { asked } = harness(() => [listing("/ext/a", ["panel", "agents.settings"], "Alpha")], () => false);

  await settle();
  expect(asked).toHaveLength(1);
  expect(asked[0]?.message).toContain("/ext/a");
  expect(asked[0]?.message).toContain("Alpha");
  expect(asked[0]?.message).toContain("Show a panel in the middle of its own Mode");
  expect(asked[0]?.message).toContain("Start Agents with Claude Code settings, including a permission mode");
});

it("u8071_allow_makes_one_approval_call_with_the_folder_name_and_capabilities_shown", async () => {
  const { approvals } = harness(() => [listing("/ext/b", ["panel", "agents.place"], "Beta")], () => true);

  await settle();
  expect(approvals).toEqual([{ dir: "/ext/b", name: "Beta", uses: ["panel", "agents.place"] }]);
});

it("u8071_cancel_and_escape_make_no_approval_call", async () => {
  const { approvals, asked } = harness(() => [listing("/ext/c", ["panel"])], () => false);

  await settle();
  expect(asked).toHaveLength(1);
  expect(approvals).toEqual([]);
});

it("u8071_two_waiting_extensions_open_two_asks_one_after_the_other", async () => {
  let open = 0;
  let overlap = false;

  const { asked } = harness(() => [listing("/ext/d1", ["panel"]), listing("/ext/d2", ["panel"])], () => {
    open++;
    overlap ||= open > 1;
    open--;

    return false;
  });

  await settle();
  expect(asked.map(each => each.message)).toEqual([expect.stringContaining("/ext/d1"), expect.stringContaining("/ext/d2")]);
  expect(overlap).toBe(false);
});

it("u8071_an_extension_with_nothing_waiting_opens_no_ask", async () => {
  const { asked } = harness(() => [listing("/ext/e", [])], () => true);

  await settle();
  expect(asked).toEqual([]);
});

it("u8071_a_failed_approval_shows_its_message_and_grants_nothing", async () => {
  const answers = [true, false];
  const { failures, asked } = harness(() => [listing("/ext/f1", ["panel"], "F1"), listing("/ext/f2", ["panel"], "F2")], () => answers.shift() === true, "no such folder");

  await settle();
  expect(failures).toEqual([expect.stringContaining("no such folder")]);
  expect(asked).toHaveLength(2);
});

it("u8071_a_cancelled_set_is_not_asked_again_until_restart_but_a_new_set_is", async () => {
  let waiting: Capability[] = ["panel"];
  const { asked, refresh } = harness(() => [listing("/ext/g", waiting)], () => false);

  await settle();
  await refresh();
  expect(asked).toHaveLength(1);
  waiting = ["panel", "agents.place"];
  await refresh();
  expect(asked).toHaveLength(2);
});

it("u8071_an_extension_with_a_switch_opens_no_ask_on_or_off", async () => {
  const { asked, refresh } = harness(() => [listing("/ext/h", ["panel"], "H", true)], () => true);

  await settle();
  await refresh();
  expect(asked).toEqual([]);
});

it("u8071_a_project_whose_tab_is_not_shown_asks_nothing_until_it_is", async () => {
  let shown = false;
  const { asked, watch } = harness(() => [listing("/ext/i", ["panel"])], () => false, undefined, () => shown);

  await settle();
  expect(asked).toEqual([]);
  shown = true;
  watch.refresh();
  await settle();
  expect(asked).toHaveLength(1);
});
