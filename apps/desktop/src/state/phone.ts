import { createSignal, onCleanup } from "solid-js";
import type { Accessor } from "solid-js";
import type { PhoneLook } from "@contracts/phone/PhoneLook";
import type { AppSeam } from "../app/seam";
import type { Events } from "../app/events";

/** PH8, PH9: which phones have an Agent's Terminal open and which nodes are hidden from phones, read on first sight and again on each `phone.changed`. */
export const createPhoneView = (app: AppSeam, events: Events, daemonExit: Accessor<unknown>) => {
  const [looking, setLooking] = createSignal<PhoneLook[]>([]);
  const [hidden, setHidden] = createSignal<ReadonlySet<string>>(new Set());
  let asked = false;

  // A failed read leaves the marks as they were; the next event reads again.
  const load = () => {
    void app.rpc("phone.looking", null).then(setLooking, () => {});
    void app.rpc("phone.hidden", null).then(list => setHidden(new Set(list)), () => {});
  };

  onCleanup(events.subscribe(event => { if (event.name === "phone.changed") load(); }));

  const read = () => {
    if (!asked && !daemonExit()) {
      asked = true;
      load();
    }
  };

  return {
    /** PH8: the phone that has this Agent's Terminal open, if any. */
    lookOf: (agent: string): PhoneLook | undefined => {
      read();

      return looking().find(look => look.agent === agent);
    },
    /** PH9: No phone access is set on this node itself. */
    hidden: (node: string): boolean => {
      read();

      return hidden().has(node);
    },
    disconnect: (phone: number) => app.rpc("phone.disconnect", { id: phone }),
    setHidden: (node: string, on: boolean) => app.rpc("phone.setHidden", { node, on }),
  };
};
