export type ClosedTab = { path: string; index: number };

/** U8130b: the Projects closed since the App started, latest last, each with the index its tab had. */
export const createClosedTabs = () => {
  let closed: ClosedTab[] = [];

  return {
    record: (path: string, index: number) => { closed = [...closed.filter(entry => entry.path !== path), { path, index }]; },
    /** The latest closed Project not among the `open` paths; entries passed over for being open are dropped. */
    take: (open: readonly string[]): ClosedTab | undefined => {
      for (let entry = closed.pop(); entry; entry = closed.pop()) if (!open.includes(entry.path)) return entry;
    },
  };
};
