import { createRequire } from "node:module";
import { writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const scriptDirectory = dirname(fileURLToPath(import.meta.url));
const repositoryRoot = join(scriptDirectory, "..", "..");
const require = createRequire(join(repositoryRoot, "apps", "app", "package.json"));
const dayjs = require("dayjs");
const relativeTime = require("dayjs/plugin/relativeTime");
dayjs.extend(relativeTime);

const dayjsLocaleIds = {
  en: "en",
  ar: "ar",
  de: "de",
  es: "es",
  fr: "fr",
  it: "it",
  ja: "ja",
  ko: "ko",
  nl: "nl",
  pl: "pl",
  "pt-BR": "pt-br",
  ru: "ru",
  sv: "sv",
  tr: "tr",
  uk: "uk",
  "zh-CN": "zh-cn",
  "zh-TW": "zh-tw",
};

const monthFormatRules = { pl: "DayBeforeMonth", ru: "DayBeforeMonthSlavic", uk: "DayBeforeMonthSlavic" };
const relativeKeys = ["future", "past", "s", "m", "mm", "h", "hh", "d", "dd", "M", "MM", "y", "yy"];
const relativeFields = {
  future: "future",
  past: "past",
  s: "seconds",
  m: "minute",
  mm: "minutes",
  h: "hour",
  hh: "hours",
  d: "day",
  dd: "days",
  M: "month",
  MM: "months",
  y: "year",
  yy: "years",
};

const rustString = (value) => JSON.stringify(value);
const rustArray = (values) => `[${values.map(rustString).join(", ")}]`;
const standaloneAndFormat = (value) =>
  typeof value === "function" ? [value.s, value.f] : [value, null];

const entries = Object.entries(dayjsLocaleIds).map(([appLocale, dayjsId]) => {
  if (dayjsId !== "en") require(`dayjs/locale/${dayjsId}`);
  const locale = dayjs.Ls[dayjsId];
  const weekdays = locale.weekdays;
  const weekdaysShort = locale.weekdaysShort ?? weekdays.map((weekday) => weekday.slice(0, 3));
  const [months, monthsFormat] = standaloneAndFormat(locale.months);
  const [monthsShortStandalone, monthsShortFormat] = locale.monthsShort
    ? standaloneAndFormat(locale.monthsShort)
    : [months.map((month) => month.slice(0, 3)), null];
  const relative = locale.relativeTime;
  const relativeLines = relativeKeys
    .map((key) => {
      const value = relative[key];
      const field = relativeFields[key];
      return typeof value === "string"
        ? `            ${field}: Some(${rustString(value)}),`
        : `            ${field}: None,`;
    })
    .join("\n");
  return `    (
        ${rustString(appLocale)},
        LocaleData {
            weekdays: ${rustArray(weekdays)},
            weekdays_short: ${rustArray(weekdaysShort)},
            months: ${rustArray(months)},
            months_format: ${monthsFormat ? `Some(${rustArray(monthsFormat)})` : "None"},
            months_short: ${rustArray(monthsShortStandalone)},
            months_short_format: ${monthsShortFormat ? `Some(${rustArray(monthsShortFormat)})` : "None"},
            month_format_rule: MonthFormatRule::${monthFormatRules[appLocale] ?? "Never"},
            relative: RelativeStrings {
${relativeLines}
            },
        },
    ),`;
});

const output = `use crate::locale_data_types::{LocaleData, MonthFormatRule, RelativeStrings};

pub(crate) static LOCALES: [(&str, LocaleData); ${entries.length}] = [
${entries.join("\n")}
];
`;

const outputPath = join(repositoryRoot, "rust", "crates", "i18n", "src", "locale_data.rs");
writeFileSync(outputPath, output);
console.log(`wrote ${outputPath}`);
