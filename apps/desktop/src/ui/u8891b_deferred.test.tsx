import { cleanup, render, screen } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import { Deferred } from "./Deferred";

afterEach(cleanup);

it("u8891b_the_loading_fallback_holds_the_panels_minimum_box", async () => {
  let release: (value: string) => void = () => {};

  const pending = new Promise<string>(resolve => { release = resolve; });

  render(() => <Deferred label="Pads" onClose={() => {}} load={() => pending}>{name => <p>{name}</p>}</Deferred>);

  const slot = (await screen.findByRole("status")).closest(".deferred-panel");

  expect(slot).toBeTruthy();
  release("loaded pad");
  await screen.findByText("loaded pad");
  expect(screen.getByText("loaded pad").closest(".deferred-panel")).toBe(slot);
});
