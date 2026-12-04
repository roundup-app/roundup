import { expect, test } from "vitest";
import { requestKind } from "./realModel";

test("e8570_an_unmatched_one_shot_names_itself_on_the_first_try", () => {
  const named = requestKind({
    body: {
      messages: [
        { role: "system", content: "You place the user's Ask into Workstreams.\nmore" },
        { role: "user", content: [{ text: "[structured-output-enforce] You MUST call the StructuredOutput tool" }] },
      ],
    },
    response: { fixture: null, status: 503 },
  });

  expect(named).toContain("You place the user's Ask into Workstreams.");
  expect(named).toContain("retry of a one-shot");
});
