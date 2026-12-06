import { makeEventListener } from "@solid-primitives/event-listener";
import { createContext, createSignal, type Accessor } from "solid-js";

const ENTER = 13;

export type Writing = {
  /** U8668a: true from the first key a Terminal sends to its program after its last Enter, until Enter, a selection change or roundup going away. */
  active: Accessor<boolean>;
  /** The bytes a Terminal just sent to its program for a key the user pressed. */
  typed(bytes: Uint8Array): void;
  /** The Rail's selection changed. */
  switched(): void;
};

/** U8668a to U8668c: whether the user is in the middle of a prompt. `inFront` is U413's test; the window's blur and visibility events end writing when it turns false. */
export const createWriting = (inFront: () => boolean): Writing => {
  const [active, setActive] = createSignal(false);
  const away = () => { if (!inFront()) setActive(false); };

  makeEventListener(window, "blur", away);
  makeEventListener(document, "visibilitychange", away);

  return {
    active,
    typed: bytes => {
      if (bytes.length > 0) setActive(!bytes.includes(ENTER));
    },
    switched: () => setActive(false),
  };
};

export const WritingContext = createContext<Writing | null>(null);
