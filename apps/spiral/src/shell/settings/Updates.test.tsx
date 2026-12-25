import type { Update } from "@tauri-apps/plugin-updater";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Updates } from "./Updates";

const check = vi.hoisted(() => vi.fn());
const relaunch = vi.hoisted(() => vi.fn());

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/app", () => ({ getVersion: async () => "2.0.0" }));
vi.mock("@tauri-apps/plugin-updater", () => ({ check }));
vi.mock("@tauri-apps/plugin-process", () => ({ relaunch }));

function show(downloadAndInstall?: () => Promise<void>) {
  const update = downloadAndInstall ? ({ version: "2.1.0", downloadAndInstall } as unknown as Update) : null;
  render(
    <Updates
      settings={{ launchAtLogin: false, autoUpdateCheck: true, fitMode: "fill", analyticsOptOut: false }}
      knownUpdate={update}
      onSettings={vi.fn()}
      onUpdateFound={vi.fn()}
    />,
  );
}

beforeEach(() => {
  check.mockReset();
  relaunch.mockReset();
});
afterEach(cleanup);

describe("Updates", () => {
  it("says a failed install failed, and offers it again", async () => {
    show(() => Promise.reject(new Error("disk full")));
    fireEvent.click(screen.getByRole("button", { name: "Update and restart" }));
    expect(await screen.findByText("Spiral 2.1.0 did not install. Try again.")).toBeTruthy();
    expect((screen.getByRole("button", { name: "Update and restart" }) as HTMLButtonElement).disabled).toBe(false);
    expect(screen.queryByText(/didn't reach GitHub/)).toBeNull();
    expect(relaunch).not.toHaveBeenCalled();
  });

  it("says the update is installed when only the restart fails", async () => {
    relaunch.mockRejectedValue("no");
    show(() => Promise.resolve());
    fireEvent.click(screen.getByRole("button", { name: "Update and restart" }));
    expect(await screen.findByText("Spiral 2.1.0 is installed. Quit Spiral and open it again.")).toBeTruthy();
  });

  it("blames the network only when the check fails", async () => {
    check.mockRejectedValue("offline");
    show();
    fireEvent.click(screen.getByRole("button", { name: "Check for updates" }));
    expect(await screen.findByText(/didn't reach GitHub/)).toBeTruthy();
  });
});
