/** T21, U3742: an Agent's comment shows its first line of text; markup, HTML comments and the `For Agents` fold never show. */
export const agentCommentLine = (body: string): string => {
  const parsed = new DOMParser().parseFromString(body, "text/html");
  parsed.querySelectorAll("details").forEach(fold => fold.remove());

  return (parsed.body.textContent ?? "").split("\n").map(line => line.trim()).find(line => line !== "") ?? "";
};
