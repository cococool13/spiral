import { describe, expect, it } from "vitest";
import { readDate } from "./dates";

describe("readDate", () => {
  it.each([
    ["2022", 2022, null],
    ["Jan 2021", 2021, 1],
    ["Sept. 2019", 2019, 9],
    ["January 1, 2020", 2020, 1],
    ["1 January 2020", 2020, 1],
    ["2021-03", 2021, 3],
    ["01/2021", 2021, 1],
    ["15.01.2021", 2021, 1],
    ["03/20/2023", 2023, 3],
    ["03/04/2021", 2021, null],
    ["Fall 2019", 2019, null],
    ["Expected May 2025", 2025, 5],
    ["2019 (part-time)", 2019, null],
  ])("reads %s as the Rust parser does", (raw, year, month) => {
    expect(readDate(raw)).toEqual({ raw, year, month, present: false });
  });

  it.each(["", "Fall term", "1500", "555-2019", "31/2021", "20/20/2021"])("finds no year in %j", (raw) => {
    expect(readDate(raw)).toEqual({ raw, year: null, month: null, present: false });
  });

  it.each(["Present", "now", "the present", "Current"])("reads %s as an open end", (raw) => {
    expect(readDate(raw, true)).toEqual({ raw, year: null, month: null, present: true });
    expect(readDate(raw).present).toBe(false);
  });
});
