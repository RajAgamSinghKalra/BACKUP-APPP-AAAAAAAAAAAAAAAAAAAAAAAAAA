import path from "node:path";

import { isWindows, repoRoot, runCommand } from "./lib/common.mjs";

const binaryName = isWindows
  ? "backup_platform_desktop.exe"
  : "backup_platform_desktop";
const binaryPath = path.join(repoRoot, "target", "release", binaryName);

runCommand(binaryPath, ["--smoke-test"]);
