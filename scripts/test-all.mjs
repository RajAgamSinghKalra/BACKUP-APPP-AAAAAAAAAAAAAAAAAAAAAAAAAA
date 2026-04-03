import { existsSync } from "node:fs";
import path from "node:path";

import { artifactsDir, parseTargets, runCommand } from "./lib/common.mjs";

const targets = parseTargets();

runCommand("pnpm", ["proto:lint"]);
runCommand("pnpm", ["proto:breaking"]);

if (targets.has("rust")) {
  runCommand("pnpm", ["rust:test"]);
  runCommand("pnpm", ["service:smoke"]);
}

if (targets.has("desktop")) {
  runCommand("pnpm", ["desktop:typecheck"]);
  runCommand("pnpm", ["desktop:native:smoke"]);
}

if (targets.has("android")) {
  runCommand("pnpm", ["android:test"]);
  runCommand("pnpm", ["android:smoke"]);
}

if (targets.has("windows-package")) {
  const msiPath = path.join(artifactsDir, "windows", "BackupDevice.msi");
  if (!existsSync(msiPath)) {
    runCommand("pnpm", ["package:windows"]);
  }
  runCommand("pnpm", ["windows:smoke"]);
}
