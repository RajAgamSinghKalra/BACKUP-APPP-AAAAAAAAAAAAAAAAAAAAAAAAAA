import { androidDir, gradleWrapperCommand, runCommand } from "./lib/common.mjs";

runCommand(gradleWrapperCommand(), ["lintDebug", "testDebugUnitTest"], {
  cwd: androidDir,
});
