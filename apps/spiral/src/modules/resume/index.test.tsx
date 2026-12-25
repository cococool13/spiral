import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import ModuleRoot, { Frame } from "./index";
import { emptyDoc, type Draft, type EngineInfo, type ResumeDoc, type StoredDoc } from "./lib/types";

function docNamed(name: string): ResumeDoc {
  return { ...emptyDoc(), contact: { ...emptyDoc().contact, name } };
}

const stored: StoredDoc = {
  doc: docNamed("Ada Lovelace"),
  savedAt: "2026-08-01T10:00:00Z",
  template: "column",
  format: "pdf",
  accent: "ink",
  tighten: false,
};

const saveDocument = vi.fn(async (_draft: Draft): Promise<void> => undefined);
const loadDocument = vi.fn(async (): Promise<StoredDoc | null> => stored);
const previewDocument = vi.fn((_doc: ResumeDoc): Promise<{ pages: string[] }> => new Promise(() => undefined));
const importResumeFile = vi.fn(async (): Promise<ResumeDoc | null> => null);
const engine: EngineInfo = {
  provider: "anthropic",
  model: "",
  baseUrl: "",
  hasKey: false,
  host: "api.anthropic.com",
  keyUrl: "",
  needsSetup: false,
  rulesOnly: true,
};
const engineInfo = vi.fn(async (): Promise<EngineInfo> => engine);
const useRulesOnly = vi.fn(async (): Promise<EngineInfo> => engine);

vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({ onDragDropEvent: async () => () => undefined }),
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async (cmd: string) => {
    if (cmd === "module_activate") return;
    throw new Error(`unexpected invoke: ${cmd}`);
  }),
  convertFileSrc: (path: string) => path,
  Channel: class {
      onmessage: ((value: unknown) => void) | null = null;
  },
}));

vi.mock("./api", () => ({
  saveDocument: (draft: Draft) => saveDocument(draft),
  loadDocument: () => loadDocument(),
  takeImportedText: () => "",
  previewDocument: (doc: ResumeDoc) => previewDocument(doc),
  engineInfo: () => engineInfo(),
  useRulesOnly: () => useRulesOnly(),
  offlineModelStatus: async () => ({ available: false, models: [] }),
  checkResume: async () => ({ findings: [] }),
  reviewWording: async () => [],
  cacheSrc: (path: string) => path,
  listAccents: async () => [],
  renderThumbnails: async () => [],
  importResumeFile: () => importResumeFile(),
  importDroppedFile: async () => emptyDoc(),
  parsePastedText: async () => emptyDoc(),
}));

function show() {
  return render(
    <Frame>
      <ModuleRoot setStatus={vi.fn()} />
    </Frame>,
  );
}

