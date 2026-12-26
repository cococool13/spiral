// Fails when a static className in apps/spiral/src/**/*.tsx has no selector
// in the app's CSS.
import { readdirSync, readFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
// TypeScript 7 ships no JS compiler API; this scanner reads the AST through the 6.x package.
import ts from "@typescript/typescript6";

const here = dirname(fileURLToPath(import.meta.url));
const srcRoot = join(here, "../src");

const CLASS_OPS = new Set([
  ts.SyntaxKind.PlusToken,
  ts.SyntaxKind.AmpersandAmpersandToken,
  ts.SyntaxKind.BarBarToken,
  ts.SyntaxKind.QuestionQuestionToken,
]);

function literals(node, sourceFile, seen) {
  if (!node) return [];
  if (ts.isStringLiteral(node) || ts.isNoSubstitutionTemplateLiteral(node)) return [node.text];
  if (ts.isTemplateExpression(node)) {
    const parts = [node.head.text];
    for (const span of node.templateSpans) parts.push(span.literal.text);
    return parts;
  }
  if (
    ts.isParenthesizedExpression(node) ||
    ts.isAsExpression(node) ||
    ts.isSatisfiesExpression(node) ||
    ts.isTypeAssertionExpression(node) ||
    ts.isNonNullExpression(node)
  ) {
    return literals(node.expression, sourceFile, seen);
  }
  if (ts.isConditionalExpression(node)) {
    return [
      ...literals(node.whenTrue, sourceFile, seen),
      ...literals(node.whenFalse, sourceFile, seen),
    ];
  }
  if (ts.isBinaryExpression(node) && CLASS_OPS.has(node.operatorToken.kind)) {
    return [...literals(node.left, sourceFile, seen), ...literals(node.right, sourceFile, seen)];
  }
  if (ts.isArrayLiteralExpression(node)) {
    return node.elements.flatMap((element) =>
      ts.isSpreadElement(element) ? [] : literals(element, sourceFile, seen),
    );
  }
  if (ts.isCallExpression(node) || ts.isPropertyAccessExpression(node)) {
    const fromObject = literals(node.expression, sourceFile, seen);
    const fromArgs = ts.isCallExpression(node)
      ? node.arguments.flatMap((arg) => literals(arg, sourceFile, seen))
      : [];
    return [...fromObject, ...fromArgs];
  }
  if (ts.isIdentifier(node)) return fromBinding(node.text, sourceFile, seen);
  return [];
}

function fromBinding(name, sourceFile, seen) {
  if (seen.has(name)) return [];
  seen.add(name);
  const found = [];
  function visit(node) {
    if (
      ts.isVariableDeclaration(node) &&
      ts.isIdentifier(node.name) &&
      node.name.text === name &&
      node.initializer
    ) {
      found.push(...literals(node.initializer, sourceFile, seen));
    }
    ts.forEachChild(node, visit);
  }
  visit(sourceFile);
  return found;
}

export function classesInSource(fileName, text) {
  const sourceFile = ts.createSourceFile(fileName, text, ts.ScriptTarget.Latest, true, ts.ScriptKind.TSX);
  const texts = [];
  function visit(node) {
    if (
      ts.isJsxAttribute(node) &&
      ts.isIdentifier(node.name) &&
      node.name.text === "className" &&
      node.initializer
    ) {
      if (ts.isStringLiteral(node.initializer)) texts.push(node.initializer.text);
      else if (ts.isJsxExpression(node.initializer)) {
        texts.push(...literals(node.initializer.expression, sourceFile, new Set()));
      }
    }
    ts.forEachChild(node, visit);
  }
  visit(sourceFile);
  const tokens = new Set();
  for (const value of texts) {
    for (const token of value.split(/\s+/)) {
      if (/^[A-Za-z_][A-Za-z0-9_-]*$/.test(token)) tokens.add(token);
    }
  }
  return tokens;
}

export function classesInCss(css) {
  const stripped = css.replace(/\/\*[\s\S]*?\*\//g, "");
  const found = new Set();
  const pattern = /\.([A-Za-z_][A-Za-z0-9_-]*)/g;
  for (const match of stripped.matchAll(pattern)) found.add(match[1]);
  return found;
}

function filesEnding(suffix) {
  return readdirSync(srcRoot, { recursive: true })
    .filter((name) => name.endsWith(suffix))
    .map((name) => join(srcRoot, name));
}

function audit() {
  const defined = new Set();
  for (const file of filesEnding(".css")) {
    for (const name of classesInCss(readFileSync(file, "utf8"))) defined.add(name);
  }
  const missing = [];
  for (const file of filesEnding(".tsx")) {
    const used = classesInSource(file, readFileSync(file, "utf8"));
    for (const name of used) {
      if (!defined.has(name)) {
        missing.push(`${relative(srcRoot, file)}: ${name}`);
      }
    }
  }
  missing.sort();
  return missing;
}

function main() {
  const missing = audit();
  if (missing.length > 0) {
    console.error(`check-classes: no CSS rule for:\n${missing.join("\n")}`);
    process.exit(1);
  }
  console.log("check-classes: every static className has a selector");
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) main();
