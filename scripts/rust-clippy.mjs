import { runCommand } from "./lib/common.mjs";

runCommand("cargo", [
  "clippy",
  "--workspace",
  "--all-targets",
  "--",
  "-D",
  "warnings",
]);
