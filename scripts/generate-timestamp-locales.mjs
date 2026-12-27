import { readdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const scriptDirectory = dirname(fileURLToPath(import.meta.url));
const repositoryRoot = join(scriptDirectory, "..", "..");
const localesDirectory = join(repositoryRoot, "packages", "i18n", "src", "locales");
const outputPath = join(scriptDirectory, "..", "crates", "i18n", "src", "timestamp_locale_data.rs");

const locales = readdirSync(localesDirectory, { withFileTypes: true })
  .filter((entry) => entry.isDirectory())
  .map((entry) => entry.name)
  .sort((first, second) => (first === "en" ? -1 : second === "en" ? 1 : first.localeCompare(second)));

const STYLES = [
  ["short_time", { timeStyle: "short" }],
  ["medium_time", { timeStyle: "medium" }],
  ["short_date", { dateStyle: "short" }],
  ["numeric_date", { year: "numeric", month: "numeric", day: "numeric" }],
  ["long_date", { dateStyle: "long" }],
  ["long_date_time", { dateStyle: "long", timeStyle: "short" }],
  ["full_date_time", { dateStyle: "full", timeStyle: "short" }],
  ["event_time", { weekday: "short", month: "short", day: "numeric", hour: "numeric", minute: "2-digit" }],
  ["month_day", { month: "long", day: "numeric" }],
];
const UNITS = ["second", "minute", "hour", "day", "month", "year"];
const SAMPLE_COUNTS = [0, 1, 2, 3, 5, 11, 20, 100, 1_000_000];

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

const sample = (year, month, day, hour = 7) => new Date(Date.UTC(year, month, day, hour, 7, 9));

const partOf = (formatter, date, type) =>
  formatter.formatToParts(date).find((part) => part.type === type)?.value ?? "";

const expectSame = (current, next, label) => {
  if (current && JSON.stringify(current) !== JSON.stringify(next))
    throw new Error(`${label} differ: ${current} / ${next}`);
  return next;
};

const describeLocale = (locale) => {
  const names = { months: null, weekdays: null, shortMonths: null, shortWeekdays: null, dayPeriods: null, eventDayPeriods: null };

  const describePattern = (options) => {
    const formatter = new Intl.DateTimeFormat(locale, { ...options, timeZone: "UTC" });
    const isTwelveHour = ["h11", "h12"].includes(formatter.resolvedOptions().hourCycle);

    return formatter.formatToParts(sample(2026, 2, 5)).map((part) => {
      const isTwoDigit = part.value.length === 2;
      switch (part.type) {
        case "literal":
          return `TimestampPart::Literal(${rustString(part.value.replaceAll(String.fromCodePoint(0x202f), " "))})`;
        case "year":
          return isTwoDigit ? "TimestampPart::YearTwoDigit" : "TimestampPart::Year";
        case "month":
          if (/^\p{Nd}+$/u.test(part.value))
            return isTwoDigit ? "TimestampPart::MonthTwoDigit" : "TimestampPart::Month";
          if (options.month === "short") {
            names.shortMonths = expectSame(
              names.shortMonths,
              Array.from({ length: 12 }, (_value, month) => partOf(formatter, sample(2026, month, 5), "month")),
              `${locale} short months`,
            );
            return "TimestampPart::MonthShort";
          }
          names.months = expectSame(
            names.months,
            Array.from({ length: 12 }, (_value, month) => partOf(formatter, sample(2026, month, 5), "month")),
            `${locale} months`,
          );
          return "TimestampPart::MonthName";
        case "day":
          return isTwoDigit ? "TimestampPart::DayTwoDigit" : "TimestampPart::Day";
        case "weekday":
          if (options.weekday === "short") {
            names.shortWeekdays = expectSame(
              names.shortWeekdays,
              Array.from({ length: 7 }, (_value, weekday) => partOf(formatter, sample(2023, 0, 1 + weekday), "weekday")),
              `${locale} short weekdays`,
            );
            return "TimestampPart::WeekdayShort";
          }
          names.weekdays = expectSame(
            names.weekdays,
            Array.from({ length: 7 }, (_value, weekday) => partOf(formatter, sample(2023, 0, 1 + weekday), "weekday")),
            `${locale} weekdays`,
          );
          return "TimestampPart::Weekday";
        case "hour":
          if (isTwelveHour) return "TimestampPart::HourTwelve";
          return isTwoDigit ? "TimestampPart::HourTwoDigit" : "TimestampPart::Hour";
        case "minute":
          return "TimestampPart::Minute";
        case "second":
          return "TimestampPart::Second";
        case "dayPeriod": {
          const periods = Array.from({ length: 24 }, (_value, hour) =>
            partOf(formatter, sample(2026, 2, 5, hour), "dayPeriod"),
          );
          if (!options.timeStyle) {
            names.eventDayPeriods = expectSame(names.eventDayPeriods, periods, `${locale} event day periods`);
            return "TimestampPart::EventDayPeriod";
          }
          names.dayPeriods = expectSame(names.dayPeriods, periods, `${locale} day periods`);
          return "TimestampPart::DayPeriod";
        }
        default:
          throw new Error(`Unexpected ${part.type} part in ${locale} ${JSON.stringify(options)}`);
      }
    });
  };

  const patterns = STYLES.map(
    ([field, options]) => `        ${field}: &[${describePattern(options).join(", ")}],`,
  );

  const pluralRules = new Intl.PluralRules(locale);
  const relativeFormatter = new Intl.RelativeTimeFormat(locale);
  const samples = new Map(SAMPLE_COUNTS.map((count) => [pluralRules.select(count), count]));
  const missing = pluralRules.resolvedOptions().pluralCategories.filter((category) => !samples.has(category));
  if (missing.length > 0 && missing.some((category) => category !== "other"))
    throw new Error(`No sample for ${missing} in ${locale}`);
  if (!samples.has("other")) samples.set("other", 1.5);

  const describeRelative = (unit, sign) => {
    const templates = [...samples].map(([category, count]) => {
      const parts = relativeFormatter.formatToParts(sign * count, unit);
      let hasNumber = false;
      const template = parts
        .map((part) => {
          if (part.type === "literal") return part.value;
          if (hasNumber) return "";
          hasNumber = true;
          return "{0}";
        })
        .join("");
      return `(PluralCategory::${category[0].toUpperCase()}${category.slice(1)}, ${rustString(template)})`;
    });
    return `&[${templates.join(", ")}]`;
  };

  const groupOf = (value) =>
    new Intl.NumberFormat(locale).formatToParts(value).find((part) => part.type === "group")?.value ?? "";

  const relative = (sign) => `[${UNITS.map((unit) => describeRelative(unit, sign)).join(", ")}]`;

  return `    TimestampLocale {
        tag: ${rustString(locale)},
        months: ${rustStringArray(names.months ?? Array(12).fill(""))},
        weekdays: ${rustStringArray(names.weekdays ?? Array(7).fill(""))},
        short_months: ${rustStringArray(names.shortMonths ?? Array(12).fill(""))},
        short_weekdays: ${rustStringArray(names.shortWeekdays ?? Array(7).fill(""))},
        day_periods: ${rustStringArray(names.dayPeriods ?? Array(24).fill(""))},
        event_day_periods: ${rustStringArray(names.eventDayPeriods ?? Array(24).fill(""))},
${patterns.join("\n")}
        group_separator: ${rustString(groupOf(1_234_567))},
        groups_four_digits: ${groupOf(1234) !== ""},
        relative_past: ${relative(-1)},
        relative_future: ${relative(1)},
    },`;
};

const output = `use crate::plural::PluralCategory;
use crate::timestamp_format::{TimestampLocale, TimestampPart};

pub const TIMESTAMP_LOCALES: &[TimestampLocale] = &[
${locales.map(describeLocale).join("\n")}
];
`;

writeFileSync(outputPath, output);
console.log(`Wrote ${locales.length} timestamp locales to ${outputPath}`);
