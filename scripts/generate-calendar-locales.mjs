import { readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const scriptDirectory = dirname(fileURLToPath(import.meta.url));
const repositoryRoot = join(scriptDirectory, "..", "..");
const localesDirectory = join(repositoryRoot, "packages", "i18n", "src", "locales");
const outputPath = join(scriptDirectory, "..", "crates", "ui", "src", "calendar", "locale_data.rs");

const locales = readdirSync(localesDirectory, { withFileTypes: true })
  .filter((entry) => entry.isDirectory())
  .map((entry) => entry.name)
  .sort((first, second) => (first === "en" ? -1 : second === "en" ? 1 : first.localeCompare(second)));

const sampleYear = 2026;
const referenceSundayYear = 2023;

const rustString = (value) =>
  `"${Array.from(value)
    .map((character) => {
      const code = character.codePointAt(0);
      if (character === '"') return '\\"';
      if (character === "\\") return "\\\\";
      if (code < 0x20 || code > 0x7e) return `\\u{${code.toString(16)}}`;
      return character;
    })
    .join("")}"`;

const rustStringArray = (values) => `[${values.map(rustString).join(", ")}]`;

const partOf = (formatter, date, type) =>
  formatter.formatToParts(date).find((part) => part.type === type)?.value ?? "";

const describePattern = (locale, options) => {
  const formatter = new Intl.DateTimeFormat(locale, options);
  const sample = new Date(sampleYear, 2, 5, 15, 7);
  return formatter.formatToParts(sample).map((part) => {
    switch (part.type) {
      case "literal":
        return `PatternPart::Literal(${rustString(part.value)})`;
      case "year":
        return "PatternPart::Year";
      case "month": {
        if (/^\p{Nd}+$/u.test(part.value)) {
          return part.value.length === 2 ? "PatternPart::MonthTwoDigit" : "PatternPart::Month";
        }
        const names = Array.from({ length: 12 }, (_value, month) =>
          partOf(formatter, new Date(sampleYear, month, 5, 15, 7), "month"),
        );
        return `PatternPart::MonthName(${rustStringArray(names)})`;
      }
      case "day":
        return part.value.length === 2 ? "PatternPart::DayTwoDigit" : "PatternPart::Day";
      case "weekday": {
        const names = Array.from({ length: 7 }, (_value, weekday) =>
          partOf(formatter, new Date(referenceSundayYear, 0, 1 + weekday), "weekday"),
        );
        return `PatternPart::Weekday(${rustStringArray(names)})`;
      }
      case "hour":
        return "PatternPart::Hour";
      case "minute":
        return "PatternPart::Minute";
      case "dayPeriod": {
        const morning = partOf(formatter, new Date(sampleYear, 2, 5, 3, 7), "dayPeriod");
        const afternoon = partOf(formatter, new Date(sampleYear, 2, 5, 15, 7), "dayPeriod");
        return `PatternPart::DayPeriod(${rustStringArray([morning, afternoon])})`;
      }
      default:
        throw new Error(`Unexpected ${part.type} part in ${locale} ${JSON.stringify(options)}`);
    }
  });
};

const patternLiteral = (parts) => `&[${parts.join(", ")}]`;

const numericDate = { numberingSystem: "latn", year: "numeric", month: "2-digit", day: "2-digit" };
const numericTime = (hourCycle) => ({ numberingSystem: "latn", hour: "2-digit", minute: "2-digit", hourCycle });

const describeLocale = (locale) => {
  const weekInfo = new Intl.Locale(locale).getWeekInfo?.() ?? new Intl.Locale(locale).weekInfo;
  const hourCycle = new Intl.DateTimeFormat(locale, { hour: "numeric" }).resolvedOptions().hourCycle;
  const numberFormat = new Intl.NumberFormat(locale, { useGrouping: false });
  const digits = Array.from({ length: 10 }, (_value, digit) => numberFormat.format(digit));
  const monthNames = (month) =>
    Array.from({ length: 12 }, (_value, index) =>
      new Intl.DateTimeFormat(locale, { month }).format(new Date(referenceSundayYear, index, 1)),
    );
  const weekdayNames = (weekday) =>
    Array.from({ length: 7 }, (_value, index) =>
      new Intl.DateTimeFormat(locale, { weekday }).format(new Date(referenceSundayYear, 0, 1 + index)),
    );
  const dayPeriodFormatter = new Intl.DateTimeFormat(locale, { hour: "numeric", hourCycle: "h12" });
  const dayPeriods = [3, 15].map(
    (hours) => partOf(dayPeriodFormatter, new Date(sampleYear, 0, 1, hours), "dayPeriod") || (hours < 12 ? "AM" : "PM"),
  );

  return `    CalendarLocale {
        tag: ${rustString(locale)},
        week_start: ${(weekInfo?.firstDay ?? 7) % 7},
        twelve_hour: ${hourCycle === "h11" || hourCycle === "h12"},
        digits: ${rustStringArray(digits)},
        month_long: ${rustStringArray(monthNames("long"))},
        month_short: ${rustStringArray(monthNames("short"))},
        weekday_narrow: ${rustStringArray(weekdayNames("narrow"))},
        weekday_long: ${rustStringArray(weekdayNames("long"))},
        day_periods: ${rustStringArray(dayPeriods)},
        month_year: ${patternLiteral(describePattern(locale, { month: "long", year: "numeric" }))},
        year: ${patternLiteral(describePattern(locale, { year: "numeric" }))},
        full_date: ${patternLiteral(describePattern(locale, { dateStyle: "full" }))},
        numeric_date: ${patternLiteral(describePattern(locale, numericDate))},
        numeric_time_12: ${patternLiteral(describePattern(locale, numericTime("h12")))},
        numeric_time_23: ${patternLiteral(describePattern(locale, numericTime("h23")))},
        numeric_date_time_12: ${patternLiteral(describePattern(locale, { ...numericDate, ...numericTime("h12") }))},
        numeric_date_time_23: ${patternLiteral(describePattern(locale, { ...numericDate, ...numericTime("h23") }))},
    },`;
};

const output = `use super::locale_data_types::{CalendarLocale, PatternPart};

pub const CALENDAR_LOCALES: &[CalendarLocale] = &[
${locales.map(describeLocale).join("\n")}
];
`;

writeFileSync(outputPath, output);
console.log(`Wrote ${locales.length} calendar locales to ${outputPath}`);
