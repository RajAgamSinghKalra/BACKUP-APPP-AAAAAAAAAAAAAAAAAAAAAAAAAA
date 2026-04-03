import path from "node:path";

import { isWindows, repoRoot, runCommand } from "./lib/common.mjs";

if (!isWindows) {
  console.error("Bootstrap is currently supported only on Windows.");
  process.exit(1);
}

const scriptPath = path.join(repoRoot, "scripts", "bootstrap.ps1");
runCommand("powershell.exe", [
  "-NoProfile",
  "-ExecutionPolicy",
  "Bypass",
  "-File",
  scriptPath,
  ...process.argv.slice(2),
]);
