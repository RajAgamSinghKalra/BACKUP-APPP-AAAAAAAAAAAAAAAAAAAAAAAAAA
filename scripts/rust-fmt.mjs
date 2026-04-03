import { runCommand } from "./lib/common.mjs";

runCommand("cargo", ["fmt", "--check", "--all"]);
