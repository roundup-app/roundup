import picomatch from "picomatch";

/** Each label whose glob matches a changed file, once, in rule order. */
export const labelsFor = (files: readonly string[], rules: readonly { readonly glob: string; readonly label: string }[]): string[] => [
	...new Set(rules.filter(({ glob }) => files.some((file) => picomatch(glob, { dot: true })(file))).map(({ label }) => label)),
];
