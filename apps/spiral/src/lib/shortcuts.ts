import { platform } from "../boot";

/** Command on macOS, Ctrl on Windows, with no other modifier held. */
export function commandOnly(event: KeyboardEvent): boolean {
  const [command, other] =
    platform() === "windows" ? [event.ctrlKey, event.metaKey] : [event.metaKey, event.ctrlKey];
  return command && !other && !event.shiftKey && !event.altKey;
}

/** The `aria-keyshortcuts` value for a key `commandOnly` accepts. */
export function commandShortcut(key: string): string {
  return `${platform() === "windows" ? "Control" : "Meta"}+${key}`;
}
