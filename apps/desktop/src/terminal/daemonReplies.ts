import type { Terminal } from "@xterm/xterm";

/**
 * X17: the Daemon answers a program's colour query and DA1 from the App's scheme, shown or not; a second reply from here would reach the program twice.
 * U6146: so does XTVERSION, where xterm.js would name itself beside herdr-core's Ghostty.
 */
export const refuseDaemonReplies = (terminal: Terminal): (() => void) => {
  const handlers = [
    terminal.parser.registerOscHandler(10, (data) => data === "?"),
    terminal.parser.registerOscHandler(11, (data) => data === "?"),
    terminal.parser.registerCsiHandler({ final: "c" }, () => true),
    terminal.parser.registerCsiHandler({ prefix: ">", final: "q" }, () => true),
  ];

  return () => handlers.forEach(handler => handler.dispose());
};
