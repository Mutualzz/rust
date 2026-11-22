import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const rustRoot = join(dirname(fileURLToPath(import.meta.url)), "..");
const packagesRoot = join(rustRoot, "..", "packages");
const outputPath = join(rustRoot, "crates", "client", "src", "permission_groups.rs");

const i18n = await import(pathToFileURL(join(packagesRoot, "i18n", "dist", "index.mjs")).href);
const bitfield = await import(pathToFileURL(join(packagesRoot, "bitfield", "dist", "index.mjs")).href);
const spaceStrings = JSON.parse(
  readFileSync(join(packagesRoot, "i18n", "src", "locales", "en", "space.json"), "utf8")
);

const translate = (key) => {
  const value = key.split(".").reduce((node, part) => node?.[part], spaceStrings);
  if (typeof value !== "string") throw new Error(`missing space string ${key}`);
  return value;
};

const quote = (value) => JSON.stringify(value);

const renderGroups = (name, groups) => {
  const body = groups
    .map((group) => {
      const channelTypes = (group.channelTypes ?? []).map(quote).join(", ");
      const items = group.items
        .map((item) => {
          const bit = bitfield.permissionFlags[item.flag];
          if (bit === undefined) throw new Error(`unknown permission flag ${item.flag}`);
          return `            PermissionItem {
                flag: ${quote(item.flag)},
                bit: ${bit.toString()},
                label: ${quote(translate(item.labelKey))},
                description: ${quote(translate(item.descriptionKey))},
            },`;
        })
        .join("\n");
      return `    PermissionGroup {
        id: ${quote(group.id)},
        title: ${quote(translate(group.titleKey))},
        channel_types: &[${channelTypes}],
        items: &[
${items}
        ],
    },`;
    })
    .join("\n");
  return `pub const ${name}: &[PermissionGroup] = &[\n${body}\n];\n`;
};

const output = `pub struct PermissionItem {
    pub flag: &'static str,
    pub bit: u64,
    pub label: &'static str,
    pub description: &'static str,
}

pub struct PermissionGroup {
    pub id: &'static str,
    pub title: &'static str,
    pub channel_types: &'static [&'static str],
    pub items: &'static [PermissionItem],
}

${renderGroups("SPACE_PERMISSION_GROUPS", i18n.spacePermissionGroups)}
${renderGroups("CHANNEL_PERMISSION_GROUPS", i18n.channelPermissionGroups)}`;

writeFileSync(outputPath, output);
console.log(`wrote ${outputPath}`);
