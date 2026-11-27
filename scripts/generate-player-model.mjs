import { mkdirSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const rustRoot = join(dirname(fileURLToPath(import.meta.url)), "..");
const repoRoot = join(rustRoot, "..");
const appRoot = join(repoRoot, "apps", "app");
const require = createRequire(join(appRoot, "package.json"));
const esbuild = require("esbuild");

const outputDirectory = join(rustRoot, "apps", "desktop", "assets", "player_model");
mkdirSync(outputDirectory, { recursive: true });

await esbuild.build({
  entryPoints: [join(rustRoot, "scripts", "player-model", "entry.ts")],
  outfile: join(outputDirectory, "player_model.js"),
  bundle: true,
  format: "iife",
  minify: true,
  target: "es2020",
  legalComments: "none",
  nodePaths: [join(appRoot, "node_modules"), join(repoRoot, "node_modules")],
  absWorkingDir: appRoot,
  logLevel: "warning",
});

console.log(`Wrote ${join(outputDirectory, "player_model.js")}`);
