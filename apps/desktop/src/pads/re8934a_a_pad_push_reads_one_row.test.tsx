import { cleanup } from "@solidjs/testing-library";
import { afterEach, describe, expect, it } from "vitest";
import { openLists, padRow } from "../testing/rowPatchRig";

afterEach(cleanup);

describe("re8934a a push reads one row, never the list (Pads)", () => {
  it("re8934a_a_pad_push_reads_one_row", async () => {
    const rig = await openLists([padRow("a"), padRow("b"), padRow("c")], []);
    const lists = rig.count("pad.list");

    rig.padStore.pads = rig.padStore.pads.map(pad => pad.name === "b" ? { ...pad, revision: 2, text: "new" } : pad);
    rig.push({ name: "pad.changed", data: { name: "b" } });
    rig.push({ name: "pad.changed", data: { name: "b" } });
    await rig.pads.settled();

    expect(rig.count("pad.get")).toBe(1);
    expect(rig.count("pad.list")).toBe(lists);
    expect(rig.pads.pads().map(pad => [pad.name, pad.revision])).toEqual([["a", 1], ["b", 2], ["c", 1]]);

    rig.padStore.pads = rig.padStore.pads.filter(pad => pad.name !== "a");
    rig.push({ name: "pad.deleted", data: { name: "a" } });
    await rig.pads.settled();

    expect(rig.pads.pads().map(pad => pad.name)).toEqual(["b", "c"]);
    expect(rig.count("pad.get")).toBe(1);
    expect(rig.count("pad.list")).toBe(lists);
  });
});
