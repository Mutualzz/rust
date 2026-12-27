import { readFile, writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { fileURLToPath, pathToFileURL } from "node:url";

const appPackageUrl = new URL("../../apps/app/package.json", import.meta.url);
const outputUrl = new URL("../crates/client/src/markdown/emoji_data.rs", import.meta.url);
const requireFromApp = createRequire(fileURLToPath(appPackageUrl));

const { joinShortcodes } = await import(pathToFileURL(requireFromApp.resolve("emojibase")).href);
const readJson = async (specifier) =>
  JSON.parse(await readFile(requireFromApp.resolve(specifier), "utf8"));

const emojiData = await readJson("emojibase-data/en/data.json");
const shortcodeSets = await Promise.all(
  [
    "emojibase-data/en/shortcodes/emojibase.json",
    "emojibase-data/en/shortcodes/joypixels.json",
    "emojibase-data/en/shortcodes/cldr-native.json",
    "emojibase-data/en/shortcodes/github.json",
    "emojibase-data/en/shortcodes/iamcal.json",
    "emojibase-data/en/shortcodes/cldr.json",
  ].map(readJson),
);

const defaultEmojis = joinShortcodes(emojiData, shortcodeSets);
const lookup = new Map();
const emoticonKeys = new Set();
const SHORTCODE_KEY = /^[\d+_a-z-]+$/;

const lookupKeysOf = (emoji) => {
  const emoticons = emoji.emoticon === undefined ? [] : [emoji.emoticon].flat();
  for (const emoticon of emoticons) emoticonKeys.add(emoticon);
  return [...(emoji.shortcodes ?? []), emoji.emoji, ...emoticons];
};
const registerEmoji = (emoji) => {
  for (const key of lookupKeysOf(emoji)) {
    if (!lookup.has(key)) lookup.set(key, emoji);
  }
};
for (const emoji of defaultEmojis) {
  for (const skin of emoji.skins ?? []) registerEmoji(skin);
  registerEmoji(emoji);
}

const twemojiFileName = (hexcode) => {
  const codePoints = hexcode
    .toLowerCase()
    .split("-")
    .map((codePoint) => codePoint.replace(/^0+(?=.)/, ""));
  return (
    codePoints.includes("200d")
      ? codePoints
      : codePoints.filter((codePoint) => codePoint !== "fe0f")
  ).join("-");
};

const byUtf8 = ([left], [right]) => Buffer.compare(Buffer.from(left), Buffer.from(right));
const rowOf = ([key, emoji]) => {
  const name = emoji.shortcodes?.[0] || emoji.emoji;
  return `    (${JSON.stringify(key)}, ${JSON.stringify(emoji.emoji)}, ${JSON.stringify(twemojiFileName(emoji.hexcode))}, ${JSON.stringify(name)}),`;
};
const rows = [...lookup.entries()]
  .filter(([key]) => SHORTCODE_KEY.test(key))
  .sort(byUtf8)
  .map(rowOf);
const emoticonRows = [...lookup.entries()]
  .filter(([key]) => emoticonKeys.has(key))
  .sort(byUtf8)
  .map(rowOf);
const unicodeRows = [...lookup.entries()]
  .filter(([key, emoji]) => key === emoji.emoji)
  .sort(byUtf8)
  .map(rowOf);

const orderedRows = defaultEmojis.map(
  (emoji) =>
    `    OrderedEmoji { unicode: ${JSON.stringify(emoji.emoji)}, hexcode: ${JSON.stringify(twemojiFileName(emoji.hexcode))}, shortcodes: &[${(emoji.shortcodes ?? []).map((shortcode) => JSON.stringify(shortcode)).join(", ")}] },`,
);

const source = `pub struct DefaultEmoji {
    pub unicode: &'static str,
    pub hexcode: &'static str,
    pub name: &'static str,
}

static SHORTCODES: [(&str, &str, &str, &str); ${rows.length}] = [
${rows.join("\n")}
];

static UNICODE: [(&str, &str, &str, &str); ${unicodeRows.length}] = [
${unicodeRows.join("\n")}
];

static EMOTICONS: [(&str, &str, &str, &str); ${emoticonRows.length}] = [
${emoticonRows.join("\n")}
];

fn lookup(table: &[(&'static str, &'static str, &'static str, &'static str)], key: &str) -> Option<DefaultEmoji> {
    let index = table
        .binary_search_by(|(entry, _, _, _)| (*entry).cmp(key))
        .ok()?;
    let (_, unicode, hexcode, name) = table[index];
    Some(DefaultEmoji {
        unicode,
        hexcode,
        name,
    })
}

pub fn emoji_for_shortcode(shortcode: &str) -> Option<DefaultEmoji> {
    lookup(&SHORTCODES, shortcode)
}

pub fn emoji_for_unicode(unicode: &str) -> Option<DefaultEmoji> {
    lookup(&UNICODE, unicode)
}

pub fn emoji_for_emoticon(emoticon: &str) -> Option<DefaultEmoji> {
    lookup(&EMOTICONS, emoticon)
}

pub fn emoticon_keys() -> impl Iterator<Item = &'static str> {
    EMOTICONS.iter().map(|(key, _, _, _)| *key)
}

pub struct OrderedEmoji {
    pub unicode: &'static str,
    pub hexcode: &'static str,
    pub shortcodes: &'static [&'static str],
}

static ORDERED: [OrderedEmoji; ${orderedRows.length}] = [
${orderedRows.join("\n")}
];

pub fn default_emojis_in_order() -> &'static [OrderedEmoji] {
    &ORDERED
}
`;

await writeFile(outputUrl, source);
console.log(
  `wrote ${rows.length} shortcodes, ${unicodeRows.length} unicode keys, ${emoticonRows.length} emoticons`,
);
