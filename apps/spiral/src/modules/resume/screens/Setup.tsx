import { openExternal } from "../../../shell/license/open";
import { useState } from "react";
import { OfflineModel } from "../components/OfflineModel";
import { Notice } from "../../../ui/Notice";
import { saveApiKey, saveEngine, useRulesOnly } from "../api";

const KEY_URLS = {
  anthropic: "https://console.anthropic.com/settings/keys",
  openai: "https://platform.openai.com/api-keys",
};

/** Pick what tightens wording. Nothing downloads until a model is chosen. */
export function Setup({ onDone }: { onDone: () => void }) {
  const [path, setPath] = useState<"" | "local" | "key">("");
  const [provider, setProvider] = useState<keyof typeof KEY_URLS>("anthropic");
  const [key, setKey] = useState("");
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);

  async function finish(work: () => Promise<unknown>) {
    setBusy(true);
    setError("");
    try {
      await work();
      onDone();
    } catch (e) {
      setError(`${e}`);
    } finally {
      setBusy(false);
    }
  }

  if (path === "local") {
    return (
      <section className="stage">
        <h2 className="panel__title">Download a model</h2>
        <OfflineModel
          onInstalled={() => void finish(() => saveEngine("local", "", ""))}
        />
        {busy ? <Notice>Saving your choice…</Notice> : null}
        {error ? <Notice tone="error">{error}</Notice> : null}
        <div className="panel__actions">
          <button type="button" className="btn" disabled={busy} onClick={() => setPath("")}>
            Back
          </button>
          <button
            type="button"
            className="btn"
            disabled={busy}
            onClick={() => void finish(useRulesOnly)}
          >
            Continue with rules only
          </button>
        </div>
      </section>
    );
  }

  if (path === "key") {
    return (
      <section className="stage">
        <h2 className="panel__title">Use your own key</h2>
        <p className="panel__lede">
          This is an API key. A Claude or ChatGPT subscription is billed separately. The key stays in this computer&apos;s keychain.
        </p>
        <label className="field">
          <span className="field__label">Service</span>
          <select
            className="field__input"
            value={provider}
            onChange={(e) => setProvider(e.target.value === "openai" ? "openai" : "anthropic")}
          >
            <option value="anthropic">Claude</option>
            <option value="openai">ChatGPT</option>
          </select>
        </label>
        <label className="field">
          <span className="field__label">Paste your key</span>
          <input
            className="field__input"
            type="password"
            autoComplete="off"
            spellCheck={false}
            value={key}
            onChange={(e) => setKey(e.target.value)}
          />
        </label>
        {key.trim().length === 0 ? <Notice>Paste your key to continue.</Notice> : null}
        {busy ? <Notice>Saving your choice…</Notice> : null}
        {error ? <Notice tone="error">{error}</Notice> : null}
        <div className="panel__actions">
          <button
            type="button"
            className="btn btn--primary"
            aria-disabled={key.trim().length === 0 || undefined}
            disabled={busy}
            onClick={() => {
              if (key.trim().length === 0) return;
              void finish(() => saveApiKey(provider, key));
            }}
          >
            Save the key and continue
          </button>
          <button
            type="button"
            className="btn"
            onClick={() => openExternal(KEY_URLS[provider], setError)}
          >
            Get your key
          </button>
          <button type="button" className="btn" disabled={busy} onClick={() => setPath("")}>
            Back
          </button>
        </div>
      </section>
    );
  }

  return (
    <section className="stage">
      <h2 className="panel__title">A model for tightening</h2>
      <div className="stage-tiles">
        <button type="button" className="stage-tile" onClick={() => setPath("local")}>
          <span className="stage-tile__name">Download a model</span>
          <span className="stage-tile__note">
            Runs on this computer. About 3 GB for the recommended size. Starts as soon as you pick
            one.
          </span>
        </button>
        <button type="button" className="stage-tile" onClick={() => setPath("key")}>
          <span className="stage-tile__name">Use an API key</span>
          <span className="stage-tile__note">
            Your own API key. Billed by Claude or ChatGPT, not by Spiral.
          </span>
        </button>
        <button
          type="button"
          className="stage-tile"
          disabled={busy}
          onClick={() => void finish(useRulesOnly)}
        >
          <span className="stage-tile__name">Rules only</span>
          <span className="stage-tile__note">
            No download, no key. Tightening uses built-in rules. Add a model later with Change model,
            under Tighten wording.
          </span>
        </button>
      </div>
      {busy ? <Notice>Saving your choice…</Notice> : null}
      {error ? <Notice tone="error">{error}</Notice> : null}
    </section>
  );
}
