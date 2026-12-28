import path from "node:path";

import {
  defaultTargets,
  hasFlag,
  parseTargets,
  repoRoot,
  runCommand,
} from "./lib/common.mjs";

const targets = parseTargets();
const targetSummary = [...targets].join(", ");
const targetArg = `--targets=${[...targets].join(",")}`;

function runNodeScript(script, args = []) {
  runCommand("node", [path.join(repoRoot, "scripts", script), ...args]);
}

console.log(
  `Running canonical validation for targets: ${targetSummary || defaultTargets.join(", ")}`,
);
runNodeScript("doctor.mjs", [targetArg]);
runCommand("pnpm", ["proto:lint"]);
runCommand("pnpm", ["proto:generate"]);
runCommand("pnpm", ["proto:breaking"]);
runCommand("pnpm", ["format"]);

if (targets.has("rust")) {
  runCommand("pnpm", ["rust:fmt"]);
  runCommand("pnpm", ["rust:clippy"]);
  runCommand("pnpm", ["rust:test"]);
}

if (targets.has("desktop")) {
  runCommand("pnpm", ["desktop:typecheck"]);
  runCommand("pnpm", ["desktop:build"]);
  runCommand("pnpm", ["desktop:native:build"]);
  runCommand("pnpm", ["desktop:native:smoke"]);
}

if (targets.has("android")) {
  runCommand("pnpm", ["android:test"]);
  runCommand("pnpm", ["android:build"]);
  if (!hasFlag("--skip-android-instrumentation")) {
    runCommand("pnpm", ["android:smoke"]);
  }
}

if (targets.has("windows-package")) {
  const packageArgs = ["package:windows"];
  if (targets.has("rust") && targets.has("desktop")) {
    runCommand("cargo", [
      "build",
      "--release",
      "-p",
      "backup-service",
      "--locked",
    ]);
    packageArgs.push("--", "--skip-build");
  }
  runCommand("pnpm", packageArgs);
  runCommand("pnpm", ["windows:smoke"]);
}
