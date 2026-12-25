import { createContext, useContext, useEffect, useRef, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import {
  importResumeFile,
  loadDocument,
  previewDocument,
  saveDocument,
  takeImportedText,
} from "./api";
import { facts } from "./lib/facts";
import { recommendTemplate } from "./lib/recommend";
import { useDebounce } from "../../hooks/useDebounce";
import { useImport, type Import } from "./lib/useImport";
import { emptyDoc, type Draft, type ResumeDoc, type SetupView } from "./lib/types";

function blank(): Draft {
  return { doc: emptyDoc(), template: "", format: "", accent: "ink", tighten: false };
}

/** The resume on screen and what it is compared with. */
interface Opened {
  draft: Draft;
  baseline: ResumeDoc | null;
  source: string;
  fromScratch: boolean;
}

function hasFacts(doc: ResumeDoc): boolean {
  return facts(doc).length > 0;
}

export type Stage = "empty" | "editor";

export interface ResumeSession extends Opened {
  stage: Stage;
  savedAt: string | null;
  setup: SetupView | null;
  pages: string[];
  previewError: string;
  saveError: string;
  loadError: string;
  imports: Import;
  replaced: boolean;
  edit: (changed: Partial<Draft>) => void;
  undoReplace: () => void;
  replaceUnread: () => void;
  openFile: () => void;
  openSaved: () => void;
  openSetup: (view: SetupView) => void;
  closeSetup: () => void;
}

const ResumeContext = createContext<ResumeSession | null>(null);

export function useResume(): ResumeSession {
  const value = useContext(ResumeContext);
  if (!value) throw new Error("Resume frame missing");
  return value;
}

export function Frame({ children }: { children: ReactNode }) {
  const value = useResumeSession();
  return <ResumeContext.Provider value={value}>{children}</ResumeContext.Provider>;
}

function useResumeSession(): ResumeSession {
  const [stage, setStage] = useState<Stage>("empty");
  const [opened, setOpened] = useState<Opened>(() => ({
    draft: blank(),
    baseline: null,
    source: "",
    fromScratch: false,
  }));
  const [replaced, setReplaced] = useState<Opened | null>(null);
  const [savedAt, setSavedAt] = useState<string | null>(null);
  const [setup, setSetup] = useState<SetupView | null>(null);
  const [pages, setPages] = useState<string[]>([]);
  const [previewError, setPreviewError] = useState("");
  const [saveError, setSaveError] = useState("");
  const [loadError, setLoadError] = useState("");
  const imports = useImport(ready);
  const { draft } = opened;
  const edited = useRef(false);
  const started = useRef(false);
  /** False until the saved file was read, so nothing is written over a file nobody has seen. */
  const canSave = useRef(false);
  const openedRef = useRef(opened);
  const savedKey = useRef("");
  const saveGen = useRef(0);
  openedRef.current = opened;
  const settled = useDebounce(draft, 400);

  function persist(current: Draft) {
    if (!canSave.current) return;
    const key = JSON.stringify(current);
    if (key === savedKey.current) return;
    savedKey.current = key;
    const gen = ++saveGen.current;
    void saveDocument(current)
      .then(() => {
        if (gen === saveGen.current) setSaveError("");
      })
      .catch((err: unknown) => {
        if (gen !== saveGen.current) return;
        savedKey.current = "";
        setSaveError(String(err));
      });
  }

  useEffect(() => {
    let live = true;
    void invoke("module_activate", { id: "resume" })
      .then(() => {
        if (!live) return;
        return loadDocument();
      })
      .then((stored) => {
        if (!live) return;
        canSave.current = true;
        if (stored) {
          const saved: Opened = {
            draft: {
              doc: stored.doc,
              template: stored.template,
              format: stored.format === "pdf" || stored.format === "docx" ? stored.format : "",
              accent: stored.accent || "ink",
              tighten: stored.tighten,
            },
            baseline: stored.doc,
            source: "",
            fromScratch: false,
          };
          savedKey.current = JSON.stringify(saved.draft);
          if (started.current) {
            if (hasFacts(stored.doc)) setReplaced(saved);
          } else {
            setSavedAt(stored.savedAt);
            setOpened(saved);
          }
        }
        if (edited.current) persist(openedRef.current.draft);
      })
      .catch((err: unknown) => {
        if (live) setLoadError(String(err));
      });
    return () => {
      live = false;
    };
  }, []);

  useEffect(() => {
    if (!edited.current) return;
    persist(settled);
  }, [settled]);

  useEffect(() => {
    function flush() {
      if (!edited.current) return;
      persist(openedRef.current.draft);
    }
    window.addEventListener("pagehide", flush);
    window.addEventListener("beforeunload", flush);
    return () => {
      window.removeEventListener("pagehide", flush);
      window.removeEventListener("beforeunload", flush);
      flush();
    };
  }, []);

  useEffect(() => {
    if (stage !== "editor") return;
    if (!hasFacts(draft.doc)) {
      setPages([]);
      setPreviewError("");
      return;
    }
    let live = true;
    const timer = window.setTimeout(() => {
      void previewDocument(draft.doc, draft.template || "column", draft.accent)
        .then((reply) => {
          if (!live) return;
          setPages(reply.pages);
          setPreviewError("");
        })
        .catch((err: unknown) => {
          if (!live) return;
          setPages([]);
          setPreviewError(String(err));
        });
    }, 300);
    return () => {
      live = false;
      window.clearTimeout(timer);
    };
  }, [draft, stage]);

  function edit(changed: Partial<Draft>) {
    const { draft: current, fromScratch } = openedRef.current;
    // A blank document is not worth saving over the last resume.
    if (!fromScratch || hasFacts(changed.doc ?? current.doc)) edited.current = true;
    setOpened((now) => ({ ...now, draft: { ...now.draft, ...changed } }));
  }

  /** Shows `next` and keeps what was on screen, so the swap can be undone. */
  function swap(next: Opened) {
    const current = openedRef.current;
    const written = hasFacts(next.draft.doc);
    if (written) persist(next.draft);
    else if (edited.current) persist(current.draft);
    edited.current = written;
    started.current = true;
    if (hasFacts(current.draft.doc)) setReplaced(current);
    setOpened(next);
    setPages([]);
    setPreviewError("");
    setStage("editor");
  }

  function ready(doc: ResumeDoc, how?: "scratch") {
    const { draft: current } = openedRef.current;
    swap({
      draft: { ...current, doc, template: current.template || recommendTemplate(doc) },
      baseline: doc,
      source: takeImportedText(),
      fromScratch: how === "scratch",
    });
  }

  return {
    ...opened,
    stage,
    savedAt,
    setup,
    pages,
    previewError,
    saveError,
    loadError,
    imports,
    replaced: replaced !== null,
    edit,
    undoReplace: () => {
      if (!replaced) return;
      setReplaced(null);
      swap(replaced);
    },
    replaceUnread: () => {
      canSave.current = true;
      setLoadError("");
      if (edited.current) persist(openedRef.current.draft);
    },
    openFile: () => void imports.run(importResumeFile),
    openSaved: () => {
      imports.clear();
      setStage("editor");
    },
    openSetup: setSetup,
    closeSetup: () => setSetup(null),
  };
}
