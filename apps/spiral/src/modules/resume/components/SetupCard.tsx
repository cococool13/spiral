import { useEffect, useState } from "react";
import { Notice } from "../../../ui/Notice";
import { engineInfo, useRulesOnly } from "../api";
import type { EngineInfo, SetupView } from "../lib/types";
import { modeCopy } from "./EngineSettings";

/** Model setup is optional and comes after the first typeset page, never
 *  before it. Once answered, this says what tightening uses and how to change it. */
export function SetupCard({
  ready,
  open,
  onOpen,
}: {
  ready: boolean;
  open: boolean;
  onOpen: (view: SetupView) => void;
}) {
  const [info, setInfo] = useState<EngineInfo | null>(null);
  const [error, setError] = useState("");

  useEffect(() => {
    if (open) return;
    let live = true;
    engineInfo()
      .then((next) => {
        if (!live) return;
        setInfo(next);
        setError("");
      })
      .catch((err: unknown) => {
        if (live) setError(String(err));
      });
    return () => {
      live = false;
    };
  }, [open]);

  if (!info) return error ? <Notice tone="error">{error}</Notice> : null;
  if (!info.needsSetup) {
    return (
      <p className="notice">
        {modeCopy(info)}{" "}
        <button type="button" className="link" onClick={() => onOpen("change")}>
          Change model
        </button>
      </p>
    );
  }
  if (!ready) return null;
  return (
    <aside className="setup-card" aria-label="Optional model">
      <p>
        <strong>Optional: a model for tightening.</strong> It can shorten lines and never changes a fact. Nothing
        downloads and no key is sent until you choose one.
      </p>
      {error ? <p role="alert">{error}</p> : null}
      <div className="setup-card__actions">
        <button
          type="button"
          className="btn"
          onClick={() => {
            useRulesOnly()
              .then(setInfo)
              .catch((err: unknown) => setError(`That did not save: ${String(err)}. Try again.`));
          }}
        >
          Not now
        </button>
        <button type="button" className="btn btn--primary" onClick={() => onOpen("first")}>
          Set up
        </button>
      </div>
    </aside>
  );
}
