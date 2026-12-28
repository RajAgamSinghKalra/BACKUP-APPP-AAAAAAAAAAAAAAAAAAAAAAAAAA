import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync } from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath, pathToFileURL } from "node:url";

const currentFile = fileURLToPath(import.meta.url);
const currentDir = path.dirname(currentFile);

export const repoRoot = path.resolve(currentDir, "..", "..");
export const artifactsDir = path.join(repoRoot, "artifacts");
export const isWindows = process.platform === "win32";
export const androidDir = path.join(repoRoot, "apps", "android");
export const desktopDir = path.join(repoRoot, "apps", "desktop");
export const desktopTauriDir = path.join(desktopDir, "src-tauri");
export const packagingDir = path.join(repoRoot, "packaging", "windows");
export const defaultTargets = ["rust", "desktop", "android", "windows-package"];
const supportedTargets = new Set(defaultTargets);

export function isEntryPoint(metaUrl) {
  const entry = process.argv[1];
  if (!entry) {
    return false;
  }

  return pathToFileURL(path.resolve(entry)).href === metaUrl;
}

export function ensureDir(directory) {
  if (!existsSync(directory)) {
    mkdirSync(directory, { recursive: true });
  }
}

export function logStep(message) {
  console.log(`\n==> ${message}`);
}

function readAndroidLocalPropertiesSdkRoot() {
  const localPropertiesPath = path.join(androidDir, "local.properties");
  if (!existsSync(localPropertiesPath)) {
    return null;
  }

  const contents = readFileSync(localPropertiesPath, "utf8");
  const match = contents.match(/^sdk\.dir=(.+)$/m);
  return match ? match[1].replace(/\\\\/g, "\\") : null;
}

function quoteForCmd(value) {
  const text = `${value}`;
  if (!text.length) {
    return '""';
  }

  if (!/[\s"&|<>^()]/.test(text)) {
    return text;
  }

  return `"${text.replace(/"/g, '\\"')}"`;
}

function normalizeCommand(command, args) {
  if (command === "pnpm" && process.env.npm_execpath) {
    return {
      command: process.execPath,
      args: [process.env.npm_execpath, ...args],
    };
  }

  if (isWindows && (command === "pnpm" || /\.(cmd|bat)$/i.test(command))) {
    return {
      command: "cmd.exe",
      args: ["/d", "/s", "/c", [command, ...args].map(quoteForCmd).join(" ")],
    };
  }

  return { command, args };
}

function withPrependedPath(env, directories) {
  const pathKey =
    Object.keys(env).find((key) => key.toLowerCase() === "path") ?? "Path";
  const separator = path.delimiter;
  const current = env[pathKey] ?? "";
  const entries = current
    .split(separator)
    .map((entry) => entry.trim())
    .filter(Boolean);

  for (const directory of directories.reverse()) {
    if (!directory) {
      continue;
    }

    const existsAlready = entries.some(
      (entry) => entry.toLowerCase() === directory.toLowerCase(),
    );
    if (!existsAlready) {
      entries.unshift(directory);
    }
  }

  return {
    ...env,
    [pathKey]: entries.join(separator),
  };
}

export function withToolchainPath(baseEnv = process.env) {
  const directories = [];
  const cargoBin = path.join(baseEnv.USERPROFILE ?? repoRoot, ".cargo", "bin");
  if (existsSync(cargoBin)) {
    directories.push(cargoBin);
  }

  if (baseEnv.JAVA_HOME) {
    const javaBin = path.join(baseEnv.JAVA_HOME, "bin");
    if (existsSync(javaBin)) {
      directories.push(javaBin);
    }
  }

  const sdkRoot =
    readAndroidLocalPropertiesSdkRoot() ||
    baseEnv.ANDROID_SDK_ROOT ||
    baseEnv.ANDROID_HOME;
  if (sdkRoot && existsSync(sdkRoot)) {
    for (const suffix of [
      "platform-tools",
      path.join("cmdline-tools", "latest", "bin"),
      "emulator",
    ]) {
      const candidate = path.join(sdkRoot, suffix);
      if (existsSync(candidate)) {
        directories.push(candidate);
      }
    }
  }

  return withPrependedPath(baseEnv, directories);
}

export function runCommand(command, args = [], options = {}) {
  const {
    cwd = repoRoot,
    env = withToolchainPath(process.env),
    stdio = "inherit",
    allowFailure = false,
  } = options;
  const normalized = normalizeCommand(command, args);

  const result = spawnSync(normalized.command, normalized.args, {
    cwd,
    env,
    stdio,
    shell: false,
    encoding: "utf8",
  });

  if (result.error) {
    throw result.error;
  }

  if (!allowFailure && result.status !== 0) {
    throw new Error(
      `${normalized.command} ${normalized.args.join(" ")} exited with code ${result.status}`,
    );
  }

  return result;
}

export function capture(command, args = [], options = {}) {
  return runCommand(command, args, {
    ...options,
    stdio: "pipe",
    allowFailure: true,
  });
}

export function commandExists(command) {
  const lookup = isWindows ? "where.exe" : "which";
  const result = capture(lookup, [command]);
  return result.status === 0;
}

export function parseVersion(text) {
  const match = `${text}`.match(/(\d+(?:\.\d+)+)/);
  return match ? match[1] : null;
}

export function compareVersions(left, right) {
  const leftParts = left.split(".").map(Number);
  const rightParts = right.split(".").map(Number);
  const length = Math.max(leftParts.length, rightParts.length);

  for (let index = 0; index < length; index += 1) {
    const leftValue = leftParts[index] ?? 0;
    const rightValue = rightParts[index] ?? 0;
    if (leftValue !== rightValue) {
      return leftValue > rightValue ? 1 : -1;
    }
  }

  return 0;
}

export function parseTargets(argv = process.argv.slice(2)) {
  const explicit = argv.find((argument) => argument.startsWith("--targets="));
  if (!explicit) {
    return new Set(defaultTargets);
  }

  const targets = new Set(
    explicit
      .replace("--targets=", "")
      .split(/[,\s]+/)
      .map((value) => value.trim())
      .filter(Boolean),
  );

  if (targets.size === 0) {
    throw new Error("--targets must include at least one supported target");
  }

  const unsupported = [...targets].filter(
    (target) => !supportedTargets.has(target),
  );
  if (unsupported.length > 0) {
    throw new Error(
      `Unsupported target${unsupported.length === 1 ? "" : "s"}: ${unsupported.join(", ")}. ` +
        `Choose from: ${defaultTargets.join(", ")}`,
    );
  }

  return targets;
}

export function hasFlag(flag, argv = process.argv.slice(2)) {
  return argv.includes(flag);
}

export function gradleWrapperCommand() {
  return isWindows ? "gradlew.bat" : "./gradlew";
}

export function androidSdkRootFromEnvironment() {
  return (
    process.env.ANDROID_SDK_ROOT ||
    process.env.ANDROID_HOME ||
    path.join(
      process.env.LOCALAPPDATA ?? process.env.USERPROFILE ?? repoRoot,
      "Android",
      "Sdk",
    )
  );
}
