import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { EngineInfo } from "../lib/types";
import { EngineSettings } from "./EngineSettings";

const base: EngineInfo = {
  provider: "anthropic",
  model: "claude-opus-5-6",
  baseUrl: "",
  hasKey: false,
  host: "api.anthropic.com",
  keyUrl: "https://console.anthropic.com/settings/keys",
  needsSetup: false,
};

const engineInfo = vi.fn(async (): Promise<EngineInfo> => base);
const saveApiKey = vi.fn(async (_provider: string, _key: string, _model: string, _baseUrl: string): Promise<EngineInfo> => ({ ...base, hasKey: true }));
const clearApiKey = vi.fn(async (_provider: string): Promise<EngineInfo> => base);
const saveEngine = vi.fn(async (_provider: string, _model: string, _baseUrl: string): Promise<EngineInfo> => base);
const useRulesOnly = vi.fn(async (): Promise<EngineInfo> => ({ ...base, rulesOnly: true }));

vi.mock("../api", () => ({
  engineInfo: () => engineInfo(),
  // The offline panel has its own tests; here it only needs to render.
  offlineModelStatus: async () => ({
    available: false,
    models: [],
  }),
  downloadOfflineModel: vi.fn(),
  removeOfflineModel: vi.fn(),
  saveApiKey: (...args: [string, string, string, string]) => saveApiKey(...args),
  clearApiKey: (provider: string) => clearApiKey(provider),
  saveEngine: (...args: [string, string, string]) => saveEngine(...args),
  useRulesOnly: () => useRulesOnly(),
}));

