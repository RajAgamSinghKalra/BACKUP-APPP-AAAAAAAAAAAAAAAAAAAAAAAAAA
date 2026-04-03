import { readFileSync, existsSync } from "node:fs";
import path from "node:path";
import process from "node:process";

import {
  androidDir,
  androidSdkRootFromEnvironment,
  capture,
  commandExists,
  compareVersions,
  defaultTargets,
  gradleWrapperCommand,
  isEntryPoint,
  isWindows,
  parseTargets,
  parseVersion,
  repoRoot,
} from "./lib/common.mjs";

function readLocalPropertiesSdkRoot() {
  const localPropertiesPath = path.join(androidDir, "local.properties");
  if (!existsSync(localPropertiesPath)) {
    return null;
  }

  const contents = readFileSync(localPropertiesPath, "utf8");
  const match = contents.match(/^sdk\.dir=(.+)$/m);
  return match ? match[1].replace(/\\\\/g, "\\") : null;
}

function addCheck(checks, id, label, status, details, required = true) {
  checks.push({ id, label, status, details, required });
}

function detectVisualStudioBuildTools() {
  if (!isWindows) {
    return { status: "warn", details: "Not checked on non-Windows host." };
  }

  const vswherePath = path.join(
    process.env["ProgramFiles(x86)"] ?? "",
    "Microsoft Visual Studio",
    "Installer",
    "vswhere.exe",
  );

  if (!existsSync(vswherePath)) {
    return { status: "error", details: "vswhere.exe not found." };
  }

  const result = capture(vswherePath, [
    "-latest",
    "-products",
    "*",
    "-requires",
    "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
    "-property",
    "installationPath",
  ]);

  const installationPath = result.stdout?.trim();
  if (result.status === 0 && installationPath) {
    return { status: "ok", details: installationPath };
  }

  return {
    status: "error",
    details: "Microsoft C++ Build Tools were not detected.",
  };
}

function detectWebView2() {
  if (!isWindows) {
    return { status: "warn", details: "Not checked on non-Windows host." };
  }

  const runtimeRoot = path.join(
    process.env["ProgramFiles(x86)"] ?? "",
    "Microsoft",
    "EdgeWebView",
    "Application",
  );

  if (!existsSync(runtimeRoot)) {
    return {
      status: "error",
      details: "Microsoft Edge WebView2 Runtime not found.",
    };
  }

  const result = capture("powershell.exe", [
    "-NoProfile",
    "-Command",
    `Get-ChildItem '${runtimeRoot}' | Where-Object { $_.PSIsContainer -and $_.Name -match '^\\d' } | Sort-Object Name -Descending | Select-Object -First 1 -ExpandProperty Name`,
  ]);

  const version = result.stdout?.trim();
  return version
    ? { status: "ok", details: `Runtime ${version}` }
    : { status: "ok", details: runtimeRoot };
}

function detectWixManifest() {
  const result = capture("dotnet", ["tool", "list", "--local"], {
    cwd: repoRoot,
  });
  const output = `${result.stdout ?? ""}${result.stderr ?? ""}`;

  if (result.status === 0 && output.includes("wix")) {
    return {
      status: "ok",
      details: "Local dotnet tool manifest includes wix 6.x.",
    };
  }

  return {
    status: "error",
    details: "Local WiX dotnet tool is not restored. Run bootstrap.",
  };
}

