import { rmSync } from "node:fs";
import path from "node:path";

import {
  artifactsDir,
  ensureDir,
  hasFlag,
  isWindows,
  packagingDir,
  repoRoot,
  runCommand,
} from "./lib/common.mjs";
import { stageWindowsArtifacts } from "./lib/windows-stage.mjs";

if (!isWindows) {
  throw new Error("Windows packaging is supported only on Windows.");
}

const skipBuild = hasFlag("--skip-build");

if (!skipBuild) {
  runCommand("cargo", ["build", "--release", "-p", "backup-service"]);
  runCommand("pnpm", ["desktop:build"]);
  runCommand("cargo", ["build", "--release", "-p", "backup_platform_desktop"]);
}

runCommand("dotnet", ["tool", "restore"], { cwd: repoRoot });

const stageDir = stageWindowsArtifacts();
const outputDir = path.join(artifactsDir, "windows");
ensureDir(outputDir);

const outputPath = path.join(outputDir, "BackupDevice.msi");
rmSync(outputPath, { force: true });

runCommand(
  "dotnet",
  [
    "tool",
    "run",
    "wix",
    "--",
    "build",
    "-arch",
    "x64",
    path.join(packagingDir, "BackupDevice.wxs"),
    "-define",
    `StageDir=${stageDir}`,
    "-out",
    outputPath,
  ],
  {
    cwd: repoRoot,
  },
);

console.log(`Created ${outputPath}`);
