import { describe, expect, it } from "vitest";
import { scratchDoc } from "./types";

describe("scratchDoc", () => {
  it("opens one empty role so the editor is a form, not an Add button", () => {
    const doc = scratchDoc();
    expect(doc.experience).toHaveLength(1);
    expect(doc.experience[0].id).toBe("exp-0");
    expect(doc.experience[0].bullets).toEqual([{ id: "exp-0-b-0", text: "" }]);
    expect(doc.contact.name).toBe("");
  });
});
