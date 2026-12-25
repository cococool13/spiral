import { useRef, useState } from "react";

interface CodeFieldProps {
  value: string;
  disabled?: boolean;
  invalid?: boolean;
  onChange: (value: string) => void;
}

export function CodeField({ value, disabled, invalid, onChange }: CodeFieldProps) {
  const cells = useRef<Array<HTMLInputElement | null>>([]);
  // Kept per cell, so clearing a middle digit leaves a gap instead of moving the rest.
  const [typed, setTyped] = useState<string[]>([]);
  const digits = typed.join("") === value ? typed : value.split("");

  function write(next: string[]) {
    setTyped(next);
    onChange(next.join(""));
  }

  function fill(index: number, digit: string) {
    write(Array.from({ length: 6 }, (_, cell) => (cell === index ? digit : (digits[cell] ?? ""))));
    if (digit) cells.current[Math.min(index + 1, 5)]?.focus();
  }

  return (
    <div className={invalid ? "code code--invalid" : "code"} onPaste={(event) => {
      const pasted = event.clipboardData.getData("text").replace(/\D/g, "").slice(0, 6);
      if (!pasted) return;
      event.preventDefault();
      write(pasted.split(""));
      cells.current[Math.min(pasted.length, 5)]?.focus();
    }}>
      {Array.from({ length: 6 }, (_, index) => (
        <input
          key={index}
          ref={(el) => {
            cells.current[index] = el;
          }}
          className="code__cell"
          inputMode="numeric"
          autoComplete={index === 0 ? "one-time-code" : "off"}
          aria-label={`Digit ${index + 1}`}
          maxLength={1}
          value={digits[index] ?? ""}
          disabled={disabled}
          onChange={(event) => {
            const digit = event.target.value.replace(/\D/g, "").slice(-1);
            fill(index, digit);
          }}
          onKeyDown={(event) => {
            if (event.key === "Backspace" && !digits[index] && index > 0) {
              cells.current[index - 1]?.focus();
            }
          }}
        />
      ))}
    </div>
  );
}
