import { useEffect, useRef, useState } from "react";
import { capabilities } from "../../capabilities";
import { PIN_PROMISE, usePin } from "../../lib/pin";
import { PillCloseGlyph } from "../../ui/glyphs";
import { sourceCredit } from "./api";
import { itemPage, sizeLabel, wallhavenPage } from "./library";
import { useWallpaper } from "./state";
import { thumbSrc, type ThumbPlatform } from "./thumbs";
import type { Credit, GalleryItem } from "./types";

interface QuickLookProps {
  items: GalleryItem[];
  platform: ThumbPlatform;
  onStep: (index: number) => void;
}

/** Space opens a wallpaper full-bleed. Return sets it, arrows browse, Esc or
 *  Space closes and puts focus back on the tile. On the wallpaper that is on
 *  this Space, P pins it to every Space (Spiral Live) or unpins it. */
export function QuickLook({ items, platform, onStep }: QuickLookProps) {
  const { quickLook, setQuickLook, apply, phase, current, log } = useWallpaper();
  const lookRef = useRef<HTMLDivElement>(null);
  const closeRef = useRef<HTMLButtonElement>(null);
  const pinRef = useRef<HTMLButtonElement>(null);
  const returnTo = useRef<HTMLElement | null>(null);
  const index = items.findIndex((item) => item.id === quickLook);
  const item = index >= 0 ? items[index] : null;
  const open = item !== null;
  const pin = usePin(capabilities().pinAllSpaces && open);
  const [sharp, setSharp] = useState<string | null>(null);
  const [fetched, setFetched] = useState<{ id: string; credit: Credit } | null>(null);
  const itemId = item?.id ?? null;
  const known = item?.credit;
  const credit = fetched && fetched.id === itemId ? fetched.credit : known;

  // ESA names its credit only on the image's page; ask once per item. Other
  // sources already sent it, so this answers from memory.
  useEffect(() => {
    if (!itemId || known || itemId.startsWith("w-")) return;
    let live = true;
    void sourceCredit(itemId)
      .then((found) => {
        if (live && found) setFetched({ id: itemId, credit: found });
      })
      .catch(() => undefined);
    return () => {
      live = false;
    };
  }, [itemId, known]);

  // Focus moves only when the look opens and closes, not on every step.
  useEffect(() => {
    if (!open) return;
    returnTo.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    lookRef.current?.focus();
    const back = returnTo;
    return () => {
      const tile = document.querySelector<HTMLElement>('.tile__hit[tabindex="0"]');
      (tile ?? back.current)?.focus();
    };
  }, [open]);

  if (!item) return null;

  function step(delta: number) {
    const next = (index + delta + items.length) % items.length;
    setQuickLook(items[next]?.id ?? null);
    onStep(next);
  }

  const applying = phase?.id === item.id && phase.phase === "applying";
  const onThisSpace = current?.id === item.id;
  const canPin = onThisSpace && pin.state?.available === true;
  const pinned = canPin && pin.state?.pinned === true;
  const failed = phase?.id === item.id && phase.phase === "error" ? phase.error : canPin ? pin.error : null;

  async function togglePin() {
    if (!item || !canPin || pin.busy) return;
    const next = !pinned;
    const done = await pin.setPinned(next);
    if (!done) return;
    log(
      next
        ? `Pinned ${itemPage(item)} to all Spaces. Spiral Live is running and shows a pin in the menu bar.`
        : "Unpinned. Spiral Live stopped; other Spaces keep the wallpaper they show now.",
    );
  }

  return (
    <div
      ref={lookRef}
      className="look"
      role="dialog"
      tabIndex={-1}
      aria-describedby="look-keys"
      aria-modal="true"
      aria-label={`Quick look, ${sizeLabel(item.resolution)}`}
      onKeyDown={(event) => {
        // A focused button keeps its own Return and Space.
        if ((event.key === "Enter" || event.key === " ") && event.target instanceof HTMLButtonElement) return;
        if (event.key === "Escape" || event.key === " ") {
          event.preventDefault();
          event.stopPropagation();
          setQuickLook(null);
        } else if (event.key === "Enter") {
          event.preventDefault();
          void apply(item);
        } else if (event.key === "ArrowRight" || event.key === "ArrowLeft") {
          event.preventDefault();
          step(event.key === "ArrowRight" ? 1 : -1);
        } else if ((event.key === "p" || event.key === "P") && canPin) {
          event.preventDefault();
          void togglePin();
        } else if (event.key === "Tab") {
          event.preventDefault();
          const stops = [closeRef.current, pinRef.current].filter((el): el is HTMLButtonElement => el !== null);
          const at = stops.indexOf(document.activeElement as HTMLButtonElement);
          stops[(at + (event.shiftKey ? stops.length - 1 : 1)) % stops.length]?.focus();
        }
      }}
    >
      <img className="look__art" src={thumbSrc(item.id, "sm", platform)} alt="" />
      <img
        key={item.id}
        className="look__art look__art--sharp"
        src={thumbSrc(item.id, "lg", platform)}
        alt=""
        data-loaded={sharp === item.id}
        onLoad={() => setSharp(item.id)}
      />
      <div className="look__top">
        <p className="look__title">{item.title ?? sizeLabel(item.resolution)}</p>
        <p className="look__meta">
          {item.title ? `${sizeLabel(item.resolution)} · ` : ""}
          {item.id.startsWith("w-") ? wallhavenPage(item.id) : (credit?.page ?? "")}
          {pinned ? " · On all Spaces" : onThisSpace ? " · On this Space" : ""}
        </p>
        {credit ? (
          <p className="look__credit">
            {credit.line} <span className="look__licence">{credit.licence}</span>
          </p>
        ) : null}
        {canPin ? (
          <button
            ref={pinRef}
            type="button"
            className={pinned ? "look__pin look__pin--on" : "look__pin"}
            aria-pressed={pinned}
            aria-describedby="look-pin-promise"
            aria-disabled={pin.busy || undefined}
            onClick={() => void togglePin()}
          >
            {pin.busy ? (pinned ? "Unpinning…" : "Starting Spiral Live…") : pinned ? "Pinned to all Spaces · Unpin" : "Pin to all Spaces"}
          </button>
        ) : null}
        {canPin ? (
          <p className="look__meta" id="look-pin-promise">
            {PIN_PROMISE}
          </p>
        ) : null}
      </div>
      <div className="look__bottom">
        {failed ? (
          <p className="look__error" role="alert">
            {failed}
          </p>
        ) : (
          <p className="keys" id="look-keys">
            <span>
              <kbd>Return</kbd>
              {applying ? "Downloading…" : "Set"}
            </span>
            <span>
              <kbd>←</kbd>
              <kbd>→</kbd>
              Browse
            </span>
            {canPin ? (
              <span>
                <kbd>P</kbd>
                {pinned ? "Unpin" : "Pin to all Spaces"}
              </span>
            ) : null}
            <span>
              <kbd>Esc</kbd>
              Close
            </span>
          </p>
        )}
      </div>
      <button
        ref={closeRef}
        type="button"
        className="look__close"
        aria-label="Close quick look"
        onClick={() => setQuickLook(null)}
      >
        <PillCloseGlyph />
      </button>
    </div>
  );
}
