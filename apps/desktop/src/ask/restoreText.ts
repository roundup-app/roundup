import { flush } from "solid-js";

/** U8047b: puts the exact text back in the field, caret at its end, when the field holds nothing newer. */
export const restoreText = (value: string, field: { text: () => string; setText: (value: string) => void; field: () => HTMLTextAreaElement | undefined; retain: () => void }): void => {
  if (field.text() !== "") return;

  field.setText(value);
  flush();
  field.field()?.focus({ preventScroll: true });
  field.field()?.setSelectionRange(value.length, value.length);
  field.retain();
};
