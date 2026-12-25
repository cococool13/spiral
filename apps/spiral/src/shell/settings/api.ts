import { invoke } from "@tauri-apps/api/core";
import { isRecord } from "../../boot";

export type FitMode = "fill" | "fit" | "center";

export interface GeneralSettings {
  launchAtLogin: boolean;
  autoUpdateCheck: boolean;
  fitMode: FitMode;
  analyticsOptOut: boolean;
}

const FIT_MODES = new Set<FitMode>(["fill", "fit", "center"]);

export function parseGeneral(value: unknown): GeneralSettings {
  if (!isRecord(value) || typeof value.launchAtLogin !== "boolean") {
    throw new Error("Spiral could not read settings.");
  }
  if (typeof value.autoUpdateCheck !== "boolean" || typeof value.fitMode !== "string") {
    throw new Error("Spiral could not read settings.");
  }
  if (typeof value.analyticsOptOut !== "boolean" || !FIT_MODES.has(value.fitMode as FitMode)) {
    throw new Error("Spiral could not read settings.");
  }
  return {
    launchAtLogin: value.launchAtLogin,
    autoUpdateCheck: value.autoUpdateCheck,
    fitMode: value.fitMode as FitMode,
    analyticsOptOut: value.analyticsOptOut,
  };
}

export function generalView(): Promise<GeneralSettings> {
  return invoke("general_view").then(parseGeneral);
}

export function generalUpdate(settings: GeneralSettings): Promise<GeneralSettings> {
  return invoke("general_update", { settings }).then(parseGeneral);
}

/** Shows the change at once, then saves it. Puts `previous` back and returns
 *  the message to show when the save fails. */
export async function saveGeneral(
  previous: GeneralSettings,
  next: GeneralSettings,
  onSettings: (settings: GeneralSettings) => void,
): Promise<string | null> {
  onSettings(next);
  try {
    onSettings(await generalUpdate(next));
    return null;
  } catch {
    onSettings(previous);
    return "That setting did not save. Try again.";
  }
}
