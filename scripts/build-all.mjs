import { parseTargets, runCommand } from "./lib/common.mjs";

const targets = parseTargets();
const includesRust = targets.has("rust");

runCommand("pnpm", ["proto:generate"]);

if (includesRust) {
  runCommand("cargo", ["build", "--workspace", "--release"]);
}

if (targets.has("desktop")) {
  runCommand("pnpm", ["desktop:build"]);
  if (!includesRust) {
    runCommand("pnpm", ["desktop:native:build"]);
  }
}

if (targets.has("android")) {
  runCommand("pnpm", ["android:build"]);
}

if (targets.has("windows-package")) {
  const args = ["package:windows"];
  if (includesRust && targets.has("desktop")) {
    args.push("--", "--skip-build");
  }
  runCommand("pnpm", args);
}
