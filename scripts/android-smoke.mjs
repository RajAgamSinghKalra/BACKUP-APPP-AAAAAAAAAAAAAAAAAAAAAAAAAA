import {
  capture,
  androidDir,
  gradleWrapperCommand,
  hasFlag,
  runCommand,
} from "./lib/common.mjs";

const requireDevice = hasFlag("--require-device") || process.env.CI === "true";
const devicesOutput = capture("adb", ["devices"]);
const onlineDevices = (devicesOutput.stdout ?? "")
  .split(/\r?\n/)
  .filter((line) => /\tdevice$/.test(line));

if (onlineDevices.length === 0) {
  const message =
    "No Android device or emulator is connected for instrumentation smoke.";
  if (requireDevice) {
    throw new Error(message);
  }

  console.log(`WARN ${message} Skipping connectedDebugAndroidTest.`);
  process.exit(0);
}

runCommand(gradleWrapperCommand(), ["connectedDebugAndroidTest"], {
  cwd: androidDir,
});
