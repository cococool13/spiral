import assert from "node:assert/strict";
import { test } from "node:test";
import { classesInCss, classesInSource } from "./check-classes.mjs";

test("a static class with no selector is a miss", () => {
  const used = classesInSource(
    "A.tsx",
    `export function A(){ return <div className={kind === "nope" ? "alpha beta" : "gamma"} />; }`,
  );
  const defined = classesInCss(".alpha {}\n.beta {}");
  const missing = [...used].filter((name) => !defined.has(name)).sort();
  assert.deepEqual(missing, ["gamma"]);
  assert.equal(used.has("nope"), false);
});

test("a joined class list counts", () => {
  const used = classesInSource(
    "B.tsx",
    `export function B({ className }) {
      const classes = ["btn", on ? "btn--primary" : ""].filter(Boolean).join(" ");
      return <button className={classes} />;
    }`,
  );
  assert.equal(used.has("btn"), true);
  assert.equal(used.has("btn--primary"), true);
  assert.equal(used.has("className"), false);
});
