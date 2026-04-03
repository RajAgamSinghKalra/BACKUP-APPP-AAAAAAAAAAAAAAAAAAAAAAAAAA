import path from "node:path";

import {
  artifactsDir,
  isWindows,
  repoRoot,
  runCommand,
} from "./lib/common.mjs";

if (!isWindows) {
  throw new Error("Windows MSI smoke tests are supported only on Windows.");
}

const defaultMsi = path.join(artifactsDir, "windows", "BackupDevice.msi");
const scriptPath = path.join(repoRoot, "scripts", "windows-msi-smoke.ps1");

runCommand("powershell.exe", [
  "-NoProfile",
  "-ExecutionPolicy",
  "Bypass",
  "-File",
  scriptPath,
  "-MsiPath",
  defaultMsi,
]);
