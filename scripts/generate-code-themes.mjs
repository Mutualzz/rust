import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const rustRoot = join(dirname(fileURLToPath(import.meta.url)), "..");
const themesDirectory = join(rustRoot, "..", "node_modules", "@shikijs", "themes", "dist");
const outputDirectory = join(rustRoot, "crates", "client", "src", "markdown");
const outputPath = join(outputDirectory, "code_themes.rs");

const themes = [
  ["GITHUB_DARK", "github-dark"],
  ["GITHUB_LIGHT", "github-light"],
];

const quote = (value) => JSON.stringify(value);

const blocks = [];
for (const [constant, name] of themes) {
  const theme = (await import(pathToFileURL(join(themesDirectory, `${name}.mjs`)).href)).default;
  const foreground = theme.fg ?? theme.colors?.["editor.foreground"];
  const rules = [];
  for (const rule of theme.tokenColors ?? theme.settings ?? []) {
    const ruleForeground = rule.settings?.foreground;
    if (!rule.scope || !ruleForeground) continue;
    const scopes = (Array.isArray(rule.scope) ? rule.scope : rule.scope.split(","))
      .map((scope) => scope.trim())
      .filter(Boolean);
    if (!scopes.length) continue;
    rules.push(
      `        CodeThemeRule { scopes: &[${scopes.map(quote).join(", ")}], foreground: ${quote(ruleForeground)} },`,
    );
  }
  blocks.push(`pub const ${constant}: CodeThemeData = CodeThemeData {
    name: ${quote(name)},
    foreground: ${quote(foreground)},
    rules: &[
${rules.join("\n")}
    ],
};`);
}

mkdirSync(outputDirectory, { recursive: true });
writeFileSync(
  outputPath,
  `use super::highlight::{CodeThemeData, CodeThemeRule};

${blocks.join("\n\n")}
`,
);
console.log(`Wrote ${outputPath}`);
