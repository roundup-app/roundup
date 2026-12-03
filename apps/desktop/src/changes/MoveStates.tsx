import { Show } from "solid-js";
import { copy } from "./copy";
import type { Moves } from "./moveStore";

/** U7696c, U8545a: what the move check says while it runs; a finished, failed or empty check says nothing. */
export const MoveStates = (props: { moves: Moves }) => <Show when={props.moves.scanning()}>
  <section class="flow-states" aria-label={copy.movedCode}>
    <p>{copy.checkingMoves}</p>
  </section>
</Show>;
