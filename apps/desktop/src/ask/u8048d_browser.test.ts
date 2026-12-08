import { afterAll, it } from "vitest";
import { openLane, type LaneBrowser } from "../todos/laneBrowser";
import { captureDir } from "../testing/captures";

const lanes: LaneBrowser[] = [];

afterAll(async () => { await Promise.all(lanes.map(lane => lane.close())); }, 180_000);

const earlier = "Review the header sketch and compare the Rail rows against the spec for every viewport the App supports, then list what moved";

it.skipIf(!captureDir("U8048d")).each([1512, 388])("u8048d_the_guess_and_the_ghost_are_captured_at_%s", async width => {
  const lane = await openLane(width, "dark", `u8048d-${width}`);

  lanes.push(lane);
  await lane.until("!!window.__fake && !!document.querySelector('.rail-scroll')");
  await lane.evaluate(`(() => {
    const app = window.__fake.app;
    app.handlers['ask.guess'] = () => ({ text: "Review PR 8026's header sketch" });
    app.emit({ actor: { kind: 'user', id: 'you', parent: null }, name: 'ask.changed', data: { ask: { id: 'earlier', at: 1n, text: ${JSON.stringify(earlier)}, parts: [{ text: ${JSON.stringify(earlier)}, placement: { kind: 'unclear', question: '', candidates: [] }, state: 'dropped' }] } } });
    return true;
  })()`);
  await lane.openAsk();
  await lane.until("document.querySelector('.ask-input').placeholder.startsWith('Review PR')");
  await lane.capture("U8048d", "guess");
  await lane.browser("type", ".ask-input", "Review the");
  await lane.until("!!document.querySelector('.ask-ghost')");
  await lane.capture("U8048d", "ghost");
  await lane.browser("type", ".ask-input", " header sketch and compare the Rail rows against");
  await lane.until("!!document.querySelector('.ask-ghost')");
  await lane.capture("U8048d", "wrapped");
}, 180_000);
