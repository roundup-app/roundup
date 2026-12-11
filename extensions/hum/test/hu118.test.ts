import { describe, expect, it } from "vitest";
import { createIntake, type Intake } from "../src/intake.ts";

const url = (number: number) => `https://github.com/o/r/issues/${number}`;

const poll = async (bodies: string[]) => {
	const filed: string[] = [];
	let kept: Intake | undefined;

	const built = createIntake({
		gh: async (args) => (args[0] === "api" ? "owner\n" : JSON.stringify([{ number: 68, title: "Issue 68", body: "x", url: url(68), author: { login: "owner", is_bot: false } }])),
		enabled: async () => true,
		readyLabel: "hum:ready",
		ownerLogins: [],
		load: async () => kept,
		save: async (state) => void (kept = structuredClone(state)),
		file: async ({ title }) => filed.push(title) + 199,
		answer: async () => undefined,
		earlier: async () => bodies.map((body, at) => ({ id: 120 + at, body })),
	});

	await built.poll();

	return { filed, links: Object.values(kept?.links ?? {}).map((link) => [link.issue, link.todo]) };
};

describe("HU118", () => {
	it("hu118_a_mention_in_a_body_makes_no_link", async () => {
		const { filed, links } = await poll(["see issue #68", `first line\nsee issues/68 and ${url(68)}`]);

		expect(filed).toEqual(["Issue 68"]);
		expect(links).toEqual([[68, 200]]);
	});

	it("hu118_a_longer_issue_number_is_not_the_issue", async () => {
		const { filed, links } = await poll([url(680), url(6)]);

		expect(filed).toEqual(["Issue 68"]);
		expect(links).toEqual([[68, 200]]);
	});
});
