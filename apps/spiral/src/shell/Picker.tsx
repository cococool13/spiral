import { useEffect, useRef, useState } from "react";
import mark from "../assets/brand/mark-red.svg";
import resumePlate from "../assets/picker/resume.webp";
import wallpaperPlate from "../assets/picker/wallpaper.webp";
import { notePickerOpened } from "./analytics/client";
import { isAvailable, type ModuleId, type ModuleState } from "../boot";
import "./picker.css";

interface PickerProps {
  modules: ModuleState[];
  preselect: ModuleId[];
  busy: boolean;
  error: string | null;
  onContinue: (ids: ModuleId[]) => void;
}

export function Picker({ modules, preselect, busy, error, onContinue }: PickerProps) {
  const [on, setOn] = useState<Record<ModuleId, boolean>>(() => ({
    wallpaper: preselect.includes("wallpaper"),
    resume: isAvailable(modules, "resume") && preselect.includes("resume"),
  }));
  const [travel, setTravel] = useState<ModuleId | null>(null);
  const errorRef = useRef<HTMLParagraphElement>(null);

  const selected = modules.map((module) => module.id).filter((id) => on[id]);

  function toggle({ id, available }: ModuleState) {
    if (!available) return;
    const turningOn = !on[id];
    if (turningOn && !window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      setTravel(id);
      requestAnimationFrame(() => {
        requestAnimationFrame(() => setTravel(null));
      });
    }
    setOn({ ...on, [id]: turningOn });
  }

  useEffect(() => {
    function onKey(event: KeyboardEvent) {
      if (event.key !== "Enter" || event.repeat) return;
      if (event.metaKey || event.ctrlKey || event.altKey) return;
      if (busy || selected.length === 0) return;
      event.preventDefault();
      onContinue(selected);
    }
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [busy, onContinue, selected]);

  useEffect(() => {
    if (error) errorRef.current?.focus();
  }, [error]);

  useEffect(() => {
    notePickerOpened();
  }, []);

  return (
    <main className="picker">
      <div className="picker__head">
        <img className="picker__mark" src={mark} alt="Spiral" width={352} height={566} />
        <h1>Which tools do you want?</h1>
      </div>
      <div className="picker__plates">
        {modules.map((module) => (
          <Plate
            key={module.id}
            module={module}
            on={on[module.id]}
            travel={travel === module.id}
            onToggle={() => toggle(module)}
          />
        ))}
      </div>
      <div className="picker__foot">
        <button
          type="button"
          className="picker__go"
          disabled={selected.length === 0 || busy}
          onClick={() => onContinue(selected)}
        >
          Continue
        </button>
        <p className="picker__later">Change this later in Settings.</p>
        {error ? (
          <p ref={errorRef} className="picker__error" role="alert" tabIndex={-1}>
            {error}
          </p>
        ) : null}
      </div>
    </main>
  );
}

interface PlateProps {
  module: ModuleState;
  on: boolean;
  travel: boolean;
  onToggle: () => void;
}

function Plate({ module, on, travel, onToggle }: PlateProps) {
  const wallpaper = module.id === "wallpaper";
  const line = !module.available
    ? (module.unavailableReason ?? "Resume needs macOS 13.")
    : wallpaper
      ? "Wallhaven, SFW only. Click to apply."
      : "PDF or Word out. No fact changes.";

  return (
    <button
      type="button"
      className="picker__choice"
      role="checkbox"
      aria-checked={module.available ? on : false}
      aria-disabled={module.available ? undefined : true}
      onClick={onToggle}
    >
      <span className="picker__plate">
        <span className="picker__art">
          <img className="picker__img" src={wallpaper ? wallpaperPlate : resumePlate} alt="" />
        </span>
        {on ? (
          <span className="picker__marks" data-travel={travel ? "from" : undefined} aria-hidden="true">
            <span className="mk tl" />
            <span className="mk tr" />
            <span className="mk bl" />
            <span className="mk br" />
          </span>
        ) : null}
      </span>
      <span className="picker__name-row">
        <span className="picker__box" aria-hidden="true" />
        <span className="picker__name">{wallpaper ? "Wallpaper" : "Resume"}</span>
      </span>
      <span className="picker__line">{line}</span>
    </button>
  );
}
