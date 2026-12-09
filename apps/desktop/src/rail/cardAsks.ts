import type { CardAsk } from "@contracts/agent/CardAsk";
import type { RailNode } from "@contracts/agent/RailNode";
import { descendantsOf, type RailSource } from "../state/railTopology";

const asksOf = (node: RailNode): CardAsk[] => node.kind === "agent" ? node.card_asks ?? [] : [];

/** A8666c: the Agents of the row and every Agent under it, in Rail order, each with its Card asks in sent order. */
export const cardAsksBelow = (source: RailSource, id: string, self: RailNode | undefined) =>
  [...(self ? [self] : []), ...descendantsOf(source, id)].flatMap(node => asksOf(node).length ? [{ node, asks: asksOf(node) }] : []);

/** A8666c: how many Card asks are open on the row's Agent and every Agent under it, folded or not. */
export const openAskCount = (source: RailSource, node: RailNode): number =>
  cardAsksBelow(source, node.id, node).reduce((sum, each) => sum + each.asks.filter(ask => ask.state === "open").length, 0);
