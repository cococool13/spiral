import { useEffect, useRef } from "react";
import { Dome as DomeButton } from "../../ui/Glass";
import { PillCloseGlyph, PillPlusGlyph } from "../../ui/glyphs";
import { Notice } from "../../ui/Notice";
import type { ModuleProps } from "../types";
import { commandOnly, commandShortcut } from "../../lib/shortcuts";
import { EngineSettings } from "./components/EngineSettings";
import { Editor } from "./screens/Editor";
import { Input } from "./screens/Input";
import { Setup } from "./screens/Setup";
import type { SetupView } from "./lib/types";
import { Frame, useResume } from "./session";
import "./resume.css";

export { Frame };

/** Resume adds no icons to the pill; its tools live in the editor. */
export function Tools() {
  return null;
}

export function Dome() {
  const session = useResume();
  return (
    <DomeButton label="Open a resume" keys={commandShortcut("O")} disabled={session.imports.busy} onClick={session.openFile}>
      <PillPlusGlyph />
    </DomeButton>
  );
}

export default function ModuleRoot({ setStatus }: ModuleProps) {
  const session = useResume();
  const openRef = useRef(session.openFile);
  openRef.current = session.openFile;

  useEffect(() => {
    setStatus("Resume. Reading and typesetting happen on this Mac. No connection used.");
  }, [setStatus]);

  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      if (!commandOnly(event) || event.key !== "o") return;
      event.preventDefault();
      openRef.current();
    }
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <main className="resume" data-stage={session.stage}>
      <h1 className="visually-hidden">Resume</h1>
      {session.saveError ? <Notice tone="error">{session.saveError}</Notice> : null}
      {session.loadError ? (
        <Notice tone="error">
          {session.loadError}
          {session.stage === "editor" ? (
            <>
              {" "}
              What you do here is not being saved.{" "}
              <button type="button" className="link" onClick={session.replaceUnread}>
                Replace the saved resume
              </button>
            </>
          ) : null}
        </Notice>
      ) : null}
      {session.stage === "empty" ? (
        <Input
          imports={session.imports}
          savedAt={session.savedAt}
          onOpenSaved={session.openSaved}
        />
      ) : (
        <>
          {session.imports.error ? <Notice tone="error">{session.imports.error}</Notice> : null}
          {session.replaced ? (
            <Notice>
              This is open in place of your last resume.{" "}
              <button type="button" className="link" onClick={session.undoReplace}>
                Undo
              </button>
            </Notice>
          ) : null}
          <Editor />
        </>
      )}
      {session.setup ? <SetupSheet view={session.setup} onClose={session.closeSetup} /> : null}
    </main>
  );
}

function SetupSheet({ view, onClose }: { view: SetupView; onClose: () => void }) {
  return (
    <div
      className="setup-sheet"
      role="dialog"
      aria-modal="true"
      aria-label="A model for tightening"
      onKeyDown={(event) => {
        if (event.key !== "Escape") return;
        event.stopPropagation();
        onClose();
      }}
    >
      <div className="setup-sheet__body">
        <button type="button" className="setup-sheet__close" aria-label="Close" onClick={onClose}>
          <PillCloseGlyph />
        </button>
        {view === "first" ? <Setup onDone={onClose} /> : <EngineSettings />}
      </div>
    </div>
  );
}
