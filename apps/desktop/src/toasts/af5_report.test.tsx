import { cleanup, fireEvent, render, screen, waitFor } from "@solidjs/testing-library";
import { flush } from "solid-js";
import { afterEach, expect, it } from "vitest";
import { requested, takeRequest } from "../feedback/request";
import { createMessageToast, ToastQueueContext } from "../ink/messageToast";
import { createToastQueue } from "./queue";
import { Toasts } from "./Toasts";

afterEach(() => {
  cleanup();
  takeRequest();
});

const report = () => screen.findByRole("button", { name: "Report…" });

it("af5_every_error_toast_offers_report", async () => {
  const queue = createToastQueue(() => true, () => {});

  render(() => <ToastQueueContext value={queue}><Toasts queue={queue} /></ToastQueueContext>);
  queue.toast.show({ id: "k", label: "Disk full", name: "Disk full", content: "", type: "error" });
  flush();
  fireEvent.click(await report());
  await waitFor(() => expect(requested()?.seed).toEqual({ kind: "error", text: "Disk full" }));
  expect(screen.getByRole("button", { name: /Disk full/ })).toBeTruthy();
  queue.toast.remove();
  queue.toast.show({ id: "d", label: "Saved", name: "Saved", content: "" });
  flush();
  await screen.findByRole("button", { name: /Saved/ });
  expect(screen.queryAllByRole("button", { name: "Report…" }).length).toBe(0);
});

it("af5_a_message_card_offers_report", async () => {
  const queue = createToastQueue(() => true, () => {});

  render(() => {
    createMessageToast({ started: true, message: "Terminal stopped: exit 1", dismiss: () => {} }, queue);

    return <ToastQueueContext value={queue}><Toasts queue={queue} /></ToastQueueContext>;
  });
  fireEvent.click(await report());
  await waitFor(() => expect(requested()?.seed).toEqual({ kind: "error", text: "Terminal stopped: exit 1" }));
});
