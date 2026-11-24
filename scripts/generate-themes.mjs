import { mkdir, readdir, rm, writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { fileURLToPath, pathToFileURL } from "node:url";

const themesPackageUrl = new URL("../../packages/themes/", import.meta.url);
const themeDirectoryUrl = new URL("../crates/ui-core/src/themes/", import.meta.url);
const definitionsDirectoryUrl = new URL("../crates/themes/src/definitions/", import.meta.url);

const themes = await import(new URL("dist/index.mjs", themesPackageUrl).href);
const requireFromThemes = createRequire(fileURLToPath(new URL("package.json", themesPackageUrl)));
const uiCore = await import(pathToFileURL(requireFromThemes.resolve("@mutualzz/ui-core")).href);

const GENERATED_HEADER = "";
const SEMANTIC_KEYS = ["primary", "neutral", "background", "surface", "danger", "warning", "success", "info"];
const TYPOGRAPHY_COLOR_KEYS = ["primary", "secondary", "accent", "muted"];

const rustString = (value) => JSON.stringify(String(value));
const rustFloat = (value) => (Number.isInteger(value) ? `${value}.0` : String(value));
const snakeCase = (value) => value.replace(/-/g, "_").replace(/([a-z0-9])([A-Z])/g, "$1_$2").toLowerCase();
const screamingCase = (value) => snakeCase(value).toUpperCase();
const kindVariant = (type) => (type === "dark" ? "ThemeKind::Dark" : "ThemeKind::Light");
const styleVariant = (style) => (style === "gradient" ? "ThemeStyle::Gradient" : "ThemeStyle::Normal");
const collectionVariant = (collection) => {
  if (!collection) throw new Error("Theme definition is missing a collection");
  return `ThemeCollection::${collection[0].toUpperCase()}${collection.slice(1)}`;
};
const indent = (text, depth) => text.split("\n").map((line) => (line ? " ".repeat(depth) + line : line)).join("\n");

function letterSpacingEm(value) {
  if (typeof value === "number") return value;
  const match = /^(-?[\d.]+)em$/.exec(value);
  if (!match) throw new Error(`Unsupported letterSpacing ${value}`);
  return Number(match[1]);
}

function partialStruct(typeName, source, keys) {
  const present = keys.filter((key) => source?.[key] != null);
  if (present.length === 0) return `${typeName}::EMPTY`;
  const fields = present.map((key) => `    ${key}: Some(${rustString(source[key])}),`).join("\n");
  const rest = present.length === keys.length ? "" : `\n    ..${typeName}::EMPTY`;
  return `${typeName} {\n${fields}${rest}\n}`;
}

function gradientStops(stops) {
  const items = stops
    .map((stop) => `    GradientStop {\n        color: ${rustString(stop.color)},\n        percent: ${rustFloat(stop.percent)},\n    },`)
    .join("\n");
  return `&[\n${items}\n]`;
}

function optionalStops(stops) {
  return stops ? `Some(${gradientStops(stops)})` : "None";
}

function platformTheme(platform) {
  if (!platform) return "None";
  const gradients = platform.gradients
    ? `Some(PartialThemeGradients {\n    background: ${indent(optionalStops(platform.gradients.background), 4).trimStart()},\n    surface: ${indent(optionalStops(platform.gradients.surface), 4).trimStart()},\n})`
    : "None";
  return `Some(PlatformTheme {
    colors: ${indent(partialStruct("PartialSemanticColors", platform.colors, SEMANTIC_KEYS), 4).trimStart()},
    gradients: ${indent(gradients, 4).trimStart()},
    typography: PlatformTypography {
        colors: ${indent(partialStruct("PartialTypographyColors", platform.typography?.colors, TYPOGRAPHY_COLOR_KEYS), 8).trimStart()},
    },
})`;
}

function definitionSource(definition) {
  const typographyColors = TYPOGRAPHY_COLOR_KEYS.map(
    (key) => `            ${key}: ${rustString(definition.typography.colors[key])},`,
  ).join("\n");
  const gradients = definition.gradients
    ? `Some(ThemeGradients {\n    background: ${indent(gradientStops(definition.gradients.background), 4).trimStart()},\n    surface: ${indent(gradientStops(definition.gradients.surface), 4).trimStart()},\n})`
    : "None";

  const body = `pub const ${screamingCase(definition.id)}_DEFINITION: ThemeDefinition = ThemeDefinition {
    id: ${rustString(definition.id)},
    name: ${rustString(definition.name)},
    description: ${rustString(definition.description)},
    adaptive: ${definition.adaptive},
    kind: ${kindVariant(definition.type)},
    style: ${styleVariant(definition.style)},
    collection: ${collectionVariant(definition.collection)},
    colors: ${indent(partialStruct("PartialSemanticColors", definition.colors, SEMANTIC_KEYS), 4).trimStart()},
    gradients: ${indent(gradients, 4).trimStart()},
    typography: ThemeDefinitionTypography {
        colors: ThemeTypographyColors {
${typographyColors}
        },
    },
    platforms: ThemePlatforms {
        mobile: ${indent(platformTheme(definition.platforms?.mobile), 8).trimStart()},
        desktop: ${indent(platformTheme(definition.platforms?.desktop), 8).trimStart()},
    },
};
`;
  const typeNames = [
    "GradientStop",
    "PartialSemanticColors",
    "PartialThemeGradients",
    "PartialTypographyColors",
    "PlatformTheme",
    "PlatformTypography",
    "ThemeCollection",
    "ThemeDefinition",
    "ThemeDefinitionTypography",
    "ThemeGradients",
    "ThemePlatforms",
    "ThemeTypographyColors",
  ].filter((typeName) => new RegExp(String.raw`\b${typeName}\b`).test(body));

  return `${GENERATED_HEADER}use mutualzz_ui_core::{ThemeKind, ThemeStyle};

use crate::types::{${typeNames.join(", ")}};

${body}`;
}

function baseThemeSource(functionName, theme) {
  const solid = (key) => `hex(${rustString(theme.colors[key])})`;
  const shadows = theme.shadows.map((shadow) => `            ${rustString(shadow)},`).join("\n");
  const typographyColors = TYPOGRAPHY_COLOR_KEYS.map(
    (key) => `                ${key}: hex(${rustString(theme.typography.colors[key])}),`,
  ).join("\n");

  return `${GENERATED_HEADER}use super::common_values::TYPOGRAPHY_LEVELS;
use crate::types::{
    ColorLike, CommonColors, Theme, ThemeColors, ThemeKind, ThemeStyle, ThemeTypography,
    TypographyColors,
};
use crate::utils::color_utils::hex;

pub fn ${functionName}() -> Theme {
    Theme {
        id: ${rustString(theme.id)}.into(),
        name: ${rustString(theme.name)}.into(),
        description: ${rustString(theme.description)}.into(),
        adaptive: ${theme.adaptive},
        kind: ${kindVariant(theme.type)},
        style: ${styleVariant(theme.style)},
        colors: ThemeColors {
            common: CommonColors {
                white: hex(${rustString(theme.colors.common.white)}),
                black: hex(${rustString(theme.colors.common.black)}),
            },
            primary: ${solid("primary")},
            neutral: ${solid("neutral")},
            background: ColorLike::Solid(${solid("background")}),
            surface: ColorLike::Solid(${solid("surface")}),
            danger: ${solid("danger")},
            warning: ${solid("warning")},
            success: ${solid("success")},
            info: ${solid("info")},
        },
        typography: ThemeTypography {
            levels: TYPOGRAPHY_LEVELS,
            font_family: ${rustString(theme.typography.fontFamily)},
            colors: TypographyColors {
${typographyColors}
            },
        },
        shadows: &[
${shadows}
        ],
        wallpaper: None,
    }
}
`;
}

function commonValuesSource(levels) {
  const entries = Object.entries(levels)
    .map(
      ([level, style]) => `    ${snakeCase(level)}: TypographyStyle {
        font_size: ${rustFloat(style.fontSize)},
        line_height: ${rustFloat(style.lineHeight)},
        font_weight: ${rustFloat(style.fontWeight)},
        letter_spacing_em: ${rustFloat(letterSpacingEm(style.letterSpacing))},
    },`,
    )
    .join("\n");
  return `${GENERATED_HEADER}use crate::types::{TypographyLevels, TypographyStyle};

pub const TYPOGRAPHY_LEVELS: TypographyLevels = TypographyLevels {
${entries}
};
`;
}

function definitionsIndexSource(definitions) {
  const ids = definitions.map((definition) => definition.id);
  const sorted = [...ids].sort();
  const modules = sorted.map((id) => `mod ${snakeCase(id)};`).join("\n");
  const reexports = sorted.map((id) => `pub use ${snakeCase(id)}::${screamingCase(id)}_DEFINITION;`).join("\n");
  const list = ids.map((id) => `    ${screamingCase(id)}_DEFINITION,`).join("\n");
  const idList = (values) => values.map((id) => `    ${rustString(id)},`).join("\n");

  return `${GENERATED_HEADER}${modules}

${reexports}

use crate::types::ThemeDefinition;

pub const DARK_BUILT_IN_THEME_IDS: &[&str] = &[
${idList(themes.darkBuiltInThemeIds)}
];

pub const LIGHT_BUILT_IN_THEME_IDS: &[&str] = &[
${idList(themes.lightBuiltInThemeIds)}
];

pub const BUILT_IN_THEME_DEFINITIONS: &[ThemeDefinition] = &[
${list}
];

pub fn built_in_theme_definition_by_id(id: &str) -> Option<&'static ThemeDefinition> {
    BUILT_IN_THEME_DEFINITIONS
        .iter()
        .find(|definition| definition.id == id)
}
`;
}

await mkdir(themeDirectoryUrl, { recursive: true });
await rm(definitionsDirectoryUrl, { recursive: true, force: true });
await mkdir(definitionsDirectoryUrl, { recursive: true });

await writeFile(new URL("common_values.rs", themeDirectoryUrl), commonValuesSource(uiCore.baseDarkTheme.typography.levels));
await writeFile(new URL("base_dark.rs", themeDirectoryUrl), baseThemeSource("base_dark_theme", uiCore.baseDarkTheme));
await writeFile(new URL("base_light.rs", themeDirectoryUrl), baseThemeSource("base_light_theme", uiCore.baseLightTheme));

const definitions = themes.builtInThemeDefinitions;
for (const definition of definitions) {
  await writeFile(new URL(`${snakeCase(definition.id)}.rs`, definitionsDirectoryUrl), definitionSource(definition));
}
await writeFile(new URL("mod.rs", definitionsDirectoryUrl), definitionsIndexSource(definitions));

function snapshotsSource(builtThemes) {
  const entries = builtThemes
    .map(
      (theme) => `    ThemeSnapshot {
        id: ${rustString(theme.id)},
        name: ${rustString(theme.name)},
        kind: ${rustString(theme.type)},
        style: ${rustString(theme.style)},
        colors_json: ${rustString(JSON.stringify(theme.colors))},
        typography_colors_json: ${rustString(JSON.stringify(theme.typography.colors))},
    },`,
    )
    .join("\n");
  return `${GENERATED_HEADER}pub struct ThemeSnapshot {
    pub id: &'static str,
    pub name: &'static str,
    pub kind: &'static str,
    pub style: &'static str,
    pub colors_json: &'static str,
    pub typography_colors_json: &'static str,
}

pub const BUILT_IN_THEME_SNAPSHOTS: &[ThemeSnapshot] = &[
${entries}
];
`;
}

await writeFile(new URL("../snapshots.rs", definitionsDirectoryUrl), snapshotsSource(themes.buildBuiltInThemes("desktop")));

function creatorBaseThemeJson(theme) {
  return JSON.stringify({
    id: theme.id,
    name: theme.name,
    description: theme.description,
    adaptive: theme.adaptive,
    type: theme.type,
    style: theme.style,
    colors: theme.colors,
    typography: {
      fontFamily: theme.typography.fontFamily,
      colors: theme.typography.colors,
    },
  });
}

const creatorBaseThemesUrl = new URL("../crates/client/src/theme_creator/base_themes.rs", import.meta.url);
await mkdir(new URL("./", creatorBaseThemesUrl), { recursive: true });
await writeFile(
  creatorBaseThemesUrl,
  `${GENERATED_HEADER}pub const BASE_DARK_THEME_JSON: &str = ${rustString(creatorBaseThemeJson(uiCore.baseDarkTheme))};

pub const BASE_LIGHT_THEME_JSON: &str = ${rustString(creatorBaseThemeJson(uiCore.baseLightTheme))};

pub const BASE_TYPOGRAPHY_LEVELS_JSON: &str = ${rustString(JSON.stringify(uiCore.baseDarkTheme.typography.levels))};
`,
);

const written = await readdir(definitionsDirectoryUrl);
console.log(`Generated ${written.length - 1} theme definitions, base themes and common values`);
