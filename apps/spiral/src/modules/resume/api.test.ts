import { beforeEach, describe, expect, it, vi } from "vitest";
import { parsePastedText, saveApiKey, takeImportedText } from "./api";

const invoke = vi.hoisted(() => vi.fn());

vi.mock("@tauri-apps/api/core", () => ({
  invoke,
  convertFileSrc: (path: string) => path,
  Channel: class {},
}));

describe("resume api", () => {
  beforeEach(() => invoke.mockReset());

  it("forgets pasted text that could not be read", async () => {
    invoke.mockRejectedValueOnce("The resume engine stopped.");
    await expect(parsePastedText("Ada")).rejects.toBe("The resume engine stopped.");
    expect(takeImportedText()).toBe("");
    invoke.mockResolvedValueOnce({});
    await parsePastedText("Ada");
    expect(takeImportedText()).toBe("Ada");
  });

  it("chooses the service before it saves its key", async () => {
    invoke.mockImplementation(async (command: string) => (command === "provider_set" ? { kind: "present" } : {}));
    await saveApiKey("openai", " sk-openai ");
    expect(invoke.mock.calls.map(([command, args]) => [command, args.call?.type ?? args.key])).toEqual([
      ["resume", "save_engine"],
      ["provider_set", "sk-openai"],
      ["resume", "engine_info"],
    ]);
  });
});
