import { animate, animateLayout } from "motion";
import type { ProjectMap as ProjectMapRead } from "@contracts/project/ProjectMap";
import { createMemo, createSignal, flush, For, onCleanup, onSettled, Show } from "solid-js";
import { createOpenAt } from "../changes/editor";
import { failureOf } from "../app/failureOf";
import { Icon } from "../ink/Icon";
import { CHORDS } from "../keys/chords";
import { activationSource, modalOpen, registerKeys, type ActivationSource } from "../keys/registry";
import { useConnectedProject } from "../state/connectedProject";
import { SegmentGroup } from "../ui/SegmentGroup";
import { Tip } from "../ui/Tip";
import { durationMs, easingOutCurve } from "../ui/reorderMotion";
import { copy } from "./copy";
import { type Item, itemsOf, kindsOf, layoutOf, type Metric, type Tile, treeOf } from "./tree";
import "./styles.css";

type Rect = { x: number; y: number; width: number; height: number };

/** One level in view: the crumb it carries, the items it holds before they are sized, and where its tile lay in the level above. */
type Level = { label: string; source: Item[]; from: Rect | null };

type Roots = { folders: Item[]; kinds: Item[] | null; read: ProjectMapRead | null };

type Lens = "folders" | "kinds";

type Handle = { complete: () => void; finished: Promise<unknown> };

const METRICS = (["lines", "files"] as const).map(value => ({ value, label: copy.metrics[value] }));

const LENSES = (["folders", "kinds"] as const).map(value => ({ value, label: copy.lenses[value] }));

type Size = { width: number; height: number };

const none = "translate(0px, 0px) scale(1)";

/** The stage squeezed, by one factor on both axes, to cover `rect`: where a level starts when it grows out of its tile. */
const into = (rect: Rect, stage: Size) => {
  const scale = Math.max(rect.width / stage.width, rect.height / stage.height);

  return `translate(${rect.x + (rect.width - stage.width * scale) / 2}px, ${rect.y + (rect.height - stage.height * scale) / 2}px) scale(${scale})`;
};

/** The stage enlarged, by one factor on both axes, until `rect` covers it: where a level ends when it grows past the edges. */
const past = (rect: Rect, stage: Size) => {
  const scale = Math.max(stage.width / rect.width, stage.height / rect.height);

  return `translate(${(stage.width - rect.width * scale) / 2 - rect.x * scale}px, ${(stage.height - rect.height * scale) / 2 - rect.y * scale}px) scale(${scale})`;
};

