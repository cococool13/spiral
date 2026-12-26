import { useEffect, useState } from "react";
import { openExternal } from "../../../shell/license/open";
import { Notice } from "../../../ui/Notice";
import { clearApiKey, engineInfo, saveApiKey, saveEngine, useRulesOnly } from "../api";
import type { EngineInfo } from "../lib/types";
import { Field } from "./Field";
import { OfflineModel } from "./OfflineModel";

const PROVIDERS: { id: EngineInfo["provider"]; name: string }[] = [
  { id: "anthropic", name: "Claude" },
  { id: "openai", name: "ChatGPT" },
  { id: "compatible", name: "Another service" },
  { id: "local", name: "On this computer" },
];

/** Changes the wording engine after the first setup. */
export function EngineSettings() {
  const [info, setInfo] = useState<EngineInfo | null>(null);
  const [key, setKey] = useState("");
  const [error, setError] = useState("");
  const [saved, setSaved] = useState("");

  useEffect(() => {
    engineInfo()
      .then(setInfo)
      .catch((e) => setError(`${e}`));
  }, []);

  async function run(work: () => Promise<EngineInfo>, message: string) {
    setError("");
    setSaved("");
    try {
      setInfo(await work());
      setSaved(message);
    } catch (e) {
      setError(`${e}`);
    }
  }

  if (!info) {
    return error ? <Notice tone="error">{error}</Notice> : <Notice>Reading your engine settings…</Notice>;
  }

  const { provider } = info;

  function choose(current: EngineInfo, id: string) {
    if (id === "rules") {
      void run(useRulesOnly, "Saved.");
      return;
    }
    // A custom service cannot be saved before its base URL is typed.
    if (id === "compatible" && !current.baseUrl) {
      setError("");
      setSaved("");
      setInfo({ ...current, provider: id, model: "", host: "", keyUrl: "", hasKey: false, rulesOnly: false });
      return;
    }
    void run(() => saveEngine(id, "", current.baseUrl), "Saved.");
  }

  return (
    <>
      <h3 className="panel__heading">Wording engine</h3>
      <p className="notice">{modeCopy(info)}</p>

      <div className="entry__grid">
        <label className="field">
          <span className="field__label">Service</span>
          <select
            className="field__input"
            value={info.rulesOnly ? "rules" : provider}
            onChange={(e) => choose(info, e.target.value)}
          >
            {PROVIDERS.map((item) => (
              <option key={item.id} value={item.id}>
                {item.name}
              </option>
            ))}
            <option value="rules">Rules only</option>
          </select>
        </label>

        {provider === "compatible" && !info.rulesOnly ? (
          <Field
            label="Model, blank for the recommended one"
            value={info.model}
            onChange={(model) => setInfo({ ...info, model })}
          />
        ) : null}
      </div>

      {provider === "compatible" && !info.rulesOnly ? (
        <>
          <Field
            label="Base URL"
            value={info.baseUrl}
            onChange={(baseUrl) => setInfo({ ...info, baseUrl, host: "" })}
          />
          <div className="panel__actions">
            <button
              type="button"
              className="btn"
              onClick={() => run(() => saveEngine(provider, info.model, info.baseUrl), "Saved.")}
            >
              Save this service
            </button>
          </div>
        </>
      ) : null}

      {provider === "local" && !info.rulesOnly ? (
        <OfflineModel
          onChanged={() => {
            void engineInfo()
              .then(setInfo)
              .catch((e) => setError(`${e}`));
          }}
        />
      ) : null}

      {provider !== "local" && !info.rulesOnly ? (
        <>
          <h3 className="panel__heading">Your API key</h3>
          <p className="panel__lede">
            This is an API key. A Claude or ChatGPT subscription is billed separately. The key stays in this computer&apos;s keychain and is sent only to {info.host || "the base URL above"}.
          </p>

          {info.hasKey ? (
            <Notice>A key is saved for {providerName(provider)}.</Notice>
          ) : null}

          <label className="field">
            <span className="field__label">{info.hasKey ? "Replace the key" : "Paste your key"}</span>
            <input
              className="field__input"
              type="password"
              autoComplete="off"
              spellCheck={false}
              value={key}
              onChange={(e) => setKey(e.target.value)}
            />
          </label>

          <div className="panel__actions">
            <button
              type="button"
              className="btn"
              aria-disabled={key.trim().length === 0 || undefined}
              onClick={() => {
                if (key.trim().length === 0) return;
                void run(async () => {
                  const next = await saveApiKey(provider, key, info.model, info.baseUrl);
                  setKey("");
                  return next;
                }, "Key saved to your keychain.");
              }}
            >
              Save the key
            </button>
            {info.hasKey ? (
              <button
                type="button"
                className="btn"
                onClick={() => run(() => clearApiKey(provider), "Key removed from your keychain.")}
              >
                Remove the key
              </button>
            ) : null}
            {info.keyUrl ? (
              <button
                type="button"
                className="btn"
                onClick={() => {
                  openExternal(info.keyUrl, setError);
                }}
              >
                Get your key
              </button>
            ) : null}
          </div>
        </>
      ) : null}

      {saved ? <Notice>{saved}</Notice> : null}
      {error ? <Notice tone="error">{error}</Notice> : null}
    </>
  );
}

function providerName(id: EngineInfo["provider"]): string {
  return PROVIDERS.find((provider) => provider.id === id)?.name ?? "the saved service";
}

export function modeCopy(info: EngineInfo): string {
  if (info.rulesOnly) {
    return info.hasKey
      ? "Rules only. Your saved key is not used."
      : "Rules only. Tightening does not call a model.";
  }
  if (info.provider === "local") {
    return "Tightening uses the model on this computer, or built-in rules until one is downloaded.";
  }
  const name = info.provider === "compatible" ? "your own service" : providerName(info.provider);
  return info.hasKey
    ? `Tightening uses ${name}.`
    : `Tightening uses built-in rules until you add a key for ${name}.`;
}
