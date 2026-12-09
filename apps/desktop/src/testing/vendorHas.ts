import type { Plugin } from "postcss";

const unusedWidget = /(?:data-slot="|ui-)(?:date-picker|combobox|otp-input|calendar|carousel|pagination|color-)/;

const labelledControl = /:is\(label,\s*\[data-slot="label"\]\):has\(\s*>\s*:is\(\[data-slot="checkbox"\],\s*\[data-slot="radio"\],\s*\[data-slot="switch"\]\)\s*\)/g;

const appControl = ":is(.app-checkbox, .app-radio, .app-switch):is(.app-checkbox, .app-radio, .app-switch)";

const hasArguments = (selector: string) => {
  const found: string[] = [];

  for (let at = selector.indexOf(":has("); at !== -1; at = selector.indexOf(":has(", at + 1)) {
    let depth = 0;
    let end = at + 4;

    for (; end < selector.length; end++) {
      if (selector[end] === "(") depth++;
      else if (selector[end] === ")" && --depth === 0) break;
    }

    found.push(selector.slice(at + 5, end));
  }

  return found;
};

/** R9119b: re-matching these vendor `:has()` selectors over the Todo drawer's 700 elements was about 20 ms of its first open's style recalc. The App renders ui-sdk's Command, never the dropped widgets' slots. */
export const cheapVendorHas = (): Plugin => ({
  postcssPlugin: "roundup-cheap-vendor-has",
  Once(root) {
    if (!root.source?.input.file?.includes("@ui-sdk/core")) return;

    root.walkRules(rule => {
      const kept = rule.selectors.filter(selector => !hasArguments(selector).some(argument => unusedWidget.test(argument))).map(selector => selector.replace(labelledControl, appControl));

      if (kept.length === 0) rule.remove();
      else rule.selectors = kept;
    });
  },
});
