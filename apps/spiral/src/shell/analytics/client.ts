import { POSTHOG_HOST, POSTHOG_KEY } from "./config";
import {
  isLicensingBuyUrl,
  mayLoad,
  platformLabel,
  readDoNotTrack,
  readGlobalPrivacyControl,
  sanitizeEvent,
  withDistinctId,
  type Activation,
  type AnalyticsRoute,
  type ToolName,
} from "./privacy";

export type { AnalyticsRoute } from "./privacy";

const ACTIVATED_KEY = "spiral.activated";

interface AnalyticsEvent {
  name: string;
  properties: Record<string, string>;
}

interface Sdk {
  register: (properties: Record<string, string>) => void;
  capture: (event: string, properties?: Record<string, unknown>) => void;
  opt_out_capturing: () => void;
  opt_in_capturing: (options?: { captureEventName?: false }) => void;
  has_opted_out_capturing: () => boolean;
  get_distinct_id: () => string;
}

export interface BeginInput {
  optedOut: boolean;
  platform: "macos" | "windows";
  version: string;
  route: AnalyticsRoute;
  testRun?: boolean;
}

type Phase = "pending" | "live" | "off";

let phase: Phase = "pending";
let sharing = true;
let userChose: boolean | null = null;
let sdk: Sdk | null = null;
let currentRoute: AnalyticsRoute = "picker";
let activationNoted = false;
let loadOnce: Promise<void> | null = null;
let lastInput: BeginInput | null = null;
const queue: AnalyticsEvent[] = [];

let readySettled = false;
let resolveReady: () => void = () => undefined;
let ready = newReady();

function newReady(): Promise<void> {
  readySettled = false;
  return new Promise((resolve) => {
    resolveReady = resolve;
  });
}

function settleReady(): void {
  readySettled = true;
  resolveReady();
}

function armReady(): void {
  if (readySettled) ready = newReady();
}

function track(name: string, properties: Record<string, string> = {}): void {
  if (!sharing || phase === "off") return;
  if (phase !== "live" || !sdk) {
    queue.push({ name, properties });
    return;
  }
  try {
    sdk.capture(name, properties);
  } catch {
    // Analytics never breaks the app.
  }
}

function noteActivation(activation: Activation): void {
  if (activationNoted) return;
  activationNoted = true;
  try {
    if (localStorage.getItem(ACTIVATED_KEY)) return;
    localStorage.setItem(ACTIVATED_KEY, activation);
  } catch {
    // Blocked storage still sends once per launch.
  }
  track("activated", { activation });
}

export function setAnalyticsRoute(route: AnalyticsRoute): void {
  currentRoute = route;
}

export function notePickerOpened(): void {
  track("picker_opened");
}

export function noteToolChosen(tool: ToolName): void {
  track("tool_chosen", { tool });
}

export function noteWallpaperApplied(): void {
  noteActivation("first_wallpaper_applied");
}

export function noteResumeExported(): void {
  noteActivation("first_resume_exported");
}

function gateFor(input: BeginInput) {
  return {
    key: POSTHOG_KEY,
    optedOut: input.optedOut,
    doNotTrack: readDoNotTrack(navigator),
    globalPrivacyControl: readGlobalPrivacyControl(navigator),
    testRun: input.testRun ?? import.meta.env.MODE === "test",
  };
}

function bind(instance: Sdk, input: BeginInput): void {
  sdk = instance;
  instance.register({ app: "spiral", platform: platformLabel(input.platform), version: input.version });
  if (!sharing) {
    queue.length = 0;
    phase = "off";
    instance.opt_out_capturing();
    return;
  }
  if (instance.has_opted_out_capturing()) {
    instance.opt_in_capturing({ captureEventName: false });
  }
  phase = "live";
  for (const event of queue.splice(0)) track(event.name, event.properties);
}

async function startSdk(input: BeginInput): Promise<void> {
  const loaded = await import("posthog-js");
  await new Promise<void>((resolve) => {
    let opened = false;
    loaded.default.init(POSTHOG_KEY, {
      api_host: POSTHOG_HOST,
      person_profiles: "identified_only",
      persistence: "localStorage",
      respect_dnt: true,
      autocapture: false,
      capture_pageview: false,
      capture_pageleave: false,
      disable_session_recording: true,
      disable_surveys: true,
      advanced_disable_flags: true,
      capture_exceptions: false,
      disable_external_dependency_loading: true,
      before_send: (event) => sanitizeEvent(event, currentRoute),
      loaded: (instance) => {
        opened = true;
        bind(instance, input);
        resolve();
      },
    });
    if (!opened) {
      phase = "off";
      queue.length = 0;
      loadOnce = null;
      resolve();
    }
  });
}

export function begin(input: BeginInput): Promise<void> {
  lastInput = input;
  currentRoute = input.route;
  const allowed = userChose !== false && mayLoad(gateFor(input));
  if (!allowed) {
    sharing = false;
    queue.length = 0;
    phase = "off";
    settleReady();
    return Promise.resolve();
  }
  sharing = true;
  phase = "pending";
  if (loadOnce) return loadOnce;
  armReady();
  loadOnce = startSdk(input)
    .catch(() => {
      phase = "off";
      queue.length = 0;
      loadOnce = null;
    })
    .finally(() => {
      settleReady();
    });
  return loadOnce;
}

export function setSharing(share: boolean): void {
  userChose = share;
  sharing = share;
  if (!share) {
    queue.length = 0;
    if (phase === "live") phase = "off";
    sdk?.opt_out_capturing();
    return;
  }
  if (sdk) {
    phase = "live";
    sdk.opt_in_capturing({ captureEventName: false });
    return;
  }
  if (lastInput) {
    void begin({ ...lastInput, optedOut: false });
  }
}

export async function checkoutUrl(url: string): Promise<string> {
  if (!isLicensingBuyUrl(url)) return url;
  if (phase === "pending" && sharing) {
    await Promise.race([
      ready,
      new Promise<void>((resolve) => {
        setTimeout(resolve, 2000);
      }),
    ]);
  }
  if (phase !== "live" || !sharing || !sdk) return url;
  return withDistinctId(url, sdk.get_distinct_id());
}
