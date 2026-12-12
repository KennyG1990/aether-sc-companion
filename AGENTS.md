<!-- universal-workflow:pointer:start -->
**Agent entry point** · Load [WORKFLOW.md](WORKFLOW.md) and the project adapter before work. The approved universal procedure supersedes older embedded summaries. Preserve local safety and release controls.
<!-- universal-workflow:pointer:end -->

# AETHER Project Rules (`aether-sc-companion`)

Applies to all work inside AETHER (`backend-rs/` Rust/Axum + `wry`/`tao` desktop app, `frontend/` React/Three.js HUD, legacy `backend/` Python parity suite, `build-exe.ps1` -> `dist\AETHER.exe`).

Treat GitHub (`KennyG1990/aether-sc-companion`) and repository docs as the authoritative source of truth—never your own memory, unverified assumptions, or prior summaries.

## 1. Durable Record & Source-of-Truth Hierarchy (GitHub-First Directive — Adopted `2026-11-28 16:12 America/Toronto`)
- **Authoritative Engineering Tracker (Read/Write):** GitHub repository `KennyG1990/aether-sc-companion` — live task state & checkpoints on owning Issue #1 (`https://github.com/KennyG1990/aether-sc-companion/issues/1`, via `gh` CLI; keep strictly public-safe), durable specifications, ADRs, and lessons in repository docs (`docs/PROJECT_ADAPTER_AND_LEDGER.md`, `docs/ARCHITECTURE.md`, `docs/STAR_CITIZEN_AND_AETHER_API.md`).
- **Notion Legacy View (Read-Only Fallback):** `AETHER — Project Hub and North Star` may still hold unmigrated historical context — read it when needed and link from GitHub Issue #1 until migrated, but **do not** duplicate routine engineering updates to Notion (handled by the separate documentation/migration agent). Leave bulk Notion transfers, restructuring, and archiving to the migration agent.
- **Tie-Breaker Order:** `Live Codebase, Git State & Runtime Telemetry` (`<StarCitizen>\LIVE\Game.log`, API responses, deterministic tests, `1280×800` screenshots) > `Repository Docs (docs/PROJECT_ADAPTER_AND_LEDGER.md)` > `GitHub Issue #1` > `Notion (read-only legacy view)`. If Notion or docs disagree with verified code/runtime behavior, live code/runtime wins—flag the drift and update repository docs + GitHub Issue #1.

## 2. Operating Protocol & Rules That Always Apply
Activate and follow `.agents/skills/aether-closed-loop/SKILL.md` (`0. REHYDRATE -> 9. PRESERVE KNOWLEDGE`) on every task:
- **Exact Status Words (Only Use These):**
  - `VERIFIED` (every required proof passed, including real-environment proof)
  - `PARTIAL` (built or deployed, with a named missing proof/witness)
  - `FAILED` (the outcome did not happen; evidence kept)
  - `BLOCKED` (a named dependency stops the next step)
  - `SPECIFIED` (design only)
- **Lifecycle Distinction & Timezone:** Preserve the explicit distinction between **Implemented**, **Tested**, **Deployed**, and **Verified** in GitHub checkpoints, and record adoption/checkpoint timestamps in `America/Toronto`.
- **Observed vs. Inferred:** Separate what you observed from what you infer (`[HYPOTHESIS]`). Never claim something works that you have not seen work. Never weaken, skip, or rewrite checks just to make them pass.
- **Ask Only at Real Decision Points:** An unresolved design choice, a destructive or irreversible action, spending money, credentials, or anything outside the agreed scope.
- **Two-Strike Root-Cause Rule:** When stuck after two failed attempts at the same problem, stop and research the root cause before trying again.
- **Keep Record Self-Sufficient:** Maintain GitHub Issue #1 and `docs/PROJECT_ADAPTER_AND_LEDGER.md` current enough (objective, status, owner/next actor, branch & commit, verification, blockers, next concrete action) that a fresh agent could resume from them alone.

## 3. Session Command Triggers & End of Session
- **`rehydrate`**: Run Step `0. REHYDRATE` from GitHub Issue #1 (`gh issue view 1 --repo KennyG1990/aether-sc-companion`) + Git + `docs/PROJECT_ADAPTER_AND_LEDGER.md` (and Notion read-only if unmigrated history is needed), verify live files/builds/environments before acting, and state in **2–3 lines** what you found and what you will do next.
- **`sit rep`**: Status in a few lines—done, in progress, blocked, next.
- **`snapshot`**: Write a public-safe checkpoint to GitHub Issue #1 (`gh issue comment 1 --repo KennyG1990/aether-sc-companion`) and `docs/PROJECT_ADAPTER_AND_LEDGER.md`, run the secret & public-repo privacy scan, commit cleanly, and push strictly to `dev` (`main` stays approval-gated).
- **`confirm protocol`**: Restate this protocol in your own words and confirm you are following it.
- **`END OF SESSION`**: Before stopping, take a `snapshot` on GitHub Issue #1 + `docs/PROJECT_ADAPTER_AND_LEDGER.md`, run the secret & privacy scan, push strictly to `dev`, and leave the environment clean (`LISTEN_8786=0`, scratch dirs removed, user `:8785` and settings intact).

## 4. Non-Negotiable AETHER Invariants
- **100% EAC Safe:** Zero `OpenProcess`, `ReadProcessMemory`, or DLL injection against `StarCitizen.exe`. Only read-only `Game.log`, `actionmaps.xml`, process snapshot detection, and foreground-gated opt-in inputs.
- **Security & Privacy:** Secrets encrypted with Windows DPAPI; strict localhost CORS/CSRF; loopback-only `player2_base_url` / `grpc_target`; never modify user's live port `:8785` or `backend/data/aether_settings.json` during QA (use isolated `AETHER_DATA_DIR` on a test port such as `:8786` and clean up afterward).
- **Public-Repo Privacy Gate:** `KennyG1990/aether-sc-companion` is public. Before any commit, push, or GitHub comment, verify zero real credentials, personal player handles, `C:\Users\<user>` host paths, local settings hashes, or private Notion workspace UUIDs leak into tracked files or issues.
- **Zero Synthetic Ship Defaults:** Never assume a default ship when none is set (`ship_name: ""`); enforce exact internal hardpoint slots (`=S# EXACT`).
- **Git Guardrail:** Commit (after secret & privacy scan) and push strictly to `dev`. Never push `main`, force-push, rewrite history, or publish a release without explicit approval.
- **UI Philosophy:** Less is more—clean, non-overlapping holographic HUD; always verify UI changes in `1280×800` Chromium screenshots (`0px` overlap).
