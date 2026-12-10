import { cleanup, fireEvent, render, waitFor } from "@solidjs/testing-library";
import { afterEach, expect, it } from "vitest";
import { mountAskBar, input } from "../ask/askFixture";
import { ConnectedProjectContext } from "../state/connectedProject";
import PadRichEditor from "../pads/PadRichEditor";
import { ToastHost } from "../testing/toastHost";

Range.prototype.getClientRects ??= () => document.body.getClientRects();

Range.prototype.getBoundingClientRect ??= () => new DOMRect();

afterEach(cleanup);

const body = "`````toy\nagent: docs\nmodel: retry\ntitle: tries\nattempts: 4 | 1..8\nwait: 100 | 50..2000\n`````\n";

// The Todo body's own mount (`todos/EditableText.tsx`): `item="todo"` with its field label.
it("ty3_a_todo_body_draws_a_toy_and_use_these_fills_the_ask_bar", async () => {
  const mounted = await mountAskBar();
  let changed = 0;

  render(() => <ToastHost><ConnectedProjectContext value={mounted.connected}>
    <PadRichEditor item="todo" label="Body" text={body} readonly={false} autofocus={false} onChange={() => { changed++; }} onText={() => {}} onBlur={() => {}} onReady={() => {}} />
  </ConnectedProjectContext></ToastHost>);
  await waitFor(() => expect(document.querySelector(".toy-use")).not.toBeNull());

  fireEvent.click(document.querySelector(".toy-use") ?? document.body);

  await waitFor(() => expect(input()?.value).toMatch(/^@docs set tries: attempts 4, wait 100/));
  expect(changed).toBe(0);
});
