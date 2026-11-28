import { beforeEach, expect, it, vi } from "vitest";

const engine = { animateLayout: vi.fn<FoldEngine["animateLayout"]>(), animate: vi.fn<FoldEngine["animate"]>() };

import type { FoldEngine } from "./fold";
import { rowMoves, slideRenamed } from "./renameSlide";

beforeEach(() => {
  engine.animateLayout.mockReset().mockImplementation((_scope, update) => update().then(() => ({ finished: Promise.resolve() })));
  engine.animate.mockReset();
});

const update = vi.fn(async () => {});

it("u8132d_a_renamed_pad_starts_one_layout_projection", async () => {
  const names = ["alpha", "beta", "gamma"];
  expect(rowMoves(names, "alpha", "zeta")).toBe(true);
  expect(rowMoves(names, "gamma", "aardvark")).toBe(true);
  expect(rowMoves(names, "beta", "bravo")).toBe(false);

  const scope = document.createElement("ul");

  await slideRenamed(scope, null, false, update, engine);
  expect(engine.animateLayout).toHaveBeenCalledOnce();
  expect(update).toHaveBeenCalledOnce();
});

it("u8132e_a_moved_row_lands_at_once_with_an_opacity_fade", async () => {
  const scope = document.createElement("ul");
  const row = document.createElement("li");
  scope.append(row);
  document.body.append(scope);

  await slideRenamed(scope, row, true, update, engine);
  expect(engine.animateLayout).not.toHaveBeenCalled();
  expect(engine.animate).toHaveBeenCalledOnce();
  scope.remove();
});
