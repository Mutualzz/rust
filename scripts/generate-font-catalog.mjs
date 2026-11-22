import { readFileSync, mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const rustRoot = join(dirname(fileURLToPath(import.meta.url)), "..");
const sourcePath = join(rustRoot, "..", "packages", "ui-core", "src", "fonts", "fontCatalog.ts");
const outputDirectory = join(rustRoot, "crates", "client", "src", "fonts");
const outputPath = join(outputDirectory, "font_catalog.rs");

const source = readFileSync(sourcePath, "utf8");
const start = source.indexOf("export const FONT_CATALOG");
const body = source.slice(source.indexOf("[", start), source.indexOf("] as const;", start) + 1);
const entryPattern = /(google|fontshare)\(\s*"([^"]+)",\s*"([^"]+)",\s*"([^"]+)",\s*\[([^\]]*)\]\s*\)/g;
const entries = [];
for (const match of body.matchAll(entryPattern)) {
  const [, provider, id, family, category, weights] = match;
  entries.push({
    provider,
    id,
    family,
    category,
    weights: weights.split(",").map((weight) => weight.trim()).filter(Boolean),
  });
}

const quote = (value) => JSON.stringify(value);
const lines = entries.map(
  (entry) =>
    `    FontDefinition { id: ${quote(entry.id)}, family: ${quote(entry.family)}, category: ${quote(entry.category)}, weights: &[${entry.weights.join(", ")}], provider: FontProvider::${entry.provider === "google" ? "Google" : "Fontshare"} },`,
);

mkdirSync(outputDirectory, { recursive: true });
writeFileSync(
  outputPath,
  `use super::{FontDefinition, FontProvider};

pub const FONT_CATALOG: [FontDefinition; ${entries.length}] = [
${lines.join("\n")}
];
`,
);
console.log(`wrote ${entries.length} fonts to ${outputPath}`);
