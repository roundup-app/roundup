import { existsSync, readdirSync, readFileSync } from "node:fs";
import { basename, join } from "node:path";
import { fileURLToPath } from "node:url";
import { z, ZodError } from "zod";
import { HumConfig, Kind } from "./schema.ts";
import type { Library } from "./run.ts";

const BUNDLED = fileURLToPath(new URL("../defaults", import.meta.url));

const parsed = <Out>(file: string, schema: z.ZodType<Out>): Out => {
	try {
		return schema.parse(JSON.parse(readFileSync(file, "utf8")));
	} catch (error) {
		const first = error instanceof ZodError ? error.issues[0] : undefined;
		const cause = first === undefined ? (error instanceof Error ? error.message : String(error)) : `${first.path.join(".") || "(file)"}: ${first.message}`;

		throw new Error(`${file}: ${cause}`, { cause: error });
	}
};

const filesIn = (dir: string, extension: string): [string, string][] =>
	existsSync(dir) ? readdirSync(dir).filter((name) => name.endsWith(extension)).map((name) => [basename(name, extension), join(dir, name)]) : [];

/** HU96: the bundled defaults with the project's `.hum/` over them; an invalid repo file throws, naming it. */
export const loadLibrary = (project?: string): Library => {
	const repo = project === undefined ? undefined : join(project, ".hum");
	const repoConfig = repo === undefined ? undefined : join(repo, "hum.json");
	const bundled = JSON.parse(readFileSync(join(BUNDLED, "hum.json"), "utf8"));

	const layer = z.record(z.string(), z.json()).transform((over) => HumConfig.parse({ ...bundled, ...over }));
	const config = repoConfig !== undefined && existsSync(repoConfig) ? parsed(repoConfig, layer) : HumConfig.parse(bundled);

	const kinds: Record<string, Kind> = {};
	const roles: Record<string, string> = {};


	for (const [name, file] of filesIn(join(BUNDLED, "kinds"), ".json")) kinds[name] = parsed(file, Kind);

	for (const [name, file] of filesIn(join(BUNDLED, "roles"), ".md")) roles[name] = readFileSync(file, "utf8");

	for (const [name, { file }] of Object.entries(config.roles)) roles[name] = readFileSync(join(BUNDLED, file), "utf8");

	if (repo !== undefined) {
		for (const [name, file] of filesIn(join(repo, "kinds"), ".json")) kinds[name] = parsed(file, Kind);

		for (const [name, file] of filesIn(join(repo, "roles"), ".md")) roles[name] = readFileSync(file, "utf8");
	}

	return { kinds, roles, skills: Object.fromEntries(Object.entries(config.roles).map(([name, { skills }]) => [name, skills])), config };
};
