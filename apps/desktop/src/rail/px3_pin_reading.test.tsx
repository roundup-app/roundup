import { expect, it } from "vitest";
import { parseFact } from "./pinFacts";

const wanted = { said: "ship it fast", passedOver: "a queue", picked: "Picked the cache." };

it("px3_straight_and_curly_quotes_both_give_said", () => {
  expect(parseFact("Picked the cache. \"ship it fast\" Lost: a queue")).toEqual(wanted);
  expect(parseFact("Picked the cache. “ship it fast” Lost: a queue")).toEqual(wanted);
});

it("px3_lost_and_passed_over_both_give_the_passed_over_text", () => {
  expect(parseFact("Picked the cache. “ship it fast” Passed over: a queue")).toEqual(wanted);
  expect(parseFact("Picked the cache. “ship it fast” Lost: a queue").passedOver).toBe("a queue");
});
