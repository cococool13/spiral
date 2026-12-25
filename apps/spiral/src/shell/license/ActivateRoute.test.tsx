import { fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { expect, it, vi } from "vitest";
import { ActivateRoute } from "./ActivateRoute";
import type { LicenseView } from "./types";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (cmd: string) => {
    if (cmd === "license_retry") return { kind: "needsActivation", offer: null };
    throw new Error(cmd);
  }),
}));

function Harness() {
  const [view, setView] = useState<LicenseView>({ kind: "retry", message: "Could not check." });
  return <ActivateRoute view={view} platform="macos" onView={setView} />;
}

it("drops the retry message once the license check answers", async () => {
  render(<Harness />);
  expect(screen.getByRole("alert").textContent).toBe("Could not check.");
  fireEvent.click(screen.getByRole("button", { name: "Try again" }));
  await vi.waitFor(() => expect(screen.queryByRole("button", { name: "Try again" })).toBeNull());
  expect(screen.queryByRole("alert")).toBeNull();
  expect(screen.getByRole("heading", { name: "Activate Spiral" })).toBeTruthy();
});
