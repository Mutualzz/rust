import { mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const rustRoot = join(dirname(fileURLToPath(import.meta.url)), "..");
const packagesRoot = join(rustRoot, "..", "packages");
const sourceLocalesRoot = join(packagesRoot, "i18n", "src", "locales");
const crateRoot = join(rustRoot, "crates", "i18n");
const outputLocalesRoot = join(crateRoot, "locales");
const catalogPath = join(crateRoot, "src", "catalog.rs");

const i18n = await import(pathToFileURL(join(packagesRoot, "i18n", "dist", "index.mjs")).href);
const { supportedLocales, localeNativeNames } = i18n;

const namespaces = readdirSync(join(sourceLocalesRoot, "en"))
  .filter((file) => file.endsWith(".json"))
  .map((file) => file.slice(0, -".json".length))
  .sort();

rmSync(outputLocalesRoot, { recursive: true, force: true });

for (const locale of supportedLocales) {
  mkdirSync(join(outputLocalesRoot, locale), { recursive: true });
  for (const namespace of namespaces) {
    const sourcePath = join(sourceLocalesRoot, locale, `${namespace}.json`);
    let content;
    try {
      content = JSON.parse(readFileSync(sourcePath, "utf8"));
    } catch {
      content = {};
    }
    writeFileSync(join(outputLocalesRoot, locale, `${namespace}.json`), JSON.stringify(content));
  }
}

const quote = (value) => JSON.stringify(value);

const sourceArms = supportedLocales
  .flatMap((locale) =>
    namespaces.map(
      (namespace) =>
        `        (${quote(locale)}, ${quote(namespace)}) => Some(include_str!(${quote(
          `../locales/${locale}/${namespace}.json`
        )})),`
    )
  )
  .join("\n");

const output = `pub const SUPPORTED_LOCALES: [&str; ${supportedLocales.length}] = [
${supportedLocales.map((locale) => `    ${quote(locale)},`).join("\n")}
];

pub const NAMESPACES: [&str; ${namespaces.length}] = [
${namespaces.map((namespace) => `    ${quote(namespace)},`).join("\n")}
];

pub const LOCALE_NATIVE_NAMES: [(&str, &str); ${supportedLocales.length}] = [
${supportedLocales
  .map((locale) => `    (${quote(locale)}, ${quote(localeNativeNames[locale])}),`)
  .join("\n")}
];

pub fn namespace_source(locale: &str, namespace: &str) -> Option<&'static str> {
    match (locale, namespace) {
${sourceArms}
        _ => None,
    }
}
`;

writeFileSync(catalogPath, output);
console.log(
  `wrote ${supportedLocales.length} locales x ${namespaces.length} namespaces to ${outputLocalesRoot}`
);