describe("Resume editor", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    loadDocument.mockReset().mockResolvedValue(stored);
    previewDocument.mockReset().mockImplementation(() => new Promise(() => undefined));
  });

  it("shows a saved resume before any preview", async () => {
    show();
    expect(await screen.findByRole("heading", { name: "Drop a resume" })).toBeTruthy();
    await waitFor(() => expect(screen.getByText(/Saved from/)).toBeTruthy());
  });

  it("does not write anything back when the user has changed nothing", async () => {
    show();
    await waitFor(() => expect(screen.getByText(/Saved from/)).toBeTruthy(), { timeout: 2000 });
    await new Promise((resolve) => setTimeout(resolve, 600));
    expect(saveDocument).not.toHaveBeenCalled();
  });

  it("writes once after typing stops", async () => {
    show();
    await waitFor(() => expect(screen.getByText(/Saved from/)).toBeTruthy(), { timeout: 2000 });
    fireEvent.click(screen.getByRole("button", { name: "Open it" }));
    const headline = (await screen.findByLabelText("Headline")) as HTMLInputElement;
    for (const value of ["A", "An", "Ana", "Analy", "Analyst"]) {
      fireEvent.change(headline, { target: { value } });
    }
    await waitFor(() => expect(saveDocument).toHaveBeenCalledTimes(1), { timeout: 2000 });
    expect(saveDocument.mock.calls[0]?.[0]).toMatchObject({
      template: "column",
      format: "pdf",
      doc: expect.objectContaining({ headline: "Analyst" }),
    });
  });

  it("saves an edit that unmounts before the pause ends", async () => {
    const view = show();
    await waitFor(() => expect(screen.getByText(/Saved from/)).toBeTruthy(), { timeout: 2000 });
    fireEvent.click(screen.getByRole("button", { name: "Open it" }));
    const headline = (await screen.findByLabelText("Headline")) as HTMLInputElement;
    fireEvent.change(headline, { target: { value: "Analyst" } });
    view.unmount();
    await waitFor(() => expect(saveDocument).toHaveBeenCalledTimes(1));
    expect(saveDocument.mock.calls[0]?.[0]).toMatchObject({
      doc: expect.objectContaining({ headline: "Analyst" }),
    });
  });

  it("retries an edit when the save fails", async () => {
    saveDocument.mockRejectedValueOnce("The resume could not be saved.");
    const view = show();
    await waitFor(() => expect(screen.getByText(/Saved from/)).toBeTruthy(), { timeout: 2000 });
    fireEvent.click(screen.getByRole("button", { name: "Open it" }));
    const headline = (await screen.findByLabelText("Headline")) as HTMLInputElement;
    fireEvent.change(headline, { target: { value: "Analyst" } });
    await waitFor(() => expect(saveDocument).toHaveBeenCalledTimes(1), { timeout: 2000 });
    expect(await screen.findByText("The resume could not be saved.")).toBeTruthy();
    view.unmount();
    await waitFor(() => expect(saveDocument).toHaveBeenCalledTimes(2));
  });

  it("lets someone with no resume type the facts", async () => {
    loadDocument.mockResolvedValueOnce(null);
    show();
    fireEvent.click(await screen.findByRole("button", { name: "Start from scratch" }, { timeout: 2000 }));
    expect(await screen.findByRole("heading", { name: "Fill in the facts" })).toBeTruthy();
    expect(screen.getByLabelText("Name")).toBeTruthy();
    expect(screen.getByLabelText("Title")).toBeTruthy();
  });

  const pause = () => act(() => new Promise((resolve) => setTimeout(resolve, 600)));
  const openFile = () => fireEvent.keyDown(window, { key: "o", metaKey: true });
  const lastSaved = () => saveDocument.mock.lastCall?.[0].doc.contact.name;

  it("keeps the saved resume while a blank one is untouched, then undoes the swap", async () => {
    show();
    await screen.findByText(/Saved from/);
    fireEvent.click(screen.getByRole("button", { name: "Start from scratch" }));
    await screen.findByRole("heading", { name: "Fill in the facts" });
    await pause();
    expect(saveDocument).not.toHaveBeenCalled();

    fireEvent.change(screen.getByLabelText("Name"), { target: { value: "Grace" } });
    await waitFor(() => expect(lastSaved()).toBe("Grace"));
    fireEvent.click(screen.getByRole("button", { name: "Undo" }));
    expect((screen.getByLabelText("Name") as HTMLInputElement).value).toBe("Ada Lovelace");
    expect(lastSaved()).toBe("Ada Lovelace");
  });

  it("restores and saves the resume an import replaced", async () => {
    importResumeFile.mockResolvedValueOnce(docNamed("Grace Hopper"));
    show();
    await screen.findByText(/Saved from/);
    openFile();
    await waitFor(() => expect(lastSaved()).toBe("Grace Hopper"));
    fireEvent.click(await screen.findByRole("button", { name: "Undo" }));
    expect(lastSaved()).toBe("Ada Lovelace");
    await pause();
    expect(lastSaved()).toBe("Ada Lovelace");
  });

  it("does not replace a new resume when the saved one loads late", async () => {
    let arrive: (value: StoredDoc) => void = () => undefined;
    loadDocument.mockReturnValueOnce(new Promise((resolve) => (arrive = resolve)));
    importResumeFile.mockResolvedValueOnce(docNamed("Grace Hopper"));
    show();
    openFile();
    const name = (await screen.findByLabelText("Name")) as HTMLInputElement;
    await act(async () => arrive(stored));
    expect(name.value).toBe("Grace Hopper");
    expect(lastSaved()).toBe("Grace Hopper");
    fireEvent.click(screen.getByRole("button", { name: "Undo" }));
    expect(name.value).toBe("Ada Lovelace");
  });

  it("says why the saved resume did not open and leaves it until told", async () => {
    loadDocument.mockReset().mockRejectedValue("Could not read the saved resume. The file was left in place.");
    importResumeFile.mockResolvedValueOnce(docNamed("Grace Hopper"));
    const view = show();
    expect(await screen.findByText(/The file was left in place/)).toBeTruthy();
    openFile();
    const replace = await screen.findByRole("button", { name: "Replace the saved resume" });
    await pause();
    expect(saveDocument).not.toHaveBeenCalled();
    fireEvent.click(replace);
    expect(lastSaved()).toBe("Grace Hopper");
    view.unmount();
  });

  it("shows a failed import inside the editor", async () => {
    show();
    fireEvent.click(await screen.findByRole("button", { name: "Open it" }));
    importResumeFile.mockRejectedValueOnce("That PDF has no text in it.");
    openFile();
    expect(await screen.findByText("That PDF has no text in it.")).toBeTruthy();
  });

  it("says why the page was not typeset", async () => {
    previewDocument.mockRejectedValue("That style is no longer available.");
    show();
    fireEvent.click(await screen.findByRole("button", { name: "Open it" }));
    expect(await screen.findByText(/That style is no longer available/)).toBeTruthy();
    expect(screen.queryByText("Typesetting the page.")).toBeNull();
  });

  it("typesets a resume that has only skills", async () => {
    loadDocument.mockResolvedValue({
      ...stored,
      doc: { ...emptyDoc(), skills: [{ label: "", items: ["SQL"] }] },
    });
    show();
    fireEvent.click(await screen.findByRole("button", { name: "Open it" }));
    await waitFor(() => expect(previewDocument).toHaveBeenCalled());
  });

  it("ignores a page that belongs to the resume before", async () => {
    let arrive: (value: { pages: string[] }) => void = () => undefined;
    previewDocument.mockReturnValueOnce(new Promise((resolve) => (arrive = resolve)));
    show();
    fireEvent.click(await screen.findByRole("button", { name: "Open it" }));
    await waitFor(() => expect(previewDocument).toHaveBeenCalledTimes(1));
    importResumeFile.mockResolvedValueOnce(docNamed("Grace Hopper"));
    openFile();
    await screen.findByRole("button", { name: "Undo" });
    await act(async () => arrive({ pages: ["/old.svg"] }));
    expect(screen.queryByRole("img")).toBeNull();
  });

  it("can always change the model after setup was declined", async () => {
    engineInfo.mockResolvedValueOnce({ ...engine, needsSetup: true, rulesOnly: false });
    previewDocument.mockResolvedValue({ pages: ["/page.svg"] });
    show();
    fireEvent.click(await screen.findByRole("button", { name: "Open it" }));
    fireEvent.click(await screen.findByRole("button", { name: "Not now" }));
    fireEvent.click(await screen.findByRole("button", { name: "Change model" }));
    expect(await screen.findByLabelText("Service")).toBeTruthy();
  });
});
