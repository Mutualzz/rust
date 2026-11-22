import { readFile, mkdir, writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import { fileURLToPath } from "node:url";

const appPackageUrl = new URL("../../apps/app/package.json", import.meta.url);
const outputDirectoryUrl = new URL("../apps/desktop/src/utils/emojis/", import.meta.url);
const outputUrl = new URL("emoji_picker_data.rs", outputDirectoryUrl);
const requireFromApp = createRequire(fileURLToPath(appPackageUrl));

const emojiData = JSON.parse(
  await readFile(requireFromApp.resolve("emoji-datasource-twitter/emoji.json"), "utf8"),
);

const CATEGORY_ORDER = [
  "Smileys & Emotion",
  "People & Body",
  "Animals & Nature",
  "Food & Drink",
  "Travel & Places",
  "Activities",
  "Objects",
  "Symbols",
  "Flags",
];

const raw = emojiData
  .filter((emoji) => emoji.has_img_twitter && emoji.category !== "Component")
  .sort((left, right) => left.sort_order - right.sort_order);

const rustString = (value) => JSON.stringify(String(value));

const emojiLiteral = (emoji) => {
  const variations = Object.entries(emoji.skin_variations ?? {})
    .map(
      ([tone, variation]) =>
        `SkinVariation { tone: ${rustString(tone)}, sheet_x: ${variation.sheet_x}, sheet_y: ${variation.sheet_y}, unified: ${rustString(variation.unified)} }`,
    )
    .join(", ");
  return `        PickerEmoji { unified: ${rustString(emoji.unified)}, name: ${rustString(emoji.name.toLowerCase())}, short_name: ${rustString(emoji.short_name)}, sheet_x: ${emoji.sheet_x}, sheet_y: ${emoji.sheet_y}, skin_variations: &[${variations}] },`;
};

const categories = CATEGORY_ORDER.map((category) => ({
  category,
  emojis: raw.filter((emoji) => emoji.category === category),
})).filter(({ emojis }) => emojis.length > 0);

const source = `pub struct SkinVariation {
    pub tone: &'static str,
    pub sheet_x: u16,
    pub sheet_y: u16,
    pub unified: &'static str,
}

pub struct PickerEmoji {
    pub unified: &'static str,
    pub name: &'static str,
    pub short_name: &'static str,
    pub sheet_x: u16,
    pub sheet_y: u16,
    pub skin_variations: &'static [SkinVariation],
}

pub struct PickerCategory {
    pub id: &'static str,
    pub emojis: &'static [PickerEmoji],
}

pub static PICKER_CATEGORIES: [PickerCategory; ${categories.length}] = [
${categories
  .map(
    ({ category, emojis }) => `    PickerCategory {
        id: ${rustString(category)},
        emojis: &[
${emojis.map(emojiLiteral).join("\n")}
        ],
    },`,
  )
  .join("\n")}
];
`;

await mkdir(outputDirectoryUrl, { recursive: true });
await writeFile(outputUrl, source);
console.log(`wrote ${categories.length} categories, ${raw.length} emojis`);
