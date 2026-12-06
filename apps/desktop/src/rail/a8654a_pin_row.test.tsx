import { cleanup, fireEvent, screen, within } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import type { Pin } from "@contracts/agent/Pin";
import type { PinCheck } from "@contracts/agent/PinCheck";
import { agent } from "../testing/nodes";
import { mountRail, rowOf, settled } from "./railFixture";

afterEach(cleanup);

const pin: Pin = { facts: ["one", "two", "three"] };

const mount = (checks?: PinCheck[], withPin: Pin | undefined = pin) =>
  mountRail([agent("a", "idle", "ready", { ...withPin && { pin: withPin }, ...checks && { pin_checks: checks } }), agent("b", "idle", "ready")], [], () => null, () => false, { drawer: true });

const labels = (id: string) => [...rowOf(id).querySelectorAll(".pin-mark")].map(mark => mark.getAttribute("aria-label"));

const aside = () => {
  const found = document.querySelector<HTMLElement>(".drawer");

  if (!found) throw new Error("no Drawer mounted");

  return found;
};

const isOpen = () => aside().getAttribute("data-open") === "true";

const headings = () => [...aside().querySelectorAll(".pin-panel h2")].map(heading => heading.textContent);

const noAlert = () => screen.queryAllByRole("alert").every(alert => alert.textContent === "");

it("a8654a_a_pinned_row_shows_the_pin_and_its_count", async () => {
  await mount();
  expect(labels("a")).toEqual(["Pinned"]);
  expect(labels("b")).toEqual([]);
  cleanup();
  await mount([{ fact: 1, kind: "drifted" }], { facts: ["only"] });
  expect(labels("a")).toEqual(["Pinned: 1 fact"]);
});

it("a8654a_a_drift_changes_no_count_and_adds_no_mark", async () => {
  await mount([{ fact: 1, kind: "drifted", note: "built it" }, { fact: 2, kind: "held", note: "built", fixed: true }]);
  expect(labels("a")).toEqual(["Pinned: 2 facts"]);
  expect(rowOf("a").querySelectorAll(".pin-mark")).toHaveLength(1);
  expect(noAlert()).toBe(true);
});

it("a8654a_a_click_opens_the_panel_and_a_second_click_esc_or_close_closes_it", async () => {
  await mount();

  const button = () => within(rowOf("a")).getByRole("button", { name: /Pinned/ });

  button().focus();
  await fireEvent.click(button());
  await settled();
  expect(headings()).toEqual(["a"]);
  expect(isOpen()).toBe(true);

  await fireEvent.click(button());
  await settled();
  expect(isOpen()).toBe(false);

  await fireEvent.click(button());
  await settled();
  expect(isOpen()).toBe(true);
  await fireEvent.click(within(aside()).getByRole("button", { name: "Close" }));
  await settled();
  expect(isOpen()).toBe(false);

  await fireEvent.click(button());
  await settled();
  await fireEvent.keyDown(document.body, { key: "Escape" });
  await settled();
  expect(isOpen()).toBe(false);
  expect(noAlert()).toBe(true);
});
