import type { DateMark } from "./types";

// Reads a typed date the way `parse_text/dates.rs` reads one from a file.

const MONTHS = [
  "january",
  "february",
  "march",
  "april",
  "may",
  "june",
  "july",
  "august",
  "september",
  "october",
  "november",
  "december",
];

const DATE = String.raw`(?:(?<isoYear>(?:19|20)\d{2})[-/.](?<isoMonth>0[1-9]|1[0-2])|(?:(?<first>\d{1,2})(?<mark>[/.\-]))?(?<second>\d{1,2})[/.\-](?<numYear>(?:19|20)\d{2})|(?:\d{1,2}(?:st|nd|rd|th)?\.?\s+)?(?:(?<word>\p{L}{3,9}|Q[1-4])\.?,?\s*(?:\d{1,2}(?:st|nd|rd|th)?,?\s+)?)?(?<year>(?:19|20)\d{2}))`;
const AT_END = new RegExp(String.raw`(?:^|[^\p{L}\p{N}_])(?<raw>${DATE})[\s,.)\]]*$`, "iu");
const AT_START = new RegExp(String.raw`^[\s(\[]*(?<raw>${DATE})(?![\p{L}\p{N}_])`, "iu");
const OPEN =
  /^[\s([]*(?:(?:the|until)\s+)?(?:present|currently|current|now|ongoing|today|date)(?![\p{L}\p{N}_])/iu;

function monthNumber(word: string | undefined): number | null {
  if (!word || word.length < 3) return null;
  const index = MONTHS.findIndex((month) => month.startsWith(word.toLowerCase()));
  return index < 0 ? null : index + 1;
}

function read(match: RegExpExecArray | null): { year: number; month: number | null } | null {
  const part = match?.groups;
  if (!part) return null;
  if (part.isoYear) return { year: Number(part.isoYear), month: Number(part.isoMonth) };
  if (!part.numYear) return { year: Number(part.year), month: monthNumber(part.word) };
  const year = Number(part.numYear);
  const second = Number(part.second);
  if (part.first === undefined) return second >= 1 && second <= 12 ? { year, month: second } : null;
  const first = Number(part.first);
  if (first > 12 && second > 12) return null;
  if (second > 12) return { year, month: first };
  // "03/04/2021" is day first in one country and month first in another.
  return { year, month: first > 12 || part.mark === "." ? second : null };
}

function dateAtEnd(raw: string) {
  const match = AT_END.exec(raw);
  if (!match?.groups) return null;
  const before = raw.slice(0, raw.lastIndexOf(match.groups.raw));
  // "555-2019" is the middle of a number, not a year.
  return /\d[-/.]$/.test(before) ? null : read(match);
}

/** Only an end date can be open: "Present" is not a start. */
export function readDate(raw: string, canBeOpen = false): DateMark {
  if (canBeOpen && OPEN.test(raw)) return { raw, year: null, month: null, present: true };
  const found = dateAtEnd(raw) ?? read(AT_START.exec(raw));
  return { raw, year: found?.year ?? null, month: found?.month ?? null, present: false };
}
