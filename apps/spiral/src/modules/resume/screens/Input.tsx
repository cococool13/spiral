import { useEffect, useRef, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { Notice } from "../../../ui/Notice";
import { importDroppedFile, importResumeFile, parsePastedText } from "../api";
import { scratchDoc } from "../lib/types";
import type { Import } from "../lib/useImport";
import { commandShortcut } from "../../../lib/shortcuts";

/** The empty state is one drop zone. The whole window takes the drop; the
 *  buttons are for people who would rather click. */
export function Input({
  imports,
  savedAt,
  onOpenSaved,
}: {
  imports: Import;
  savedAt?: string | null;
  onOpenSaved?: () => void;
}) {
  const { busy, error, run } = imports;
  const [text, setText] = useState("");
  const [over, setOver] = useState(false);
  const [paste, setPaste] = useState(false);
  const runRef = useRef(run);
  runRef.current = run;

  useEffect(() => {
    let cancelled = false;
    let stop: (() => void) | undefined;
    let webview;
    try {
      webview = getCurrentWebview();
    } catch {
      return;
    }
    webview
      .onDragDropEvent(async (event) => {
        if (cancelled) return;
        if (event.payload.type === "enter" || event.payload.type === "over") {
          setOver(true);
          return;
        }
        if (event.payload.type === "leave") {
          setOver(false);
          return;
        }
        setOver(false);
        const paths = event.payload.paths;
        const path = paths[0];
        if (!path) return;
        if (paths.length > 1) {
          await runRef.current(() =>
            Promise.reject("Drop one resume at a time. Spiral did not read any of these files."),
          );
          return;
        }
        // The dropped file is read directly; the picker is only for Open a file.
        await runRef.current(() => importDroppedFile(path));
      })
      .then((unlisten) => {
        if (cancelled) {
          unlisten();
          return;
        }
        stop = unlisten;
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
      stop?.();
    };
  }, []);

  if (paste) {
    const empty = text.trim().length === 0;
    return (
      <section className="drop drop--paste">
        <h2 className="visually-hidden">Paste your resume</h2>
        <label className="field drop__paste">
          <span>Paste your resume</span>
          <textarea value={text} rows={16} autoFocus onChange={(e) => setText(e.target.value)} />
        </label>
        {empty ? <Notice>Paste the resume text to continue.</Notice> : null}
        {busy ? <Notice>Reading the pasted text on this Mac.</Notice> : null}
        {error ? <Notice tone="error">{error}</Notice> : null}
        <div className="drop__actions">
          <button
            type="button"
            className="btn btn--primary"
            aria-disabled={empty || undefined}
            disabled={busy}
            onClick={() => {
              if (empty) return;
              void run(() => parsePastedText(text));
            }}
          >
            Read the pasted text
          </button>
          <button type="button" className="btn" disabled={busy} onClick={() => setPaste(false)}>
            Back
          </button>
        </div>
      </section>
    );
  }

  return (
    <section className="drop" data-over={over || undefined} aria-busy={busy || undefined}>
      <div className="drop__body">
        <h2 className="drop__title">
          Drop a <em>resume</em>
        </h2>
        <p className="drop__note" id="import-file-note">
          PDF, Word or text. It is read on this Mac and nothing is uploaded.
        </p>
        <div className="drop__actions">
          <button
            type="button"
            className="btn btn--primary"
            aria-describedby="import-file-note"
            aria-keyshortcuts={commandShortcut("O")}
            disabled={busy}
            onClick={() => void run(importResumeFile)}
          >
            Open a file
          </button>
          <button type="button" className="btn" disabled={busy} onClick={() => setPaste(true)}>
            Paste text
          </button>
        </div>
        <p className="drop__quiet">
          No resume yet?{" "}
          <button type="button" className="link" disabled={busy} onClick={() => void run(async () => scratchDoc(), "scratch")}>
            Start from scratch
          </button>
          {savedAt && onOpenSaved ? (
            <>
              {" "}
              Saved from {new Date(savedAt).toLocaleString()}.{" "}
              <button type="button" className="link" onClick={onOpenSaved}>
                Open it
              </button>
            </>
          ) : null}
        </p>
        {busy ? <Notice>Reading the file on this Mac.</Notice> : null}
        {error ? <Notice tone="error">{error}</Notice> : null}
      </div>
    </section>
  );
}