/** The centre view of the Project's folders as a zooming treemap (PM2a–PM2f). */
export const ProjectMap = () => {
  const connected = useConnectedProject();
  const { app, project, hideView, reducedMotion } = connected;
  const open = createOpenAt(app, () => project.path, () => []);

  const [trail, setTrail] = createSignal<Level[]>([]);
  const [failure, setFailure] = createSignal<string | null>(null);
  const [metric, setMetric] = createSignal<Metric>("lines");
  const [lens, setLens] = createSignal<Lens>("folders");
  const [size, setSize] = createSignal<Size>({ width: 0, height: 0 });
  const [leaving, setLeaving] = createSignal<Level | null>(null);
  const layers = new Map<Level, HTMLElement>();
  let running: Handle[] = [];
  let roots: Roots = { folders: [], kinds: null, read: null };
  let how: ActivationSource = "pointer";
  let stage!: HTMLDivElement;
  let region: HTMLElement | undefined;

  const level = () => trail().at(-1);

  const shown = () => {
    const old = leaving();
    const now = level();

    if (!now) return [];

    return old ? [old, now] : [now];
  };

  const tiles = (each: Level) => layoutOf(itemsOf(each.source, metric()), size().width, size().height, metric());
  const totals = createMemo(() => (level()?.source ?? []).reduce((sum, item) => ({ lines: sum.lines + item.lines, files: sum.files + item.files }), { lines: 0, files: 0 }));

  let unfocused = false;

  const focusFirst = () => {
    const now = level();
    const layer = now ? layers.get(now) : undefined;
    const first = layer?.querySelector<HTMLElement>(".map-tile");

    unfocused = !first;
    first?.focus({ preventScroll: true });
  };

  const measure = () => {
    const style = getComputedStyle(stage);
    const px = (value: string) => Number.parseFloat(value) || 0;

    setSize({ width: stage.clientWidth - px(style.paddingLeft) - px(style.paddingRight), height: stage.clientHeight - px(style.paddingBottom) });

    if (unfocused) {
      flush();
      focusFirst();
    }
  };

  const finish = () => {
    const handles = running;

    running = [];

    for (const handle of handles) handle.complete();
    setLeaving(null);
  };

  const zoomHandles = (from: HTMLElement, to: HTMLElement, rect: Rect, direction: "in" | "out", stageSize: Size, ease: ReturnType<typeof easingOutCurve>) => {
    if (reducedMotion()) {
      const duration = durationMs("--duration-reduced") / 1000;

      return [animate(from, { opacity: [1, 0] }, { duration }), animate(to, { opacity: [0, 1] }, { duration })];
    }

    const duration = durationMs("--duration-layout") / 1000;
    const [leave, enter] = direction === "in" ? [past(rect, stageSize), into(rect, stageSize)] : [into(rect, stageSize), past(rect, stageSize)];

    return [animate(from, { transform: [none, leave], opacity: [1, 0] }, { duration, ease }), animate(to, { transform: [enter, none], opacity: [0, 1] }, { duration, ease })];
  };

  const fadeHandles = (from: HTMLElement, to: HTMLElement) => {
    const duration = durationMs(reducedMotion() ? "--duration-reduced" : "--duration-crossfade") / 1000;

    return [animate(from, { opacity: [1, 0] }, { duration }), animate(to, { opacity: [0, 1] }, { duration })];
  };

  const change = (next: Level[], play: ((from: HTMLElement, to: HTMLElement) => Handle[]) | null, source: ActivationSource, refocus = true) => {
    finish();
    const old = level();

    setTrail(next);

    if (source === "pointer" && old && play) {
      setLeaving(old);
      flush();
      const from = layers.get(old);
      const now = level();
      const to = now ? layers.get(now) : undefined;

      if (from && to) {
        const handles = play(from, to);

        running = handles;
        const mine = handles;

        void Promise.all(handles.map(handle => handle.finished)).then(() => { if (running === mine) { running = []; setLeaving(null); } });
      } else setLeaving(null);
    } else flush();

    if (refocus) focusFirst();
  };

  const playZoom = (rect: Rect | null, direction: "in" | "out") => rect ? (from: HTMLElement, to: HTMLElement) => zoomHandles(from, to, rect, direction, size(), easingOutCurve()) : null;

  const zoomIn = (tile: Tile, source: ActivationSource) => {
    const { item } = tile;

    if (item.kind === "file") {
      open(item.path);

      return;
    }

    change([...trail(), { label: item.name, source: item.children, from: { x: tile.x, y: tile.y, width: tile.width, height: tile.height } }], playZoom(tile, "in"), source);
  };

  const zoomOut = (to: number, source: ActivationSource) => {
    const path = trail();
    const gone = path[to + 1];

    if (!gone) return;
    change(path.slice(0, to + 1), playZoom(gone.from, "out"), source);
  };

  const rootOf = (next: Lens): Level => {
    if (next === "kinds") roots.kinds ??= roots.read ? kindsOf(roots.read) : [];

    return { label: project.name, source: next === "kinds" ? roots.kinds ?? [] : roots.folders, from: null };
  };

  const chooseLens = (next: Lens) => {
    if (next === lens() || !roots.read) return;
    setLens(next);
    change([rootOf(next)], fadeHandles, how, false);
  };

  const chooseMetric = (next: Metric) => {
    if (next === metric()) return;
    const now = level();
    const layer = now ? layers.get(now) : undefined;

    if (how !== "pointer" || !layer) {
      setMetric(next);
      flush();

      return;
    }

    if (reducedMotion()) {
      setMetric(next);
      flush();
      animate(layer, { opacity: [0, 1] }, { duration: durationMs("--duration-reduced") / 1000 });

      return;
    }

    // The ground of each tile resizes with the layout projection; the tile itself only moves, so its text is never scaled.
    for (const tile of layer.querySelectorAll(".map-tile")) tile.setAttribute("data-layout", "position");

    for (const ground of layer.querySelectorAll(".map-tile-ground")) ground.setAttribute("data-layout", "both");

    void Promise.resolve(animateLayout(layer, async () => { setMetric(next); flush(); }, { duration: durationMs("--duration-layout") / 1000, ease: easingOutCurve() })).finally(() => {
      for (const tagged of layer.querySelectorAll("[data-layout]")) tagged.removeAttribute("data-layout");
    });
  };

  const up = (source: ActivationSource) => {
    if (trail().length > 1) zoomOut(trail().length - 2, source);
    else hideView("map", source);
  };

  registerKeys({ kind: "region", element: () => region }, [{ chords: ["Escape"], run: event => { event.preventDefault(); up("key"); } }]);

  onSettled(() => {
    measure();
    const observer = typeof ResizeObserver === "undefined" ? undefined : new ResizeObserver(measure);

    observer?.observe(stage);

    void (async () => {
      const failed = await failureOf(async () => {
        const read = await app.rpc("project.map", null);

        roots = { folders: treeOf(read, read.files).children, kinds: null, read };
        setTrail([rootOf("folders")]);
      });

      setFailure(failed);
      measure();
      queueMicrotask(() => { flush(); focusFirst(); });
    })();

    return () => observer?.disconnect();
  });
  onCleanup(() => { for (const handle of running) handle.complete(); });

  return (
    <section class="map" aria-label={copy.map} ref={element => { region = element; }}>
      <header class="map-header">
        <nav class="map-crumbs" aria-label={copy.crumbs}>
          <For each={trail()}>{(each, at) => <>
            <Show when={at() > 0}><span class="map-crumb-divider" aria-hidden="true">/</span></Show>
            <Show when={at() < trail().length - 1} fallback={<span class="map-crumb" aria-current="location">{each.label}</span>}>
              <button type="button" class="map-crumb" data-button="quiet" onClick={event => zoomOut(at(), activationSource(event))}>{each.label}</button>
            </Show>
          </>}</For>
        </nav>
        <div class="map-switches" ref={element => {
          // Captured, so the source is known before the radio's own handler changes the value.
          element.addEventListener("keydown", () => { how = "key"; }, true);
          element.addEventListener("pointerdown", () => { how = "pointer"; }, true);
          element.addEventListener("click", event => { how = activationSource(event); }, true);
        }}>
          <SegmentGroup label={copy.switches.metric} segments={METRICS} value={metric()} onValueChange={chooseMetric} />
          <SegmentGroup label={copy.switches.lens} segments={LENSES} value={lens()} onValueChange={chooseLens} />
        </div>
        <span class="map-totals"><span>{copy.lines(totals().lines)}</span><span class="map-totals-files">{copy.files(totals().files)}</span></span>
        <button type="button" class="map-close" data-button="quiet" onClick={() => hideView("map")}>{copy.close}</button>
      </header>
      <div class="map-stage" ref={stage} onClick={event => {
        const background = event.target === event.currentTarget || (event.target instanceof HTMLElement && event.target.classList.contains("map-level"));

        if (background && trail().length > 1) zoomOut(trail().length - 2, activationSource(event));
      }}>
        <Show when={failure()}>{error => <p class="map-note" role="status">{copy.readFailed(error())}</p>}</Show>
        <Show when={failure() === null && trail().length === 0}><p class="map-note">{copy.reading}</p></Show>
        <For each={shown()}>{each => {
          const placed = createMemo(() => new Map(tiles(each).map(tile => [tile.item, tile])));

          return <div class="map-level" inert={each === leaving()} ref={element => { layers.set(each, element); onCleanup(() => layers.delete(each)); }}>
            <For each={[...placed().values()]} keyed={tile => tile.item.kind === "smaller" ? "smaller" : tile.item}>{at => <Tip kind="changing" text={`${at().item.label} · ${copy.lines(at().item.lines)}`}>{trigger =>
              <button {...trigger()} type="button" class="map-tile" data-kind={at().item.kind}
                style={{ left: `${at().x}px`, top: `${at().y}px`, width: `calc(${at().width}px - var(--space-1))`, height: `calc(${at().height}px - var(--space-1))` }}
                onClick={event => { event.stopPropagation(); zoomIn(at(), activationSource(event)); }}>
                <span class="map-tile-ground" />
                <span class="map-tile-head"><Icon name={at().item.kind === "file" ? "file" : "folder"} /><span class="map-tile-name">{at().item.label}</span></span>
                <Show when={at().item.description !== null && at().height >= 100 && at().width >= 160}><span class="map-tile-description">{at().item.description}</span></Show>
              </button>}</Tip>}</For>
          </div>;
        }}</For>
      </div>
    </section>
  );
};

/** The map's chord and its place in the centre: ⇧⌘G clears the Rail pick and opens it. */
export const MapView = () => {
  const { rail, daemonExit, showView, hasView } = useConnectedProject();

  registerKeys({ kind: "app" }, [{
    action: CHORDS["map.open"],
    capture: () => ({ available: () => daemonExit() === null && !modalOpen(), invoke: () => { rail.select(null); showView("map", "key"); } }),
  }]);

  return <Show when={hasView("map")}><ProjectMap /></Show>;
};
