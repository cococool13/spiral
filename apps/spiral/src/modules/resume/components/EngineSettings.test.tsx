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
const saveApiKey = vi.fn(async (_key: string): Promise<EngineInfo> => ({ ...base, hasKey: true }));
const clearApiKey = vi.fn(async (): Promise<EngineInfo> => base);
const saveEngine = vi.fn(async (): Promise<EngineInfo> => base);

vi.mock("../api", () => ({
  engineInfo: () => engineInfo(),
  // The offline panel has its own tests; here it only needs to render.
  offlineModelStatus: async () => ({
    available: false,
    models: [],
  }),
  downloadOfflineModel: vi.fn(),
  removeOfflineModel: vi.fn(),
  saveApiKey: (key: string) => saveApiKey(key),
  clearApiKey: () => clearApiKey(),
  saveEngine: () => saveEngine(),
}));

describe("EngineSettings", () => {
  beforeEach(() => vi.clearAllMocks());

  it("names the exact host the key will be sent to, before anything is sent", async () => {
    render(<EngineSettings onChanged={vi.fn()} />);
    await waitFor(() => expect(screen.getByText(/api\.anthropic\.com/)).toBeTruthy());
  });

  /** Decision 12. A student who pastes their ChatGPT password here has been
   *  failed by the copy, not by themselves. */
  it("states that an API key is not a subscription", async () => {
    render(<EngineSettings onChanged={vi.fn()} />);
    await waitFor(() => screen.getByText(/This is an API key/));
    expect(screen.getByText(/billed separately/)).toBeTruthy();
  });

  it("names the service tightening uses", async () => {
    render(<EngineSettings onChanged={vi.fn()} />);
    await waitFor(() => expect(screen.getByText("Tightening uses Claude.")).toBeTruthy());
  });

  it("names rules only when that mode is on", async () => {
    engineInfo.mockResolvedValueOnce({ ...base, rulesOnly: true });
    render(<EngineSettings onChanged={vi.fn()} />);
    await waitFor(() =>
      expect(screen.getByText("Rules only. Tightening does not call a model.")).toBeTruthy(),
    );
  });

  /** The key must never be rendered into the DOM in readable form, and must
   *  never come back from Rust — the field starts empty and clears on save. */
  it("keeps the key field masked, empty on load, and clears it after saving", async () => {
    render(<EngineSettings onChanged={vi.fn()} />);
    const field = (await screen.findByLabelText(/Paste your key/)) as HTMLInputElement;
    expect(field.type).toBe("password");
    expect(field.value).toBe("");

    fireEvent.change(field, { target: { value: "sk-ant-secret" } });
    fireEvent.click(screen.getByRole("button", { name: "Save the key" }));

    await waitFor(() => expect(saveApiKey).toHaveBeenCalledWith("sk-ant-secret"));
    await waitFor(() => expect((field as HTMLInputElement).value).toBe(""));
  });

  it("will not save an empty key", async () => {
    render(<EngineSettings onChanged={vi.fn()} />);
    await screen.findByLabelText(/Paste your key/);
    const save = screen.getByRole("button", { name: "Save the key" });
    expect(save.getAttribute("aria-disabled")).toBe("true");
    fireEvent.click(save);
    expect(saveApiKey).not.toHaveBeenCalled();
  });

  it("offers removal only once a key exists, and reports it upward", async () => {
    const onChanged = vi.fn();
    engineInfo.mockResolvedValueOnce({ ...base, hasKey: true });
    render(<EngineSettings onChanged={onChanged} />);

    await waitFor(() => expect(screen.getByRole("button", { name: "Remove the key" })).toBeTruthy());
    fireEvent.click(screen.getByRole("button", { name: "Remove the key" }));
    await waitFor(() => expect(clearApiKey).toHaveBeenCalled());
    expect(onChanged).toHaveBeenLastCalledWith(base);
  });

  it("hides removal when there is no key", async () => {
    render(<EngineSettings onChanged={vi.fn()} />);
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
    render(<EngineSettings onChanged={vi.fn()} />);
    await waitFor(() => expect(screen.getByText(/Wording engine/)).toBeTruthy());
    expect(screen.queryByLabelText(/Paste your key/)).toBeNull();
    expect(screen.queryByText(/billed separately/)).toBeNull();
  });

  /** The base URL field only renders once "compatible" is the chosen provider,
   *  so choosing must not save — a save would be rejected for the very field
   *  the user has not been shown yet, and no custom endpoint would be
   *  reachable. */
  it("lets a custom service be chosen and its base URL entered before saving", async () => {
    render(<EngineSettings onChanged={vi.fn()} />);
    await screen.findByLabelText("Service");

    fireEvent.change(screen.getByLabelText("Service"), { target: { value: "compatible" } });

    // Choosing does not save — so nothing can reject it for being incomplete.
    expect(saveEngine).not.toHaveBeenCalled();
    // …and the field needed to complete it is now on screen.
    expect(screen.getByLabelText("Base URL")).toBeTruthy();

    fireEvent.change(screen.getByLabelText("Base URL"), {
      target: { value: "http://localhost:11434/v1" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Save these settings" }));
    await waitFor(() => expect(saveEngine).toHaveBeenCalled());
  });

  /** Decision 11: "A 'get your key' helper deep-links to each provider's
   *  console." */
  it("offers a way to get a key, and hides it where there is nowhere to go", async () => {
    render(<EngineSettings onChanged={vi.fn()} />);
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
    render(<EngineSettings onChanged={vi.fn()} />);
    await screen.findByLabelText(/Paste your key/);
    expect(screen.queryByRole("button", { name: "Get your key" })).toBeNull();
  });

  it("asks for a base URL only for a custom service", async () => {
    engineInfo.mockResolvedValueOnce({
      ...base,
      provider: "compatible",
      baseUrl: "http://localhost:11434/v1",
      host: "localhost:11434",
    });
    render(<EngineSettings onChanged={vi.fn()} />);
    await waitFor(() => expect(screen.getByLabelText("Base URL")).toBeTruthy());
  });
});
