# SPEC-005: SemVer Release Checker & SHA-256 Verified Auto-Updater

- **Component:** Verified Update Staging (`backend-rs/src/updater.rs`, `backend-rs/src/main.rs`, `frontend/src/components/InspectorPanel.tsx`)
- **Problem Statement:** When Star Citizen drops `4.10`/`4.11`/`5.0` patches and AETHER ships a new GitHub Release, pilots shouldn't have to manually hunt GitHub tags or blindly overwrite binaries without SHA-256 verification.

## 1. Security-First Design
1. **Strict Origin Allowlist (`is_allowed_update_url`):**
   - Production release metadata & download URLs must use `https://` and match exact GitHub hosts (`api.github.com`, `github.com`, `objects.githubusercontent.com`, `release-assets.githubusercontent.com`, `raw.githubusercontent.com`).
   - `http://127.0.0.1:` is permitted **only** inside unit tests (`allow_loopback_test == true`).
2. **SemVer Comparison (`parse_semver`, `is_newer_version`):** Strips leading `v` and prerelease suffixes cleanly, comparing `(major, minor, patch)` tuples so pre-release/older tags never trigger false downgrades.
3. **Constant-Time SHA-256 Enforcement (`stage_verified_update`):**
   - Downloads `.sha256` manifest (`expected_hex`) alongside `AETHER.exe` (bounded <= `100 MiB`) into `%LOCALAPPDATA%\AETHER\updates\` (`resolve_data_dir().join("updates")`).
   - Computes SHA-256 digest of streamed bytes, checks exact constant-time match (`subtle::ConstantTimeEq` / bytewise fold), and **immediately deletes** the staged `.exe` on mismatch or size truncation—never staging unverified executables.
4. **Safe Apply Helper:** Writes `staged_update.json` and a zero-interpolation `apply-update.cmd` handoff helper (requiring explicit user restart, never silently replacing a running `.exe` mid-flight).

## 2. API Contract
- **Config Key (`AetherConfig`):** `auto_update_check_enabled: bool` (default `true`).
- **Endpoints:**
  - `GET /api/updater/status` -> `{current_version, auto_update_check_enabled, last_checked_at, update_available, latest_version, release_url, exe_download_url, sha256_url, staged_ready, staged_exe_path, staged_sha256, detail}`
  - `POST /api/updater/check` -> queries GitHub Releases API (`/repos/KennyG1990/aether-sc-companion/releases/latest`)
  - `POST /api/updater/stage` -> rate-limited; downloads, verifies SHA-256, and stages update (`apply-update.cmd`)

## 3. Verification Requirements
1. Unit test (`test_v010_updater_semver_verified_stage_and_sha256_tamper_rejection`) spinning up a local mock HTTP server to verify: (a) SemVer detection `0.10.0 -> 0.10.1`, (b) valid SHA-256 staging writes verified binary + `staged_update.json`, and (c) corrupted binary triggers checksum mismatch failure and deletes the partial/tampered file from disk.
2. Live `:8786` API verification of `GET /api/updater/status` & `POST /api/updater/check`.
