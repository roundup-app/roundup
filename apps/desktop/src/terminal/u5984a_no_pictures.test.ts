import { expect, it } from "vitest";
import { renderMarkdown } from "../plain/renderMarkdown";

it.each([
  "https://example.com/a.png",
  "http://example.com/a.png",
  "file:///etc/passwd.png",
  "/Users/other/secret.png",
  "../../secret.png",
])("u5984a_a_remote_or_foreign_path_is_not_loaded_%s", (source) => {
  const html = renderMarkdown(`![alt text](${source})`);

  expect(html).toContain("alt text");
  expect(html).not.toMatch(/<img|src=/);
});
