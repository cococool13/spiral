import { useEffect, useState } from "react";
import { getVersion } from "@tauri-apps/api/app";
import { relaunch } from "@tauri-apps/plugin-process";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { Button } from "../../ui/Button";
import { Toggle } from "../../ui/Toggle";
import { saveGeneral, type GeneralSettings } from "./api";

type Phase = "idle" | "checking" | "current" | "checkFailed" | "installing" | "installFailed" | "restartFailed";

interface UpdatesProps {
  settings: GeneralSettings;
  knownUpdate: Update | null;
  onSettings: (next: GeneralSettings) => void;
  onUpdateFound: (update: Update) => void;
}

export function Updates({ settings, knownUpdate, onSettings, onUpdateFound }: UpdatesProps) {
  const [version, setVersion] = useState("");
  const [phase, setPhase] = useState<Phase>("idle");
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    void getVersion()
      .then(setVersion)
      .catch(() => setVersion(""));
  }, []);

  async function runCheck() {
    setPhase("checking");
    try {
      const next = await check();
      if (next) onUpdateFound(next);
      setPhase(next ? "idle" : "current");
    } catch {
      setPhase("checkFailed");
    }
  }

  async function runInstall(update: Update) {
    setPhase("installing");
    try {
      await update.downloadAndInstall();
    } catch {
      setPhase("installFailed");
      return;
    }
    try {
      await relaunch();
    } catch {
      setPhase("restartFailed");
    }
  }

  async function toggleCheck(autoUpdateCheck: boolean) {
    setError(null);
    setError(await saveGeneral(settings, { ...settings, autoUpdateCheck }, onSettings));
  }

  function detail(): string {
    const line = version ? `Version ${version}.` : "";
    if (knownUpdate) {
      if (phase === "installing") return "Downloading the update. Spiral restarts when it finishes.";
      if (phase === "installFailed") return `Spiral ${knownUpdate.version} did not install. Try again.`;
      if (phase === "restartFailed") return `Spiral ${knownUpdate.version} is installed. Quit Spiral and open it again.`;
      return `Spiral ${knownUpdate.version} is ready.`;
    }
    if (phase === "checking") return `${line} Asking GitHub.`;
    if (phase === "current") return `${line} This is the latest version.`;
    if (phase === "checkFailed") {
      return "The update check didn't reach GitHub. Check your network, then try again.";
    }
    return line;
  }

  return (
    <div className="set">
      {error ? <p className="notice notice--error" role="alert">{error}</p> : null}
      <section className="set-row">
        <div className="set-row__copy">
          <h2>Automatic update check</h2>
        </div>
        <Toggle
          checked={settings.autoUpdateCheck}
          label="Automatic update check"
          onChange={(next) => void toggleCheck(next)}
        />
      </section>
      <section className="set-row">
        <div className="set-row__copy">
          <h2>Updates</h2>
          <p className="notice" aria-live="polite">
            {detail()}
          </p>
        </div>
        {knownUpdate ? (
          <Button variant="primary" disabled={phase === "installing"} onClick={() => void runInstall(knownUpdate)}>
            {phase === "installing" ? "Installing" : "Update and restart"}
          </Button>
        ) : (
          <Button disabled={phase === "checking"} onClick={() => void runCheck()}>
            {phase === "checking" ? "Checking…" : "Check for updates"}
          </Button>
        )}
      </section>
    </div>
  );
}
