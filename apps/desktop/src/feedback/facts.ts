import { copy } from "./copy";
import type { FeedbackReport } from "../app/seam";

/** U7210b: the versions line the dialog shows and the Daemon files under the text; herdr-core's part is left out when no core answered. */
export const versionsText = (
  facts: FeedbackReport["facts"] | null,
  herdrCore: string | undefined,
): string =>
  [
    facts
      ? `roundup ${facts.version} (${facts.commit || copy.noCommit})`
      : "roundup",
    herdrCore ? `herdr-core ${herdrCore}` : null,
    `macOS ${facts?.macos || copy.unknown}`,
  ]
    .filter(Boolean)
    .join(" · ");

const REPO = "https://github.com/roundup-app/roundup";

const CUT = "[…cut]";

const LIMIT = 6000;

/** AF6: the body cut to LIMIT encoded characters, ending in the marker when it was cut. */
const fitted = (body: string): string => {
  if (encodeURIComponent(body).length <= LIMIT) return body;

  let low = 0;
  let high = body.length;

  while (low < high) {
    const middle = Math.ceil((low + high) / 2);

    if (encodeURIComponent(whole(body, middle)).length <= LIMIT) low = middle;
    else high = middle - 1;
  }

  return whole(body, low);
};

/** The first `length` characters and the marker, never ending mid-pair. */
const whole = (body: string, length: number): string => {
  const end = /[\uD800-\uDBFF]/.test(body.charAt(length - 1)) ? length - 1 : length;

  return `${body.slice(0, end)}${CUT}`;
};

const issuePath = (issue: number): string => `${REPO}/issues/${issue}`;

const newIssueUrl = (title: string, body: string): string => `${REPO}/issues/new?title=${encodeURIComponent(title)}&body=${encodeURIComponent(body)}`;

/** AF6: the page the browser opens when `gh` cannot send: the new-Issue form with the text and versions filled in, or the matching Issue's page. */
export const browserUrl = (text: string, versions: string, issue: number | undefined): string => {
  if (issue !== undefined) return issuePath(issue);

  const title = [...(text.trim().split("\n")[0] ?? "")].slice(0, 70).join("");
  const body = fitted(`${text.trimEnd()}\n\n${versions}\n`);

  return newIssueUrl(title, body);
};
