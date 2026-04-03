import path from "node:path";

import { isWindows, repoRoot, runCommand } from "./lib/common.mjs";

const binaryName = isWindows ? "backup-service.exe" : "backup-service";
const binaryPath = path.join(repoRoot, "target", "release", binaryName);

runCommand(binaryPath, ["smoke"]);
