import { toBase64 } from "./base64";
import type { Emulator } from "./emulator";

/** Tauri may run two `rpc` calls out of order, so at most one write is in flight; what is typed meanwhile goes as one write. */
export const createTyping = (emulator: Emulator, write: (data: string) => Promise<boolean>) => {
  let typed: number[] = [];
  let writing = false;

  const flush = async (): Promise<void> => {
    writing = true;

    try {
      while (typed.length > 0) {
        const batch = typed;

        emulator.inputEncoding?.(batch);

        const data = toBase64(Uint8Array.from(typed));

        typed = [];
        emulator.inputEncoded?.(batch);
        await write(data);
      }
    } finally {
      writing = false;
    }
  };

  return (bytes: Uint8Array): void => {
    for (const byte of bytes) typed.push(byte);

    if (!writing) void flush();
  };
};
