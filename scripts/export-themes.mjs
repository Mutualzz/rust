import { writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { fileURLToPath, pathToFileURL } from "node:url";

const themesPackageUrl = new URL("../../packages/themes/", import.meta.url);
const outputUrl = new URL("../crates/ui/themes.json", import.meta.url);

const themes = await import(new URL("dist/index.mjs", themesPackageUrl).href);
const requireFromThemes = createRequire(fileURLToPath(new URL("package.json", themesPackageUrl)));
const uiCore = await import(pathToFileURL(requireFromThemes.resolve("@mutualzz/ui-core")).href);

const PLATFORM = "desktop";
const SEMANTIC_KEYS = ["primary", "neutral", "background", "surface", "danger", "warning", "success", "info"];
const TYPOGRAPHY_KEYS = ["primary", "secondary", "accent", "muted"];

function pick(source, keys) {
  return Object.fromEntries(keys.filter((key) => source?.[key] != null).map((key) => [key, String(source[key])]));
}

function exportBaseTheme(baseTheme) {
  return {
    id: baseTheme.id,
    name: baseTheme.name,
    type: baseTheme.type,
    style: "normal",
    colors: pick(baseTheme.colors, SEMANTIC_KEYS),
    onPrimary: String(baseTheme.colors.common.white),
    typography: pick(baseTheme.typography.colors, TYPOGRAPHY_KEYS),
  };
}

function exportDefinition(definition) {
  const baseTheme = definition.type === "dark" ? uiCore.baseDarkTheme : uiCore.baseLightTheme;
  const platform = definition.platforms?.[PLATFORM];

  const colors = {
    ...pick(baseTheme.colors, SEMANTIC_KEYS),
    ...pick(definition.colors, SEMANTIC_KEYS),
    ...pick(platform?.colors, SEMANTIC_KEYS),
  };
  const typography = {
    ...pick(baseTheme.typography.colors, TYPOGRAPHY_KEYS),
    ...pick(definition.typography.colors, TYPOGRAPHY_KEYS),
    ...pick(platform?.typography?.colors, TYPOGRAPHY_KEYS),
  };

  const gradients = definition.gradients
    ? {
        background: platform?.gradients?.background ?? definition.gradients.background,
        surface: platform?.gradients?.surface ?? definition.gradients.surface,
      }
    : undefined;

  if (definition.style === "gradient" && gradients) {
    colors.background = gradients.background[0]?.color ?? colors.background;
    colors.surface = gradients.surface[0]?.color ?? colors.surface;
  }

  return {
    id: definition.id,
    name: definition.name,
    type: definition.type,
    style: definition.style,
    colors,
    onPrimary: String(baseTheme.colors.common.white),
    typography,
    ...(gradients ? { gradients } : {}),
  };
}

const exported = [exportBaseTheme(uiCore.baseDarkTheme)];
for (const id of themes.darkBuiltInThemeIds) {
  const definition = themes.builtInThemeDefinitionsById[id];
  if (definition) exported.push(exportDefinition(definition));
}
for (const id of themes.lightBuiltInThemeIds) {
  if (id === "baseLight") {
    exported.push(exportBaseTheme(uiCore.baseLightTheme));
    continue;
  }
  const definition = themes.builtInThemeDefinitionsById[id];
  if (definition) exported.push(exportDefinition(definition));
}

await writeFile(outputUrl, `${JSON.stringify(exported, null, 2)}\n`);
console.log(`Exported ${exported.length} themes to ${fileURLToPath(outputUrl)}`);