describe("EngineSettings", () => {
  beforeEach(() => vi.clearAllMocks());

  it("names the exact host the key will be sent to, before anything is sent", async () => {
    render(<EngineSettings />);
    await waitFor(() => expect(screen.getByText(/api\.anthropic\.com/)).toBeTruthy());
  });

  /** Decision 12. A student who pastes their ChatGPT password here has been
   *  failed by the copy, not by themselves. */
  it("states that an API key is not a subscription", async () => {
    render(<EngineSettings />);
    await waitFor(() => screen.getByText(/This is an API key/));
    expect(screen.getByText(/billed separately/)).toBeTruthy();
  });

  it("names the service tightening uses", async () => {
    engineInfo.mockResolvedValueOnce({ ...base, hasKey: true });
    render(<EngineSettings />);
    await waitFor(() => expect(screen.getByText("Tightening uses Claude.")).toBeTruthy());
  });

  it("names rules only when that mode is on", async () => {
    engineInfo.mockResolvedValueOnce({ ...base, rulesOnly: true });
    render(<EngineSettings />);
    await waitFor(() =>
      expect(screen.getByText("Rules only. Tightening does not call a model.")).toBeTruthy(),
    );
  });

  /** The key must never be rendered into the DOM in readable form, and must
   *  never come back from Rust — the field starts empty and clears on save. */
  it("keeps the key field masked, empty on load, and clears it after saving", async () => {
    render(<EngineSettings />);
    const field = (await screen.findByLabelText(/Paste your key/)) as HTMLInputElement;
    expect(field.type).toBe("password");
    expect(field.value).toBe("");

    fireEvent.change(field, { target: { value: "sk-ant-secret" } });
    fireEvent.click(screen.getByRole("button", { name: "Save the key" }));

    await waitFor(() => expect(saveApiKey).toHaveBeenCalledWith("anthropic", "sk-ant-secret", base.model, ""));
    await waitFor(() => expect((field as HTMLInputElement).value).toBe(""));
  });

  it("will not save an empty key", async () => {
    render(<EngineSettings />);
    await screen.findByLabelText(/Paste your key/);
    const save = screen.getByRole("button", { name: "Save the key" });
    expect(save.getAttribute("aria-disabled")).toBe("true");
    fireEvent.click(save);
    expect(saveApiKey).not.toHaveBeenCalled();
  });

  it("offers removal only once a key exists", async () => {
    engineInfo.mockResolvedValueOnce({ ...base, hasKey: true });
    render(<EngineSettings />);

    await waitFor(() => expect(screen.getByRole("button", { name: "Remove the key" })).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: "Remove the key" }));
    await waitFor(() => expect(clearApiKey).toHaveBeenCalledWith("anthropic"));
    await waitFor(() => expect(screen.queryByRole("button", { name: "Remove the key" })).toBeNull());
  });

  it("hides removal when there is no key", async () => {
    render(<EngineSettings />);
    await screen.findByLabelText(/Paste your key/);
    expect(screen.queryByRole("button", { name: "Remove the key" })).toBeNull();
  });

  /** The offline engine needs no credential, so the key section is not shown
   *  at all — an empty key field there would be a question with no answer. */
  it("hides the key section entirely for the offline engine", async () => {
    engineInfo.mockResolvedValueOnce({
      ...base,
      provider: "local",
      host: "127.0.0.1",
      keyUrl: "",
    });
    render(<EngineSettings />);
    await waitFor(() => expect(screen.getByText(/Wording engine/)).toBeTruthy());
    expect(screen.queryByLabelText(/Paste your key/)).toBeNull();
    expect(screen.queryByText(/billed separately/)).toBeNull();
  });

  /** The base URL field only renders once "compatible" is the chosen provider,
   *  so choosing must not save — a save would be rejected for the very field
   *  the user has not been shown yet, and no custom endpoint would be
   *  reachable. */
  it("lets a custom service be chosen and its base URL entered before saving", async () => {
    render(<EngineSettings />);
    await screen.findByLabelText("Service");

    fireEvent.change(screen.getByLabelText("Service"), { target: { value: "compatible" } });

    // Choosing does not save — so nothing can reject it for being incomplete.
    expect(saveEngine).not.toHaveBeenCalled();
    // …and the field needed to complete it is now on screen.
    expect(screen.getByLabelText("Base URL")).toBeTruthy();

    fireEvent.change(screen.getByLabelText("Base URL"), {
      target: { value: "http://localhost:11434/v1" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save this service" }));
    await waitFor(() => expect(saveEngine).toHaveBeenCalled());
  });

  /** Decision 11: "A 'get your key' helper deep-links to each provider's
   *  console." */
  it("offers a way to get a key, and hides it where there is nowhere to go", async () => {
    render(<EngineSettings />);
    await waitFor(() => expect(screen.getByRole("button", { name: "Get your key" })).toBeTruthy());
  });

  it("hides the key helper for a custom endpoint, which is the user's own service", async () => {
    engineInfo.mockResolvedValueOnce({
      ...base,
      provider: "compatible",
      baseUrl: "http://localhost:11434/v1",
      host: "localhost:11434",
      keyUrl: "",
    });
    render(<EngineSettings />);
    await screen.findByLabelText(/Paste your key/);
    expect(screen.queryByRole("button", { name: "Get your key" })).toBeNull();
  });

  it("saves a key for the service on screen, not the one that was loaded", async () => {
    saveEngine.mockResolvedValueOnce({ ...base, provider: "openai", model: "gpt-5", host: "api.openai.com" });
    render(<EngineSettings />);
    fireEvent.change(await screen.findByLabelText("Service"), { target: { value: "openai" } });
    await screen.findByText(/sent only to api\.openai\.com/);
    expect(saveEngine).toHaveBeenCalledWith("openai", "", "");

    fireEvent.change(screen.getByLabelText(/Paste your key/), { target: { value: "sk-openai" } });
    fireEvent.click(screen.getByRole("button", { name: "Save the key" }));
    await waitFor(() => expect(saveApiKey).toHaveBeenCalledWith("openai", "sk-openai", "gpt-5", ""));
  });

  it("puts a saved key to use after rules only was chosen", async () => {
    engineInfo.mockResolvedValueOnce({ ...base, hasKey: true, rulesOnly: true });
    saveEngine.mockResolvedValueOnce({ ...base, hasKey: true, rulesOnly: false });
    render(<EngineSettings />);
    await screen.findByText("Rules only. Your saved key is not used.");
    fireEvent.change(screen.getByLabelText("Service"), { target: { value: "anthropic" } });
    expect(await screen.findByText("Tightening uses Claude.")).toBeTruthy();
  });

  it("shows why the settings did not load", async () => {
    engineInfo.mockRejectedValueOnce("The resume engine stopped.");
    render(<EngineSettings />);
    expect(await screen.findByText("The resume engine stopped.")).toBeTruthy();
  });

  it("asks for a base URL only for a custom service", async () => {
    engineInfo.mockResolvedValueOnce({
      ...base,
      provider: "compatible",
      baseUrl: "http://localhost:11434/v1",
      host: "localhost:11434",
    });
    render(<EngineSettings />);
    await waitFor(() => expect(screen.getByLabelText("Base URL")).toBeTruthy());
  });
});
