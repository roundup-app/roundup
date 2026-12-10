import picomatch from "picomatch";

/** Each label whose glob matches a changed file, once, in rule order. */
export const labelsFor = (files: readonly string[], rules: readonly { readonly glob: string; readonly label: string }[]): string[] => [
	...new Set(
		rules.flatMap(({ glob, label }) => {
			const matches = picomatch(glob, { dot: true });

			return files.some((file) => matches(file)) ? [label] : [];
		}),
	),
];
