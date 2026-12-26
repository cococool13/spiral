import { useRef, useState } from "react";
import type { ResumeDoc } from "./types";

export interface Import {
  busy: boolean;
  error: string;
  run: (work: () => Promise<ResumeDoc | null>, how?: "scratch") => Promise<void>;
  clear: () => void;
}

/** One way in for a picked, dropped, pasted or blank resume. */
export function useImport(onReady: (doc: ResumeDoc, how?: "scratch") => void): Import {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const running = useRef(false);

  async function run(work: () => Promise<ResumeDoc | null>, how?: "scratch") {
    if (running.current) return;
    running.current = true;
    setBusy(true);
    setError("");
    try {
      const doc = await work();
      if (doc) onReady(doc, how);
    } catch (err) {
      setError(`${err}`);
    } finally {
      running.current = false;
      setBusy(false);
    }
  }

  return { busy, error, run, clear: () => setError("") };
}
