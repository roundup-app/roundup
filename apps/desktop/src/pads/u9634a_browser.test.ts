import { expect, it } from "vitest";
import { browser, read, wait } from "../ui/tabsBrowser";
import { opened, openPad, source } from "./u5561aBrowser";

const chart = JSON.stringify({
  summary: "One state.",
  writtenBy: "pad-checker",
  rules: [],
  states: [{ id: "a", label: "Saved", values: {}, breaks: [] }],
  start: "a",
  steps: [],
});

const text = `${source}\n\n\`\`\`statechart\n${chart}\n\`\`\`\n`;

const blocks = ["details[data-pad-agents]", ".visual-statechart"];

it(
  "u9634a_a_selected_closed_fold_and_statechart_show_the_ring",
  { retry: 0, timeout: 90_000 },
  async () => {
    await opened("/harness.html?seed=tree-40");
    await wait(
      "!!window.__fake && !!document.querySelector('#shelf-tab-pads')",
    );
    await read(
      `window.__fake.app.rpc('pad.write', ${JSON.stringify({ name: "pad-3", text })})`,
    );

    if (
      await read(
        "document.querySelector('#shelf-tab-pads').getAttribute('aria-expanded') !== 'true'",
      )
    )
      await browser("click", "#shelf-tab-pads");
    await wait("!!document.querySelector('.pad-name')");
    await openPad(
      "!!document.querySelector('details[data-pad-agents] summary') && !!document.querySelector('.visual-statechart')",
    );

    const reports = [];

    for (const width of [1512, 388]) {
      await browser("set", "viewport", String(width), "950");
      reports.push(
        ...(await read<
          {
            selector: string;
            found: boolean;
            ring: boolean;
            contained: boolean;
            closed: boolean;
            same: boolean;
          }[]
        >(`(() => {
    const root = document.querySelector('.ProseMirror');
    const box = el => { const r = el.getBoundingClientRect(); return [r.x, r.y, r.width, r.height]; };
    return ${JSON.stringify(blocks)}.map(selector => {
      const inner = root.querySelector(selector);
      if (!inner) return { selector, found: false };
      let el = inner;
      while (el.parentElement !== root) el = el.parentElement;
      const before = JSON.stringify([box(el), el.nextElementSibling && box(el.nextElementSibling)]);
      el.classList.add('ProseMirror-selectednode');
      const s = getComputedStyle(el);
      const ring = s.outlineStyle !== 'none' && parseFloat(s.outlineWidth) > 0;
      const r = el.getBoundingClientRect();
      const ringBox = [r.left + parseFloat(s.outlineOffset), r.top + parseFloat(s.outlineOffset), r.right - parseFloat(s.outlineOffset), r.bottom - parseFloat(s.outlineOffset)];
      let contained = true;
      for (let p = el.parentElement; p; p = p.parentElement) {
        const o = getComputedStyle(p);
        if (o.overflowX === 'visible' && o.overflowY === 'visible') continue;
        const c = p.getBoundingClientRect();
        if (ringBox[0] < c.left || ringBox[1] < c.top || ringBox[2] > c.right || ringBox[3] > c.bottom) contained = false;
        if (p === root) break;
      }
      const same = JSON.stringify([box(el), el.nextElementSibling && box(el.nextElementSibling)]) === before;
      const closed = !inner.matches('details') || !inner.open;
      el.classList.remove('ProseMirror-selectednode');
      return { selector, found: true, ring, contained, closed, same };
    });
  })()`)),
      );
    }

    const failures = reports.flatMap((report) =>
      [
        ...(report.found ? [] : ["missing"]),
        ...(report.ring ? [] : ["no ring"]),
        ...(report.contained ? [] : ["ring clipped"]),
        ...(report.closed ? [] : ["fold opened"]),
        ...(report.same ? [] : ["box moved"]),
      ].map((failure) => `${report.selector}: ${failure}`),
    );

    // U9634a explicitly commissions this one painting guard (#9634).
    // oxlint-disable-next-line anti-slop/no-new-web-assertions
    expect(failures).toEqual([]);
  },
);
