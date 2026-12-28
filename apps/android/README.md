# Android Skeleton

This directory contains a self-contained Android app skeleton for the backup platform.

## What is included

- Kotlin + Jetpack Compose Android project structure
- `app` module with `com.backupdevice.android`
- repo-root protobuf generation wired into the Android Gradle build
- canonical proto-backed contract adapters for scope selection and idle policy
- basic navigation between backup scope selection and settings
- WorkManager scheduling scaffold; the worker currently reports failure because file discovery and transfer are not connected
- runtime permission helper skeleton
- DataStore-backed backup settings persistence
- scheduler hooks for one-shot backup work and boot recovery
- checked-in Gradle wrapper for repeatable local and CI builds
- minimal JVM and instrumentation smoke coverage for app startup and baseline config

## Local setup

Use the wrapper from this directory for all Android commands:

1. Install a JDK that is supported by the Android Gradle Plugin used here. JDK 17 is the safe baseline.
2. Install an Android SDK with platform 35 and the matching build tools.
3. Create `local.properties` in `apps/android` with `sdk.dir=...` if Android Studio has not already done that for you.
4. Run `./gradlew --version` or `gradlew.bat --version` from `apps/android` to confirm the wrapper is active.
5. Android protobuf generation reads canonical contracts from the repo root at `../../proto`.

## Common commands

- `./gradlew assembleDebug`
- `./gradlew testDebugUnitTest`
- `./gradlew connectedDebugAndroidTest`
- `./gradlew lintDebug`

Windows PowerShell users can replace `./gradlew` with `.\gradlew.bat`.

## Test coverage

- `app/src/test/.../BackupSettingsSmokeTest.kt` covers baseline configuration defaults and idle-policy parsing.
- `app/src/test/.../ContractAdaptersTest.kt` covers canonical scope-id parsing and permission metadata.
- `app/src/test/.../BackupSettingsPreferencesCodecTest.kt` covers canonical DataStore persistence plus legacy-name fallback.
- `app/src/test/.../BackupWorkerInputCodecTest.kt` covers WorkManager payload encoding and decoding with canonical scope ids.
- `app/src/androidTest/.../MainActivitySmokeTest.kt` launches the app, verifies the default scope-selection screen, and exercises navigation into settings.

The instrumentation smoke test requires a connected device or emulator.

## Structure

- `app/src/main/java/com/backupdevice/android`: app entrypoints and shared Android code
- `app/src/main/java/com/backupdevice/android/navigation`: top-level navigation
- `app/src/main/java/com/backupdevice/android/contracts`: thin adapters over generated proto contracts
- `app/src/main/java/com/backupdevice/android/data`: DataStore persistence plus canonical preferences codec
- `app/src/main/java/com/backupdevice/android/ui`: Compose app shell, screens, and theme
- `app/src/main/java/com/backupdevice/android/worker`: WorkManager integration skeleton
- `app/src/main/java/com/backupdevice/android/permissions`: permission planning helpers

## Next integration points

- connect the worker to the shared Rust core and transport protocol
- replace placeholder backup execution with index, packaging, and transport layers
- expand the current smoke tests into persistence, worker execution, and permission-flow coverage once Android CI/emulator coverage is available

The scheduled worker does not claim a successful backup. Until file discovery and
transport are implemented, it returns a failure with a diagnostic message so a
queued job cannot be mistaken for a completed copy.
