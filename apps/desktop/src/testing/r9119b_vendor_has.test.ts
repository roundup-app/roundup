import postcss from "postcss";
import { expect, test } from "vitest";
import { cheapVendorHas } from "./vendorHas";

const run = async (css: string) => (await postcss([cheapVendorHas()]).process(css, { from: "/x/node_modules/@ui-sdk/core/dist/web.css" })).css;

test("r9119b_vendor_has drops unused widget selectors, keeps the rest and rewrites labelled controls", async () => {
  const out = await run(`
    :not([data-slot="field"]):has(> [data-slot="date-picker-input"] + [data-slot="date-picker-trigger"]), .keep:has(> svg) { display: flex }
    [data-slot="select-trigger"]:not(:has(> svg))::after { content: "" }
    :is(label, [data-slot="label"]):has(> :is([data-slot="checkbox"], [data-slot="radio"], [data-slot="switch"])) { gap: 1px }
    [data-slot="calendar-next"], [data-slot="select-trigger"]:hover { color: red }
    :is([data-slot="carousel-next"], [data-slot="pagination-next"]) { color: blue }
    :is([data-slot="button"], [data-slot="calendar-next"]) { color: green }
    :is([data-slot="file-input-item-remove"], [data-slot="toast-close"]):not(:has(svg))::before { content: "x" }
    :is([data-slot="pagination-next"], [data-slot="otp-input-slot"]):not(:has(:not(svg))) { a: b }
    & > [data-slot="file-input-trigger"] { c: d }
    [data-slot="combobox-trigger"]:not(:has(> svg))::after { e: f }
    [data-slot="resizable-panel"] { g: h }
    :has(> ui-combobox-input + ui-combobox-trigger) { display: flex }
  `);

  expect(out).not.toContain("date-picker");
  expect(out).not.toContain("file-input");
  expect(out).not.toContain("ui-combobox");
  expect(out).not.toContain("carousel");
  expect(out).not.toContain("combobox-trigger");
  expect(out).not.toContain("resizable");
  expect(out).not.toContain("[data-slot=\"calendar-next\"], ");
  expect(out).toContain('[data-slot="select-trigger"]:hover');
  expect(out).toContain(':is([data-slot="button"])');
  expect(out).toContain(".keep:has(> svg)");
  expect(out).toContain('[data-slot="select-trigger"]:not(:has(> svg))::after');
  expect(out).toContain(":is(.app-checkbox, .app-radio, .app-switch)");
  expect(out).toContain(':is([data-slot="toast-close"]):not(:has(svg))::before');
  expect(out).not.toContain(':has(> :is([data-slot="checkbox"]');
});

test("r9119b_vendor_has leaves App stylesheets alone", async () => {
  const css = ".x:has(> [data-slot=\"combobox-input\"]) { a: b }";
  expect((await postcss([cheapVendorHas()]).process(css, { from: "/app/src/x.css" })).css).toBe(css);
});
