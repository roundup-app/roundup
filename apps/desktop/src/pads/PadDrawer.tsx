import { lazyOnIdle } from "../app/idleChunks";

// The Pad's source, draft recovery and editor mount only when a Pad is opened.
export const PadDrawer = lazyOnIdle("pad.drawer", () => import("./PadContent").then(module => module.PadDrawer));

export const PadHost = lazyOnIdle("pad.host", () => import("./PadContent").then(module => module.PadHost));
