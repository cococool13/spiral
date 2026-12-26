import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, it, vi } from "vitest";
import { Browse } from "./Browse";
import { Frame } from "./state";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

afterEach(cleanup);

it("does not announce a search before the person agrees to a new source", async () => {
  invoke.mockImplementation(async (cmd: string) =>
    cmd === "wallpaper_search" ? { items: [], page: 1, lastPage: 1 } : undefined,
  );
  await act(async () => {
    render(
      <Frame>
        <Browse platform="macos" />
      </Frame>,
    );
  });
  invoke.mockClear();
  await act(async () => {
    fireEvent.click(screen.getByRole("radio", { name: "Space" }));
  });
  expect(screen.getByText("Before Spiral asks")).toBeTruthy();
  expect(invoke).not.toHaveBeenCalledWith("wallpaper_search", expect.anything());
  expect(screen.queryByText(/^Searching/)).toBeNull();
});
