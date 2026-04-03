import { copyFileSync, existsSync, rmSync } from "node:fs";
import path from "node:path";

import { artifactsDir, ensureDir, isWindows, repoRoot } from "./common.mjs";

export function stageWindowsArtifacts() {
  if (!isWindows) {
    throw new Error("Windows artifact staging is supported only on Windows.");
  }

  const stageDir = path.join(artifactsDir, "windows", "stage");
  rmSync(stageDir, { recursive: true, force: true });
  ensureDir(stageDir);

  const binaries = [
    {
      source: path.join(repoRoot, "target", "release", "backup-service.exe"),
      destination: path.join(stageDir, "backup-service.exe"),
    },
    {
      source: path.join(
        repoRoot,
        "target",
        "release",
        "backup_platform_desktop.exe",
      ),
      destination: path.join(stageDir, "backup_platform_desktop.exe"),
    },
  ];

  for (const binary of binaries) {
    if (!existsSync(binary.source)) {
      throw new Error(`Expected built binary at ${binary.source}`);
    }
    copyFileSync(binary.source, binary.destination);
  }

  return stageDir;
}
