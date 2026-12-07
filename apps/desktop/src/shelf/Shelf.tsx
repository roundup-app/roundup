import { provideFocusTarget } from "../keys/focus";
import { activationSource } from "../keys/registry";
import type { ActivationSource } from "../keys/registry";
import { copy } from "./copy";
import { lazyOnIdle } from "../app/idleChunks";
import { createMemo, createSignal, Errored, For, Loading, onSettled, Show, type Accessor } from "solid-js";
import type { JSX } from "@solidjs/web";
import { Tabs, useTabs, useTabsContext } from "../ui/Tabs";

import { ShelfActions } from "./BulkDelete";
import Hourglass from "@lucide/solid/icons/hourglass";
import { BlockedFailure, StatusNote } from "../ink/MountedLine";
import { SectionHead } from "../ink/SectionHead";

import { shownPads } from "../pads/shownPads";
import { useConnectedProject } from "../state/connectedProject";
import { shownTodos } from "../todos/shownTodos";
import { useTodoList } from "../todos/todoList";
import { usePadList } from "../pads/padList";
import { SHELF_TABS } from "./frame";
import type { ShelfTab, ShelfFrame } from "./frame";
import { holdPlace } from "../ui/holdPlace";
import "./styles.css";

/** An ARIA state attribute's value: `"true"` or `"false"`. */
const ariaState = (on: boolean) => on ? "true" : "false";

const Pads = lazyOnIdle("pad.list", () => import("../pads/Pads").then(module => module.Pads));

const PadsPanel = () => <Errored fallback={(_error, reset) => <BlockedFailure message={copy.surfaceLoadFailed(copy.pads)} recover={{ run: reset }} />}>
  <Loading fallback={<div class="mounted-line"><StatusNote busy icon={<Hourglass class="icon" aria-hidden="true" />} text={copy.surfaceLoading(copy.pads)} /></div>}><Pads /></Loading>
</Errored>;

const Todos = lazyOnIdle("todo.list", () => import("../todos/Todos").then(module => module.Todos));

/** U373: one Tabs state connects the window bar's triggers to the Shelf's panels. */
export const createShelfTabs = (frame: Pick<ShelfFrame, "tab" | "setTab">) => useTabs(() => ({
  value: frame.tab(),
  ids: { trigger: (tab: string) => `shelf-tab-${tab}`, content: (tab: string) => `shelf-panel-${tab}` },
  onValueChange: ({ value }) => {
    const tab = SHELF_TABS.find(tab => tab.value === value);

    if (tab) frame.setTab(tab.value);
  },
}));

type ShelfTabsProps = { frame: ShelfFrame; onToggle: (source: ActivationSource) => void; counts?: Accessor<Partial<Record<ShelfTab, number>>> };

/** U373: the Shelf controls stay available in the window bar even when its panel is hidden. */
export const ShelfTabs = (props: ShelfTabsProps) => {
  let list: HTMLDivElement | undefined;

  provideFocusTarget("shelf.tabs", () => list);

  return (
    <Tabs.List class="shelf-tabs" ref={list} data-history-region="shelf" aria-label={copy.shelfLabel}>
      <For each={SHELF_TABS}>{(tab) => {
        const shown = () => ariaState(props.frame.open() && props.frame.tab() === tab.value);

        return (
          <Tabs.Trigger value={tab.value} class="shelf-tab"
            render={(trigger) => <button {...trigger} aria-selected={shown()} />}
            aria-expanded={shown()}
            data-open={shown()}
            onPointerDown={(event) => { if (event.button === 0) event.preventDefault(); }}
            onClick={(event) => {
              // The toggle below decides what a press does, so the library's own press must not run.
              event.preventDefault();

              if (!props.frame.open() || props.frame.tab() === tab.value) props.onToggle(activationSource(event));
              props.frame.setTab(tab.value);

              if (props.frame.open()) event.currentTarget.focus({ preventScroll: true });
            }}
          >
            <SectionHead icon={tab.icon} label={tab.label} />
            <Show when={(props.counts?.()[tab.value] ?? 0) > 0}><span class="shelf-count">{props.counts?.()[tab.value]}</span></Show>
          </Tabs.Trigger>
        );
      }}</For>
    </Tabs.List>
  );
};

/** U373: counts share the lists' existing per-Project readers and scope. */
export const ProjectShelfTabs = (props: ShelfTabsProps) => {
  const connected = useConnectedProject();
  const todos = shownTodos(connected, useTodoList());
  const pads = shownPads(connected, usePadList());
  const counts = createMemo<Partial<Record<ShelfTab, number>>>(() => ({ todos: todos().length, pads: pads().length }));

  return <ShelfTabs {...props} counts={counts} />;
};

/** U371: a scroll shadow shows on an edge only where content is clipped there. */
const ScrollShadow = (props: { children: JSX.Element }) => {
  const [top, setTop] = createSignal(false);
  const [bottom, setBottom] = createSignal(false);
  let area: HTMLDivElement | undefined;

  const measure = () => {
    if (!area) return;

    setTop(area.scrollTop > 0);
    setBottom(area.scrollTop + area.clientHeight < area.scrollHeight - 1);
  };

  onSettled(() => {
    measure();

    const stop = area ? holdPlace(area) : undefined;

    if (typeof ResizeObserver === "undefined" || !area) return stop;

    const observer = new ResizeObserver(measure);

    observer.observe(area);

    for (const child of area.children) observer.observe(child);

    return () => { observer.disconnect(); stop?.(); };
  });

  return (
    <div class="shelf-scroll" data-clipped-top={top()} data-clipped-bottom={bottom()}>
      <div class="shelf-area" ref={(element) => (area = element)} onScroll={measure}>
        {props.children}
      </div>
    </div>
  );
};

/** U373/U2744a: the open list follows Rail selection; the tabs live in the window bar. */
export const Shelf = (props: { open: Accessor<boolean> }) => {
  const [actions, setActions] = createSignal<HTMLDivElement>();
  const [line, setLine] = createSignal<HTMLElement>();
  const connected = useConnectedProject();
  const tabs = useTabsContext();

  return (
    <>
      <div class="shelf-bar" data-shelf-scope ref={setLine}><span class="shelf-scope-name" hidden={tabs().value !== "pads"}>{connected.project.name}</span></div>
      <ShelfActions value={{ mount: actions, open: props.open, scope: line }}>
      <ScrollShadow>
        <For each={SHELF_TABS}>
          {(tab) => (
            <Tabs.Content value={tab.value} class="shelf-panel">
              <Show when={tab.value === "todos"} fallback={<PadsPanel />}>
                <Loading><Todos /></Loading>
              </Show>
            </Tabs.Content>
          )}
        </For>
      </ScrollShadow>
      <div ref={setActions} />
      </ShelfActions>
    </>
  );
};
