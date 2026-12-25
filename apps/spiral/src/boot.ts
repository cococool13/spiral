export type ModuleId = "wallpaper" | "resume";

export interface ModuleState {
  id: ModuleId;
  enabled: boolean;
  available: boolean;
  unavailableReason: string | null;
}

export type Start =
  | { kind: "picker"; preselect: ModuleId[] }
  | { kind: "module"; id: ModuleId };

export interface BootState {
  version: string;
  platform: "macos" | "windows";
  modules: ModuleState[];
  start: Start;
  /** Native features this machine can run, decided by Rust at launch. */
  capabilities: NativeCapabilities;
}

export interface NativeCapabilities {
  /** Pin wallpaper to all Spaces: macOS 13+ with Spiral Live in the bundle. */
  pinAllSpaces: boolean;
}

const NO_NATIVE: NativeCapabilities = { pinAllSpaces: false };

export const MODULE_IDS: readonly ModuleId[] = ["wallpaper", "resume"];

function bootError(detail: string): Error {
  return new Error(`Spiral could not read its start state. ${detail}`);
}

let cached: BootState | undefined;

export function readBoot(value: unknown): BootState {
  const boot = parseBoot(value);
  cached = boot;
  return boot;
}

/** The platform Rust reported; macOS before boot is read. */
export function platform(): BootState["platform"] {
  return cached?.platform ?? "macos";
}

export function isAvailable(modules: ModuleState[], id: ModuleId): boolean {
  return modules.find((module) => module.id === id)?.available ?? false;
}

/** What Rust said this machine can run; all off before boot is read. */
export function nativeCapabilities(): NativeCapabilities {
  return cached?.capabilities ?? NO_NATIVE;
}

function parseBoot(value: unknown): BootState {
  if (!isRecord(value)) {
    throw bootError("The boot value is missing.");
  }
  if (typeof value.version !== "string" || value.version.length === 0) {
    throw bootError("The version is missing.");
  }
  if (value.platform !== "macos" && value.platform !== "windows") {
    throw bootError("The platform is missing.");
  }
  if (!Array.isArray(value.modules)) {
    throw bootError("The module list is missing.");
  }
  const modules = value.modules.map(parseModule);
  for (const id of MODULE_IDS) {
    if (!modules.some((module) => module.id === id)) {
      throw bootError("A tool is missing.");
    }
  }
  return {
    version: value.version,
    platform: value.platform,
    modules,
    start: parseStart(value.start),
    capabilities: parseCapabilities(value.capabilities),
  };
}

function parseCapabilities(value: unknown): NativeCapabilities {
  if (!isRecord(value) || typeof value.pinAllSpaces !== "boolean") {
    throw bootError("The capability list is missing.");
  }
  return { pinAllSpaces: value.pinAllSpaces };
}

function parseModule(value: unknown): ModuleState {
  if (!isRecord(value) || !isModuleId(value.id)) {
    throw bootError("A tool entry is missing.");
  }
  if (typeof value.enabled !== "boolean" || typeof value.available !== "boolean") {
    throw bootError("A tool flag is missing.");
  }
  if (value.unavailableReason !== null && typeof value.unavailableReason !== "string") {
    throw bootError("A tool reason is missing.");
  }
  return {
    id: value.id,
    enabled: value.enabled,
    available: value.available,
    unavailableReason: value.unavailableReason,
  };
}

function parseStart(value: unknown): Start {
  if (!isRecord(value)) {
    throw bootError("The start route is missing.");
  }
  if (value.kind === "picker") {
    if (!Array.isArray(value.preselect) || !value.preselect.every(isModuleId)) {
      throw bootError("The preselect list is missing.");
    }
    return { kind: "picker", preselect: value.preselect };
  }
  if (value.kind === "module" && isModuleId(value.id)) {
    return { kind: "module", id: value.id };
  }
  throw bootError("The start route is missing.");
}

function isModuleId(value: unknown): value is ModuleId {
  return value === "wallpaper" || value === "resume";
}

export function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

declare global {
  interface Window {
    __SPIRAL_BOOT__?: unknown;
  }
}
