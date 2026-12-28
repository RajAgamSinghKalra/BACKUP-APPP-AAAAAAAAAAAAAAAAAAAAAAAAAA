import path from "node:path";

import { isWindows, repoRoot, runCommand } from "./lib/common.mjs";

if (!isWindows) {
  console.error("Bootstrap is currently supported only on Windows.");
  process.exit(1);
}

const scriptPath = path.join(repoRoot, "scripts", "bootstrap.ps1");
const switchNames = {
  "--verify-only": "-VerifyOnly",
  "--skip-android": "-SkipAndroid",
  "--skip-android-emulator": "-SkipAndroidEmulator",
};
const args = process.argv
  .slice(2)
  .filter((arg) => arg !== "--")
  .map((arg) => switchNames[arg] ?? arg);
runCommand("powershell.exe", [
  "-NoProfile",
  "-ExecutionPolicy",
  "Bypass",
  "-File",
  scriptPath,
  ...args,
]);
