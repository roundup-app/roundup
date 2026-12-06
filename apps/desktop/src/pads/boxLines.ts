/** DB1: what Mermaid's `click <id> href "<link>" "<line>"` gives a box. */
export type Box = { link: string; line: string | null };

const CLICK = /^[ \t]*click[ \t]+([^\s"]+)[ \t]+href[ \t]+"([^"]*)"(?:[ \t]+"([^"]*)")?(?:[ \t]+_(?:self|blank|parent|top))?[ \t]*$/;

/** DB1: the box lines and links a block's source states, by box id. */
export const boxesOf = (text: string): Map<string, Box> => {
  const boxes = new Map<string, Box>();

  for (const row of text.split("\n")) {
    const match = CLICK.exec(row.replace(/\r$/, ""));

    if (match) boxes.set(match[1] ?? "", { link: match[2] ?? "", line: match[3] || null });
  }

  return boxes;
};

/** The source the renderers draw: Mermaid would wrap a box in an anchor of its own for each statement, and the Pad shows the link itself (DB2). */
export const drawnSource = (text: string) =>
  text.includes("click") ? text.split("\n").filter((row) => !CLICK.test(row.replace(/\r$/, ""))).join("\n") : text;

/** Opens an address, answering the failure line to show or null; answers null instead of a function for an address that does not open. */
export type LinkOpener = (link: string) => (() => Promise<string | null>) | null;

let opener: LinkOpener = () => null;

/** Where a box's link opens: the App's `openTarget`, as a link in a Terminal does (U6249c1), set by the App where both are in reach. */
export const setLinkOpener = (next: LinkOpener) => {
  opener = next;
};

/** DB2: the one place under a drawing for the clicked box's line and link; null when the source has no `click` statement. */
export const boxPlace = (host: HTMLElement, boxes: ReadonlyMap<string, Box>) => {
  if (boxes.size === 0) return null;

  const place = document.createElement("div");

  place.className = "box-place";
  place.hidden = true;
  place.setAttribute("aria-live", "polite");
  // The Pad's own click on a block opens its text; a click in the place is not that.
  // listener-owner: the place is a plain element the block removes with its host, so no owner scope exists.
  place.addEventListener("click", (event) => event.stopPropagation());
  host.append(place);

  return {
    /** Shows the box's line and link and returns true; with none (no such id, or null) clears the place and returns false. */
    show: (id: string | null) => {
      const box = id === null ? undefined : boxes.get(id);

      place.replaceChildren();
      place.hidden = box === undefined;

      if (!box) return false;

      place.scrollIntoView?.({ block: "nearest" });

      if (box.line) {
        const line = document.createElement("p");

        line.className = "box-line";
        line.textContent = box.line;
        place.append(line);
      }

      const open = opener(box.link);
      const address = document.createElement(open ? "button" : "span");

      address.className = "box-link";
      address.textContent = box.link;

      if (open && address instanceof HTMLButtonElement) {
        address.type = "button";
        address.dataset.button = "quiet";
        // listener-owner: the address is a child of the place, replaced with it
        address.addEventListener("click", () => {
          void open().then((failure) => {
            place.querySelector(".visual-error")?.remove();

            if (failure === null) return;
            const note = document.createElement("p");

            note.className = "visual-error";
            note.textContent = failure;
            place.append(note);
          });
        });
      }

      place.append(address);

      return true;
    },
    release: () => place.remove(),
  };
};
