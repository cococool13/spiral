import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { BootState } from "../../boot";
import type { GalleryItem } from "./types";

const invoke = vi.hoisted(() => vi.fn());

vi.mock("@tauri-apps/api/core", () => ({
  invoke,
}));

const boot: BootState = {
  version: "2.0.0",
  platform: "macos",
  modules: [
    { id: "wallpaper", enabled: true, available: true, unavailableReason: null },
    { id: "resume", enabled: true, available: true, unavailableReason: null },
  ],
  start: { kind: "module", id: "wallpaper" },
  capabilities: { pinAllSpaces: false },
};

function tiles(count: number): GalleryItem[] {
  return Array.from({ length: count }, (_, index) => ({
    id: `w-t${index}`,
    resolution: "1920x1080",
  }));
}

async function loadGrid() {
  vi.resetModules();
  const bootMod = await import("../../boot");
  const grid = await import("./grid");
  const state = await import("./state");
  // The grid reads apply state from the module frame, as it does in the app.
  function WallpaperGrid(props: Parameters<typeof grid.WallpaperGrid>[0]) {
    return (
      <state.Frame>
        <grid.WallpaperGrid {...props} />
      </state.Frame>
    );
  }
  return { readBoot: bootMod.readBoot, WallpaperGrid };
}

beforeEach(() => {
  invoke.mockReset();
  invoke.mockResolvedValue(undefined);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("wallpaper grid", () => {
  it("shows On this Space after apply", async () => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "wallpaper_apply") return { displays: 1 };
      return undefined;
    });
    const { readBoot, WallpaperGrid } = await loadGrid();
    readBoot(boot);
    render(
      <WallpaperGrid items={tiles(1)} platform="macos" activeTile={0} onActiveTile={() => undefined} />,
    );
    fireEvent.click(screen.getByRole("button", { name: /Set as wallpaper/ }));
    expect((await screen.findAllByText("On this Space")).length).toBeGreaterThan(0);
    expect(invoke).toHaveBeenCalledWith("wallpaper_apply", { id: "w-t0" });
  });

  it("names the screen when apply fails", async () => {
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "wallpaper_apply") throw "apply_failed:Studio Display";
      return undefined;
    });
    const { readBoot, WallpaperGrid } = await loadGrid();
    readBoot(boot);
    render(
      <WallpaperGrid items={tiles(1)} platform="macos" activeTile={0} onActiveTile={() => undefined} />,
    );
    fireEvent.click(screen.getByRole("button", { name: /Set as wallpaper/ }));
    const copy =
      "The image downloaded. It couldn't be set on Studio Display. Restart Spiral, then try again.";
    expect((await screen.findAllByText(copy)).length).toBeGreaterThan(0);
  });

  it("stages the full image after a 250 ms hover", async () => {
    vi.useFakeTimers();
    const { readBoot, WallpaperGrid } = await loadGrid();
    readBoot(boot);
    render(
      <WallpaperGrid items={tiles(1)} platform="macos" activeTile={0} onActiveTile={() => undefined} />,
    );
    fireEvent.mouseEnter(screen.getByRole("figure"));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(249);
    });
    expect(invoke).not.toHaveBeenCalledWith("wallpaper_stage_full", { id: "w-t0" });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1);
    });
    expect(invoke).toHaveBeenCalledWith("wallpaper_stage_full", { id: "w-t0" });
  });
});
