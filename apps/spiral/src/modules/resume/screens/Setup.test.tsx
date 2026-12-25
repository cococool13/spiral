import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { Setup } from "./Setup";

const useRulesOnly = vi.fn(async () => undefined);
const saveEngine = vi.fn(async (..._args: string[]) => undefined);
const saveApiKey = vi.fn(async (..._args: string[]) => undefined);
const model = { id: "m", name: "Model", note: "", size: "2 GB", installed: false, path: "", inUse: false };

vi.mock("../api", () => ({
  useRulesOnly: () => useRulesOnly(),
  saveApiKey: (...args: string[]) => saveApiKey(...args),
  saveEngine: (...args: string[]) => saveEngine(...args),
  offlineModelStatus: async () => ({ available: true, models: [model] }),
  downloadOfflineModel: async () => ({ available: true, models: [{ ...model, installed: true, inUse: true }] }),
}));

describe("Setup", () => {
  beforeEach(() => vi.clearAllMocks());

  it("offers a model, a key, and rules, and skip finishes setup", async () => {
    const onDone = vi.fn();
    render(<Setup onDone={onDone} />);
    expect(screen.getByRole("button", { name: /Download a model/ })).toBeTruthy();
    expect(screen.getByRole("button", { name: /Use an API key/ })).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: /Rules only/ }));
    await waitFor(() => expect(useRulesOnly).toHaveBeenCalled());
    expect(saveEngine).not.toHaveBeenCalled();
    expect(onDone).toHaveBeenCalled();
  });

  it("saves the key for the chosen service", async () => {
    const onDone = vi.fn();
    render(<Setup onDone={onDone} />);
    fireEvent.click(screen.getByRole("button", { name: /Use an API key/ }));
    fireEvent.change(screen.getByLabelText("Service"), { target: { value: "openai" } });
    fireEvent.change(screen.getByLabelText("Paste your key"), { target: { value: "sk-openai" } });
    fireEvent.click(screen.getByRole("button", { name: "Save the key and continue" }));
    await waitFor(() => expect(onDone).toHaveBeenCalled());
    expect(saveApiKey).toHaveBeenCalledWith("openai", "sk-openai");
  });

  it("uses the model on this computer once it is downloaded", async () => {
    const onDone = vi.fn();
    render(<Setup onDone={onDone} />);
    fireEvent.click(screen.getByRole("button", { name: /Download a model/ }));
    fireEvent.click(await screen.findByRole("button", { name: "Download, 2 GB" }));
    await waitFor(() => expect(onDone).toHaveBeenCalled());
    expect(saveEngine).toHaveBeenCalledWith("local", "", "");
  });
});
