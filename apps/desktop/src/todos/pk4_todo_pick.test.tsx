import { cleanup, fireEvent, render, waitFor } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import { mountAskBar, input } from "../ask/askFixture";
import { ConnectedProjectContext } from "../state/connectedProject";
import PadRichEditor from "../pads/PadRichEditor";
import type { PadEditorHandle } from "../pads/PadRichEditor";
import { ToastHost } from "../testing/toastHost";

Range.prototype.getClientRects ??= () => document.body.getClientRects();

Range.prototype.getBoundingClientRect ??= () => new DOMRect();

afterEach(cleanup);

const code = "````ts\nconst x = 1;\n````";

const body = `\`\`\`\`\`pick\nagent: docs\n--- Short\n${code}\n--- Long\n${code}\n\`\`\`\`\`\n`;

// The Todo body's own mount (`todos/EditableText.tsx`): `item="todo"` with its field label.
it("pk4_a_todo_body_draws_a_pick_block_and_a_pick_fills_the_ask_bar", async () => {
  const mounted = await mountAskBar();
  let editor: PadEditorHandle | undefined;
  let changed = 0;

  render(() => <ToastHost><ConnectedProjectContext value={mounted.connected}>
    <PadRichEditor item="todo" label="Body" text={body} readonly={false} autofocus={false} onChange={() => { changed++; }} onText={() => {}} onBlur={() => {}} onReady={(ready) => { editor = ready; }} />
  </ConnectedProjectContext></ToastHost>);
  await waitFor(() => expect(editor).toBeDefined());
  await waitFor(() => expect(document.querySelectorAll(".pick-option")).toHaveLength(2));

  const second = document.querySelectorAll<HTMLElement>(".pick-option")[1];

  if (!second) throw new Error("no second option");

  fireEvent.click(second);
  fireEvent.click(second);

  await waitFor(() => expect(input()?.value).toBe("@docs picked B: "));
  expect(editor?.getText()).toBe(body);
  expect(changed).toBe(0);
});
