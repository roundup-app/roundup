import type { Panel } from "../../../contracts/generated/extension/Panel";

/** The rows of a panel, each with the text of the Chip element its `chip` names. */
export const rowsOf = (panel: Panel | undefined) => {
	const root = panel?.elements.root;
	const ids = root?.kind === "stack" ? root.children : [];

	return ids.flatMap((id) => {
		const element = panel?.elements[id];
		const chip = element?.kind === "row" && element.chip != null ? panel?.elements[element.chip] : undefined;

		return element?.kind === "row" ? [{ title: element.title, chip: chip?.kind === "chip" ? chip.text : undefined }] : [];
	});
};
