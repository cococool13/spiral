import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn());
const posthogLoads = vi.hoisted(() => ({ loads: 0 }));

vi.mock("@tauri-apps/api/core", () => ({
  invoke,
}));

vi.mock("posthog-js", () => {
  posthogLoads.loads += 1;
  return { default: { init() { return undefined; } } };
});

const check = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/plugin-updater", () => ({ check }));

vi.mock("@tauri-apps/plugin-process", () => ({
  relaunch: vi.fn(async () => undefined),
}));

vi.mock("@tauri-apps/api/app", () => ({
  getVersion: vi.fn(async () => "2.0.0"),
}));

// The tools themselves are not under test; their rooms stay empty.
vi.mock("../modules/registry", () => {
  const tool = (title: string) => ({ title, Glyph: () => null, load: () => new Promise(() => undefined) });
  return { MODULES: { wallpaper: tool("Wallpaper"), resume: tool("Resume") } };
});

const general = { launchAtLogin: false, autoUpdateCheck: true, fitMode: "fill", analyticsOptOut: false };

function boot(patch: object = {}) {
  window.__SPIRAL_BOOT__ = { ...(window.__SPIRAL_BOOT__ as object), ...patch };
}

describe("shell", () => {
  beforeEach(() => {
    invoke.mockReset();
    check.mockReset();
    check.mockResolvedValue(null);
    window.__SPIRAL_BOOT__ = {
      version: "2.0.0",
      platform: "macos",
      modules: [
        { id: "wallpaper", enabled: true, available: true, unavailableReason: null },
        { id: "resume", enabled: true, available: true, unavailableReason: null },
      ],
      start: { kind: "picker", preselect: ["wallpaper", "resume"] },
      capabilities: { pinAllSpaces: false },
    };
  });
  afterEach(cleanup);

  /** Opens a licensed Shell straight in a tool, then its settings. */
  async function openSettings(handle: (cmd: string, args?: Record<string, unknown>) => unknown = () => undefined) {
    invoke.mockImplementation(async (cmd: string, args?: Record<string, unknown>) => {
      const handled = await handle(cmd, args);
      if (handled !== undefined) return handled;
      if (cmd === "license_view") return { kind: "licensed", grace: false, key: "LIC1", device: "" };
      if (cmd === "general_view") return general;
      if (cmd === "general_update") return args?.settings;
      if (cmd === "rename_offer") return { visible: false, otherCopy: null };
      if (cmd === "thumb_cache_size") return 0;
      if (cmd === "provider_view") return { kind: "absent" };
      return undefined;
    });
    const { default: Shell } = await import("./Shell");
    render(<Shell />);
    fireEvent.click(await screen.findByRole("button", { name: "Settings" }));
    await screen.findByRole("switch", { name: "Launch at login" });
  }

  it("keeps the license offer off the picker while the check is running", async () => {
    let release: (value: unknown) => void = () => undefined;
    const pending = new Promise((resolve) => {
      release = resolve;
    });
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "license_view") return pending;
      if (cmd === "general_view") {
        return {
          launchAtLogin: false,
          autoUpdateCheck: false,
          fitMode: "fill",
          analyticsOptOut: false,
        };
      }
      return undefined;
    });

    const { default: Shell } = await import("./Shell");
    render(<Shell />);

    expect(screen.getByRole("heading", { name: "Which tools do you want?" })).toBeTruthy();
    expect(screen.queryByText(/found your key/)).toBeNull();

    await act(async () => {
      release({ kind: "needsActivation", offer: "wallpaper" });
      await pending;
    });
    expect(screen.queryByText(/found your key/)).toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Continue" }));
    expect(await screen.findByText("Spiral found your key from Spiral Wallpaper.")).toBeTruthy();
  });

  it("does not load posthog while the picker is showing in a test run", async () => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "general_view") return general;
      if (cmd === "license_view") return new Promise(() => undefined);
      return undefined;
    });
    const { default: Shell } = await import("./Shell");
    render(<Shell />);
    await act(async () => {
      await Promise.resolve();
    });
    expect(posthogLoads.loads).toBe(0);
  });

  it("clears the save error once a later tool change saves", async () => {
    boot({ start: { kind: "module", id: "wallpaper" } });
    let fail = true;
    await openSettings((cmd) => {
      if (cmd === "modules_set" && fail) throw "disk_full";
      return undefined;
    });
    fireEvent.click(screen.getByRole("tab", { name: "Tools" }));
    fireEvent.click(await screen.findByRole("switch", { name: "Resume" }));
    expect(await screen.findByText("Spiral could not save this choice. Try again.")).toBeTruthy();

    fail = false;
    fireEvent.click(screen.getByRole("switch", { name: "Resume" }));
    await waitFor(() =>
      expect(screen.getByRole("switch", { name: "Resume" }).getAttribute("aria-checked")).toBe("false"),
    );
    expect(screen.queryByText("Spiral could not save this choice. Try again.")).toBeNull();
  });

  it("checks for an update once, whatever settings change", async () => {
    boot({ start: { kind: "module", id: "wallpaper" } });
    await openSettings();
    expect(check).toHaveBeenCalledTimes(1);
    const login = screen.getByRole("switch", { name: "Launch at login" });
    fireEvent.click(login);
    await waitFor(() => expect(invoke).toHaveBeenCalledWith("general_update", expect.anything()));
    await act(async () => undefined);
    expect(login.getAttribute("aria-checked")).toBe("true");
    expect(check).toHaveBeenCalledTimes(1);
  });

  it.each([
    ["macos", { metaKey: true }, { ctrlKey: true }],
    ["windows", { ctrlKey: true }, { metaKey: true }],
  ])("uses the platform's own command key on %s", async (platform, command, other) => {
    boot({ platform, start: { kind: "module", id: "wallpaper" } });
    await openSettings();
    fireEvent.keyDown(window, { key: ",", ...other });
    expect(screen.getByRole("tab", { name: "General" })).toBeTruthy();
    fireEvent.keyDown(window, { key: ",", ...command });
    expect(screen.queryByRole("tab", { name: "General" })).toBeNull();
  });

  it("opens the only tool with the shortcut its tab advertises", async () => {
    boot({
      start: { kind: "module", id: "resume" },
      modules: [
        { id: "wallpaper", enabled: false, available: true, unavailableReason: null },
        { id: "resume", enabled: true, available: true, unavailableReason: null },
      ],
    });
    await openSettings();
    expect(screen.getByRole("tab", { name: "Resume" }).getAttribute("aria-keyshortcuts")).toBe("Meta+1");
    fireEvent.keyDown(window, { key: "1", metaKey: true });
    expect(screen.queryByRole("tab", { name: "General" })).toBeNull();
  });
});
