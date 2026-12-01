import { describe, expect, it } from "vitest";
import type { RailNode } from "@contracts/agent/RailNode";
import { doorTerminalId, isDoor } from "./doorNode";

describe("U8069b", () => {
  it("a Mode node with no terminal_id has no Door and no Terminal", () => {
    const mode: RailNode = { id: "hum", name: "hum", parent: null, order: 0, kind: "extension", state: "running", panel: true };

    expect(doorTerminalId(mode)).toBeNull();
    expect(isDoor(mode)).toBe(false);
  });
});