export function collectDoctorReport() {
  const checks = [];
  const targets = parseTargets();
  const needsRust =
    targets.has("rust") ||
    targets.has("desktop") ||
    targets.has("windows-package");
  const needsAndroid = targets.has("android");
  const needsWindowsPackaging = targets.has("windows-package");
  const needsDesktop = targets.has("desktop") || targets.has("windows-package");
  const nodeVersion = parseVersion(process.version);
  const pnpmVersion = parseVersion(capture("pnpm", ["--version"]).stdout ?? "");
  const javaOutput = `${capture("java", ["-version"]).stderr ?? ""}${capture("java", ["-version"]).stdout ?? ""}`;
  const javaVersion = parseVersion(javaOutput);
  const sdkRoot =
    readLocalPropertiesSdkRoot() || androidSdkRootFromEnvironment();
  const sdkManagerPath = path.join(
    sdkRoot,
    "cmdline-tools",
    "latest",
    "bin",
    isWindows ? "sdkmanager.bat" : "sdkmanager",
  );
  const wrapperName = gradleWrapperCommand();
  const wrapperPath = path.join(androidDir, wrapperName);

  if (commandExists("git")) {
    addCheck(checks, "git", "Git", "ok", "Detected.");
  } else {
    addCheck(
      checks,
      "git",
      "Git",
      "error",
      "git is not installed or not on PATH.",
    );
  }

  if (
    nodeVersion &&
    compareVersions(nodeVersion, "24.0.0") >= 0 &&
    compareVersions(nodeVersion, "25.0.0") < 0
  ) {
    addCheck(checks, "node", "Node.js", "ok", `Detected ${nodeVersion}.`);
  } else {
    addCheck(
      checks,
      "node",
      "Node.js",
      "error",
      `Expected Node 24.x, got ${nodeVersion ?? "missing"}.`,
    );
  }

  if (pnpmVersion === "9.15.9") {
    addCheck(checks, "pnpm", "pnpm", "ok", `Detected ${pnpmVersion}.`);
  } else {
    addCheck(
      checks,
      "pnpm",
      "pnpm",
      "error",
      `Expected pnpm 9.15.9, got ${pnpmVersion ?? "missing"}.`,
    );
  }

  if (needsAndroid) {
    if (javaVersion && compareVersions(javaVersion, "21.0.0") >= 0) {
      addCheck(
        checks,
        "java",
        "Java",
        "ok",
        `Detected ${javaVersion}. JAVA_HOME=${process.env.JAVA_HOME ?? "unset"}`,
      );
    } else {
      addCheck(
        checks,
        "java",
        "Java",
        "error",
        `Expected Java 21+, got ${javaVersion ?? "missing"}.`,
      );
    }
  }

  if (needsWindowsPackaging) {
    addCheck(
      checks,
      "dotnet",
      ".NET SDK",
      commandExists("dotnet") ? "ok" : "error",
      commandExists("dotnet")
        ? "Detected."
        : "dotnet SDK 8+ is required for WiX local tools.",
    );
  }

  if (needsRust) {
    addCheck(
      checks,
      "cargo",
      "Cargo",
      commandExists("cargo") ? "ok" : "error",
      commandExists("cargo")
        ? (capture("cargo", ["--version"]).stdout ?? "").trim()
        : "cargo is missing.",
    );

    addCheck(
      checks,
      "rustup",
      "Rustup",
      commandExists("rustup") ? "ok" : "error",
      commandExists("rustup")
        ? (capture("rustup", ["--version"]).stdout ?? "").trim()
        : "rustup is missing.",
    );

    addCheck(
      checks,
      "rustfmt",
      "rustfmt",
      commandExists("rustfmt") ? "ok" : "error",
      commandExists("rustfmt")
        ? "Detected."
        : "Install rustfmt through rustup component add rustfmt.",
    );

    addCheck(
      checks,
      "clippy",
      "clippy",
      commandExists("cargo-clippy") || commandExists("clippy-driver")
        ? "ok"
        : "error",
      commandExists("cargo-clippy") || commandExists("clippy-driver")
        ? "Detected."
        : "Install clippy through rustup component add clippy.",
    );
  }

  if (needsDesktop) {
    const buildTools = detectVisualStudioBuildTools();
    addCheck(
      checks,
      "vs-build-tools",
      "Visual Studio Build Tools",
      buildTools.status,
      buildTools.details,
    );

    const webView = detectWebView2();
    addCheck(
      checks,
      "webview2",
      "WebView2 Runtime",
      webView.status,
      webView.details,
    );
  }

  if (needsAndroid) {
    addCheck(
      checks,
      "android-sdk-root",
      "Android SDK root",
      existsSync(sdkRoot) ? "ok" : "error",
      existsSync(sdkRoot) ? sdkRoot : `Android SDK root missing at ${sdkRoot}.`,
    );

    addCheck(
      checks,
      "adb",
      "Android Debug Bridge",
      commandExists("adb") ? "ok" : "warn",
      commandExists("adb")
        ? (capture("adb", ["version"]).stdout ?? "").split("\n")[0].trim()
        : "adb not detected on PATH.",
      false,
    );

    addCheck(
      checks,
      "sdkmanager",
      "Android cmdline-tools",
      existsSync(sdkManagerPath) ? "ok" : "error",
      existsSync(sdkManagerPath)
        ? sdkManagerPath
        : "sdkmanager not found under cmdline-tools/latest/bin.",
    );

    addCheck(
      checks,
      "gradle-wrapper",
      "Android Gradle wrapper",
      existsSync(wrapperPath) ? "ok" : "error",
      existsSync(wrapperPath)
        ? wrapperPath
        : `Missing ${wrapperName} in apps/android.`,
    );
  }

  if (needsWindowsPackaging) {
    const wix = detectWixManifest();
    addCheck(checks, "wix", "WiX local tool", wix.status, wix.details);
  }

  return {
    generatedAt: new Date().toISOString(),
    platform: process.platform,
    targets: [...targets],
    checks,
  };
}

export function printDoctorReport(report, asJson = false) {
  if (asJson) {
    console.log(JSON.stringify(report, null, 2));
    return;
  }

  console.log(`Backup Device doctor report (${report.generatedAt})`);
  console.log(`Targets: ${(report.targets ?? defaultTargets).join(", ")}`);
  for (const check of report.checks) {
    const marker =
      check.status === "ok"
        ? "OK  "
        : check.status === "warn"
          ? "WARN"
          : "ERR ";
    console.log(`${marker} ${check.label.padEnd(28)} ${check.details}`);
  }
}

function exitCodeForReport(report) {
  return report.checks.some(
    (check) => check.required && check.status === "error",
  )
    ? 1
    : 0;
}

if (isEntryPoint(import.meta.url)) {
  const asJson = process.argv.includes("--json");
  const report = collectDoctorReport();
  printDoctorReport(report, asJson);
  process.exit(exitCodeForReport(report));
}
