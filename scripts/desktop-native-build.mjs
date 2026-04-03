import { desktopDir, runCommand } from "./lib/common.mjs";

runCommand("pnpm", ["desktop:build"]);
runCommand("cargo", ["build", "--release", "-p", "backup_platform_desktop"]);

const cargoBuild = process.argv.includes("--test");
if (cargoBuild) {
  runCommand("cargo", ["test", "--release", "-p", "backup_platform_desktop"]);
}
