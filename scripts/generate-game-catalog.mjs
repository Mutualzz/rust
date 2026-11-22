import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const rustRoot = join(dirname(fileURLToPath(import.meta.url)), "..");
const sourcePath = join(
  rustRoot,
  "..",
  "apps",
  "app",
  "src",
  "renderer",
  "src",
  "presence",
  "builtinGameCatalog.ts"
);
const outputPath = join(rustRoot, "crates", "client", "src", "games", "fallback_catalog.rs");

const marker = "FALLBACK_GAME_CATALOG: GameCatalogEntry[] = ";
const source = readFileSync(sourcePath, "utf8");
const start = source.indexOf(marker) + marker.length;
const literal = source.slice(start, source.indexOf("];", start) + 1);
const entries = new Function(`return ${literal};`)();

const quote = (value) => JSON.stringify(value);
const lines = entries.map((entry) => {
  const exes = entry.exes.map(quote).join(", ");
  const matchers = (entry.argMatchers ?? [])
    .map((matcher) => `(${quote(matcher.exe)}, &[${matcher.includes.map(quote).join(", ")}])`)
    .join(", ");
  return `    (${quote(entry.id)}, ${quote(entry.name)}, &[${exes}], &[${matchers}]),`;
});

const output = `type FallbackEntry = (
    &'static str,
    &'static str,
    &'static [&'static str],
    &'static [(&'static str, &'static [&'static str])],
);

pub const FALLBACK_GAME_CATALOG: [FallbackEntry; ${entries.length}] = [
${lines.join("\n")}
];
`;

writeFileSync(outputPath, output);
console.log(`wrote ${entries.length} games to ${outputPath}`);
