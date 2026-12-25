import { useState, type KeyboardEvent } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Button } from "../../ui/Button";
import { Notice } from "../../ui/Notice";
import { licenseView } from "../license/api";
import type { LicenseView } from "../license/types";

interface LicenseProps {
  view: LicenseView;
  onView: (view: LicenseView) => void;
}

export function License({ view, onView }: LicenseProps) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [confirming, setConfirming] = useState(false);

  function cancelRemove() {
    setConfirming(false);
    requestAnimationFrame(() => {
      document.getElementById("remove-license")?.focus();
    });
  }

  function onConfirmKey(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key !== "Escape" || busy) return;
    event.preventDefault();
    cancelRemove();
  }

  async function remove() {
    if (busy) return;
    setBusy(true);
    setError(null);
    let failed = false;
    try {
      await invoke("license_clear");
    } catch {
      failed = true;
    }
    try {
      const next = await licenseView();
      onView(next);
      if (failed && next.kind === "licensed") {
        setError("Spiral could not remove the license from this computer. Try again.");
      }
    } catch {
      setError("Spiral could not check the license. Try again.");
    } finally {
      setBusy(false);
    }
  }

  if (view.kind !== "licensed") {
    return (
      <div className="set">
        <p className="notice">Checking the license.</p>
      </div>
    );
  }

  return (
    <div className="set">
      <p className="notice">
        {view.grace
          ? "Spiral could not reach its license server. This computer stays licensed for now."
          : "This computer is licensed."}
      </p>
      <div className="set-row">
        <div className="set-row__copy">
          <p className="tile__line tile__line--hot">{view.key || "Key on file"}</p>
          {view.device ? <p className="tile__line">{view.device}</p> : null}
        </div>
        {confirming ? null : (
          <div className="set-row__actions">
            <Button id="remove-license" type="button" disabled={busy} onClick={() => setConfirming(true)}>
              Remove from this computer
            </Button>
          </div>
        )}
      </div>
      {confirming ? (
        <div
          className="set-confirm"
          role="alertdialog"
          aria-labelledby="remove-license-title"
          aria-describedby="remove-license-body"
          onKeyDown={onConfirmKey}
        >
          <p className="set-confirm__title" id="remove-license-title">
            Remove the license from this computer?
          </p>
          <p className="set-confirm__body" id="remove-license-body">
            You will need the key or your purchase email to unlock Spiral again. This does not free this computer
            from the 3-computer limit.
          </p>
          <div className="set-confirm__actions">
            <Button type="button" autoFocus disabled={busy} onClick={cancelRemove}>
              Cancel
            </Button>
            <Button variant="primary" type="button" disabled={busy} onClick={() => void remove()}>
              {busy ? "Removing" : "Remove"}
            </Button>
          </div>
          {error ? <Notice tone="error">{error}</Notice> : null}
        </div>
      ) : null}
      {!confirming && error ? <Notice tone="error">{error}</Notice> : null}
    </div>
  );
}
