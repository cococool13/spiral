import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { afterEach, expect, it } from "vitest";
import { CodeField } from "./CodeField";

afterEach(cleanup);

function Harness() {
  const [code, setCode] = useState("");
  return (
    <>
      <CodeField value={code} onChange={setCode} />
      <output>{code}</output>
      <button type="button" onClick={() => setCode("")}>
        Send again
      </button>
    </>
  );
}

const cells = () => screen.getAllByRole("textbox") as HTMLInputElement[];
const shown = () => cells().map((cell) => cell.value);

it("leaves a gap when a middle digit is cleared, so it can be retyped", () => {
  render(<Harness />);
  fireEvent.paste(cells()[0] as HTMLElement, { clipboardData: { getData: () => "123 956" } });
  expect(shown()).toEqual(["1", "2", "3", "9", "5", "6"]);

  fireEvent.change(cells()[3] as HTMLElement, { target: { value: "" } });
  expect(shown()).toEqual(["1", "2", "3", "", "5", "6"]);
  expect(screen.getByRole("status").textContent).toBe("12356");

  fireEvent.change(cells()[3] as HTMLElement, { target: { value: "4" } });
  expect(screen.getByRole("status").textContent).toBe("123456");

  fireEvent.click(screen.getByRole("button", { name: "Send again" }));
  expect(shown()).toEqual(["", "", "", "", "", ""]);
});
