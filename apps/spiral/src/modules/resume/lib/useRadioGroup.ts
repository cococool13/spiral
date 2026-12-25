import { useRef, type KeyboardEvent } from "react";

/** ARIA's radiogroup pattern: the group is one Tab stop, the arrow keys, Home
 *  and End move inside it, and selection follows focus. */
export function useRadioGroup<T extends string>(
  values: T[],
  /** Tab lands on the first option when this is empty or no longer listed. */
  selected: T | "",
  onSelect: (value: T) => void,
) {
  const buttons = useRef(new Map<T, HTMLButtonElement>());
  const listed = values.some((value) => value === selected);

  function move(to: number) {
    const value = values[(to + values.length) % values.length];
    onSelect(value);
    buttons.current.get(value)?.focus();
  }

  return (value: T) => {
    const index = values.indexOf(value);
    const checked = value === selected;

    return {
      role: "radio" as const,
      "aria-checked": checked,
      tabIndex: checked || (!listed && index === 0) ? 0 : -1,
      ref: (node: HTMLButtonElement | null) => {
        if (node) buttons.current.set(value, node);
        else buttons.current.delete(value);
      },
      onClick: () => onSelect(value),
      onKeyDown: (event: KeyboardEvent) => {
        const step = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
        if (step !== undefined) {
          event.preventDefault();
          move(index + step);
          return;
        }
        if (event.key === "Home") {
          event.preventDefault();
          move(0);
        } else if (event.key === "End") {
          event.preventDefault();
          move(values.length - 1);
        }
      },
    };
  };
}
