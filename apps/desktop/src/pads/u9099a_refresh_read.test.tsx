import { cleanup, fireEvent, waitFor } from "@solidjs/testing-library";
import { afterEach, describe, expect, it } from "vitest";
import { AGENT, openPad, openShelf, padOf } from "./padsFixture";
import { USER } from "../testing/nodes";
import type { Touch } from "@contracts/Touch";

afterEach(cleanup);

const touch = (actor: Touch["actor"], verb: Touch["verb"], at: number): Touch => ({ actor, verb, item: "pad:auth-notes", at });

/** The Daemon logs a user's read Touch on every `pad.read`, as the real one does. */
const openLogged = async () => {
  const pad = { ...padOf("auth-notes", AGENT, "v1"), revision: 1 };
  const shelf = await openShelf([pad], false, false, "/p", { read: { [pad.incarnation]: "1" } });
  const read = shelf.app.handlers["pad.read"];
  let clock = Date.now();
  const reads: { touch?: boolean }[] = [];

  if (!read) throw new Error("no pad.read handler");

  shelf.app.handlers["pad.read"] = (params) => {
    reads.push(params);

    if (params.touch !== false) shelf.state.history.push(touch(USER, "read", ++clock));

    return read(params);
  };

  shelf.state.history.push(touch(AGENT, "wrote", ++clock));
  await openPad("auth-notes");
  await waitFor(() => expect(document.querySelector(".item-drawer-footer")?.textContent).toMatch(/wrote/));

  const change = () => {
    shelf.state.pads = [{ ...pad, text: "v2", revision: 2 }];
    shelf.state.history.push(touch(AGENT, "wrote", ++clock));
    shelf.app.emit({ actor: AGENT, name: "pad.changed", data: { name: "auth-notes" } });
  };

  return { ...shelf, pad, change, reads };
};

describe("u9099a a Pad refresh's read Touch", () => {
  it("u9099a_a_refresh_read_never_shows_as_you_read", async () => {
    const { calls, change, reads } = await openLogged();
    const before = calls().length;
    const readsBefore = reads.length;

    change();
    await waitFor(() => expect(calls().slice(before)).toContain("provenance.history"));
    await waitFor(() => expect(calls().slice(before)).toContain("pad.list"));

    expect(reads.slice(readsBefore)).not.toHaveLength(0);
    expect(reads.slice(readsBefore).every(params => params.touch === false)).toBe(true);
    await waitFor(() => expect(document.querySelector(".item-drawer-footer")?.textContent).toMatch(/wrote/));

    expect(document.querySelector(".item-drawer-footer")?.textContent).not.toMatch(/you read/);
  });

  it("u9099a_a_refresh_read_leaves_the_unread_mark_alone", async () => {
    const { change, pad } = await openLogged();

    change();
    await waitFor(() => expect(document.querySelector(".item-drawer-footer")?.textContent).toMatch(/wrote/));
    const fold = document.querySelector(".pad-fold");

    if (!fold) throw new Error("no fold");

    fireEvent.click(fold);
    await waitFor(() => expect(document.querySelector(`[data-pad="${pad.name}"]`)).not.toBeNull());

    expect(document.querySelectorAll('.pad-mark[data-mark="changed"]')).toHaveLength(0);
  });
});
