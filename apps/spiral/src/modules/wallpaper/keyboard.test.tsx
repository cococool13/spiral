import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { readBoot } from "../../boot";
import { WallpaperGrid } from "./grid";
import { QuickLook } from "./QuickLook";
import { Frame, useWallpaper } from "./state";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

const items = ["w-a", "w-b", "w-c", "n-PIA1"].map((id) => ({
  id,
  resolution: "3840x2160",
  ...(id === "n-PIA1" ? { credit: { line: "NASA/JPL", licence: "", page: "images.nasa.gov/details/PIA1" } } : {}),
}));

function Log() {
  return (
    <ul>
      {useWallpaper().activity.map((entry) => (
        <li key={entry.id}>{entry.text}</li>
      ))}
    </ul>
  );
}

function Harness({ onActive }: { onActive: (index: number) => void }) {
  return (
    <Frame>
      <WallpaperGrid items={items} platform="macos" activeTile={0} onActiveTile={onActive} />
      <QuickLook items={items} platform="macos" onStep={onActive} />
      <Log />
    </Frame>
  );
}

beforeEach(() => {
  invoke.mockReset();
  invoke.mockImplementation(async (cmd: string) =>
    cmd === "wallpaper_apply" ? { displays: 1 } : undefined,
  );
  readBoot({
    version: "2.0.0",
    platform: "macos",
    modules: [
      { id: "wallpaper", enabled: true, available: true, unavailableReason: null },
      { id: "resume", enabled: true, available: true, unavailableReason: null },
    ],
    start: { kind: "module", id: "wallpaper" },
    bench: false,
    capabilities: { pinAllSpaces: true, pinReason: null },
  });
});

afterEach(cleanup);

describe("wallpaper keyboard", () => {
  it("moves through the grid with the arrow keys, Home and End", () => {
    const onActive = vi.fn();
    render(<Harness onActive={onActive} />);
    const tiles = screen.getAllByRole("button", { name: /Set as wallpaper/ });
    tiles[0]?.focus();
    fireEvent.keyDown(tiles[0] as HTMLElement, { key: "ArrowRight" });
    expect(document.activeElement).toBe(tiles[1]);
    expect(onActive).toHaveBeenLastCalledWith(1);
    fireEvent.keyDown(tiles[1] as HTMLElement, { key: "End" });
    expect(document.activeElement).toBe(tiles[3]);
    fireEvent.keyDown(tiles[3] as HTMLElement, { key: "Home" });
    expect(document.activeElement).toBe(tiles[0]);
  });

  it("keeps one tile in the tab order", () => {
    render(<Harness onActive={vi.fn()} />);
    const tabbable = screen
      .getAllByRole("button", { name: /Set as wallpaper/ })
      .filter((tile) => tile.tabIndex === 0);
    expect(tabbable).toHaveLength(1);
  });

  it("opens quick look on Space, sets on Return, closes on Esc", async () => {
    render(<Harness onActive={vi.fn()} />);
    const first = screen.getAllByRole("button", { name: /Set as wallpaper/ })[0] as HTMLElement;
    first.focus();
    fireEvent.keyDown(first, { key: " " });
    const look = screen.getByRole("dialog", { name: /Quick look/ });
    expect(document.activeElement).toBe(look);

    await act(async () => {
      fireEvent.keyDown(look, { key: "Enter" });
    });
    expect(invoke).toHaveBeenCalledWith("wallpaper_apply", { id: "w-a" });

    fireEvent.keyDown(screen.getByRole("dialog"), { key: "Escape" });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("leaves Return and Space to the focused button, and logs the item's own page", async () => {
    const pin = {
      available: true,
      reason: null,
      pinned: false,
      running: false,
      keepAfterRestart: false,
      loginItem: "off",
      error: null,
    };
    invoke.mockImplementation(async (cmd: string) => {
      if (cmd === "wallpaper_apply") return { displays: 1 };
      if (cmd === "wallpaper_pin_state") return pin;
      if (cmd === "wallpaper_pin_all_spaces") return { ...pin, pinned: true, running: true };
      return undefined;
    });
    render(<Harness onActive={vi.fn()} />);
    const tile = screen.getAllByRole("button", { name: /Set as wallpaper/ })[3] as HTMLElement;
    tile.focus();
    await act(async () => {
      fireEvent.click(tile);
    });
    fireEvent.keyDown(screen.getAllByRole("button", { name: /Set as wallpaper/ })[0] as HTMLElement, { key: " " });
    for (let step = 0; step < 3; step += 1) fireEvent.keyDown(screen.getByRole("dialog"), { key: "ArrowRight" });
    const button = await screen.findByRole("button", { name: "Pin to all Spaces" });
    button.focus();
    invoke.mockClear();

    // fireEvent returns false when the handler stopped the button's own click.
    expect(fireEvent.keyDown(button, { key: "Enter" })).toBe(true);
    expect(fireEvent.keyDown(button, { key: " " })).toBe(true);
    expect(screen.getByRole("dialog")).toBeTruthy();
    expect(invoke).not.toHaveBeenCalledWith("wallpaper_apply", expect.anything());

    await act(async () => {
      fireEvent.click(button);
    });
    expect(screen.getByText(/Pinned images.nasa.gov\/details\/PIA1 to all Spaces/)).toBeTruthy();
  });
});
