import { androidDir, gradleWrapperCommand, runCommand } from "./lib/common.mjs";

runCommand(gradleWrapperCommand(), ["assembleDebug"], { cwd: androidDir });
