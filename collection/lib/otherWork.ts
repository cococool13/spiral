export type WorkKind = "Website" | "Print" | "Tool" | "App";

export interface OtherProject {
  /** Stable id. The cover is /public/work/<id>.webp, 16:10, 1440×900 source. */
  id: string;
  name: string;
  /** One line. State what it is; never sell it. */
  description: string;
  /** Short kind label — the only metadata a card carries. */
  kind: WorkKind;
  /** Alt text for the cover. Describes the screen, not the project. */
  coverAlt: string;
  /** Leave null to render the card without a link until the project is public. */
  href: string | null;
  /** Place, when it is a fact. Never invented. */
  where?: string;
}

export const KIND_FILTERS: Array<"All" | WorkKind> = [
  "All",
  "Website",
  "Print",
  "Tool",
  "App",
];

export const otherWork: OtherProject[] = [
  {
    id: "retirement-plan-evaluator",
    name: "Retirement Plan Evaluator",
    description:
      "Four-step intake that emails a plan summary PDF. Live on Cloudflare Workers for JCC.",
    kind: "Tool",
    coverAlt: "Step one of the evaluator, a company information form under a stepper.",
    href: "https://jcc-retirement-plan-evaluator.cohencool.workers.dev",
    where: "JCC",
  },
  {
    id: "jcc-client-forms",
    name: "JCC Client Forms",
    description:
      "Confidential Profile and household expense worksheet. Submissions email a PDF and spreadsheet.",
    kind: "Tool",
    coverAlt:
      "Chooser page with two cards: Confidential Profile and Household Expense Worksheet.",
    href: "https://jcc-client-forms.cohencool.workers.dev",
    where: "JCC",
  },
  {
    id: "jcc-calculators",
    name: "JCC Calculators",
    description:
      "Advisor calculator hub. Pension vs lump sum is live. Buy vs lease and mortgage are next. Link only.",
    kind: "Tool",
    coverAlt:
      "Calculators hub with a live Pension vs. lump sum control and two coming-soon rows.",
    href: "https://jcc-calculators.cohencool.workers.dev",
    where: "JCC",
  },
  {
    id: "jcc-secure",
    name: "SECURE Case Study",
    description:
      "Static 401(k) case study for a multi-specialty group. Participation up 60%, fees down 26%.",
    kind: "Website",
    coverAlt: "The case study landing page with a headline and summary figures.",
    href: "https://jcc-secure.cohencool.workers.dev",
    where: "JCC",
  },
  {
    id: "jcc-templates",
    name: "JCC Client Templates",
    description:
      "LinkedIn and social templates for Jacobs, Coolidge & Company. HTML, PNG, JPG, and PDF exports.",
    kind: "Print",
    coverAlt:
      "The Money-Rule Cheat Sheet template over a bridge photograph with a six-rule table.",
    href: null,
    where: "JCC",
  },
  {
    id: "propscanner",
    name: "PropScanner",
    description:
      "Signal-only +EV player-prop scanner. De-vigs sharp books; dashboard on Cloudflare Workers.",
    kind: "Tool",
    coverAlt: "The scanner's top single picks, each card showing a line and its edge.",
    href: "https://propscanner.cohencool.workers.dev",
  },
  {
    id: "pulse",
    name: "Pulse",
    description:
      "One-thumb iOS rhythm game built on eight real cardiac rhythms. Free; no ads or analytics.",
    kind: "App",
    coverAlt:
      "Rhythm picker listing Normal Sinus, Bigeminy, and Wenckebach on a dark card list.",
    href: "https://pulse-6or.pages.dev/",
  },
];

export function countLine(kind: "All" | WorkKind, n: number): string {
  if (kind === "All") return `${n} things built outside the Collection.`;
  const noun = kind === "Print" ? "print piece" : kind.toLowerCase();
  return `${n} ${noun}${n === 1 ? "" : "s"}.`;
}
