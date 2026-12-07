import { logBug } from "../app/log";

/** U8069b: a Terminal call with no id is refused where it would go out, and named in the log; true when refused. */
export const refusedForNoId = (method: string, id: string | null | undefined): boolean => {
  if (id) return false;

  logBug(`${method}: missing terminal id`);

  return true;
};
