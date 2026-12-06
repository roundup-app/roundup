import { findTargets, openPrinted } from "./links";
import type { OpenTarget } from "../app/seam";

/** DB2: opens a box's link as a link in a Terminal does: one web link, or one path with no scheme; any other address, `javascript:` included, does not open. */
export const boxLinkOpener = (openTarget: (target: OpenTarget) => Promise<void>) => (link: string) => {
  const [found, ...rest] = findTargets(link);

  if (!found || rest.length > 0 || found.start !== 0 || found.end !== link.length) return null;

  if (found.printed.kind === "path" && /^[A-Za-z][A-Za-z0-9+.-]*:/.test(link)) return null;

  const { printed } = found;

  return () => openPrinted(openTarget, printed, []);
};
