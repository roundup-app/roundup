import { Icon } from "../ink/Icon";
import { IconButton } from "./IconButton";
import { Tip } from "./Tip";

/** U7889e: the ▶ beside a printed command: a named button whose visibility the caller sets with `data-shown`; focus shows it too. `age` is the tip naming how old the list is (TR8929e). */
export const PlayMark = (props: { name: string; age?: string | undefined; row: number; span: number; shown: boolean; run: () => void }) => (
  <Tip kind="changing" text={props.age ?? ""} disabled={props.age === undefined}>
    {(trigger) => (
      <IconButton
        {...trigger()}
        bare
        class="play-mark"
        aria-label={props.name}
        data-shown={props.shown ? "" : undefined}
        style={{ "--play-row": props.row, "--play-span": props.span }}
        onMouseDown={(press) => press.preventDefault()}
        onClick={() => props.run()}
      >
        <Icon name="play" filled />
      </IconButton>
    )}
  </Tip>
);
