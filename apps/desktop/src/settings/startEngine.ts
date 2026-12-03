let armed: { method: string; engine: string } | null = null;

/** U8335: the create menu's Engine pick, kept for the next start of the kind it picked; `""` names none. */
export const armStartEngine = (method: string | null, engine: string): void => {
  armed = method && engine ? { method, engine } : null;
};

/** The armed Engine for `method`, once: a start takes it and a chord's start after it names none. */
export const takeStartEngine = (method: string): string | undefined => {
  if (armed?.method !== method) return undefined;
  const { engine } = armed;

  armed = null;

  return engine;
};
