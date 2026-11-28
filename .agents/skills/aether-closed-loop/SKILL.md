---
name: aether-closed-loop
description: >-
  Runs AETHER's 0-9 Operating Protocol (0 Rehydrate -> 9 Preserve Knowledge),
  strict Status Words (VERIFIED/PARTIAL/FAILED/BLOCKED/SPECIFIED), command triggers
  (rehydrate, sit rep, snapshot, confirm protocol), and End-of-Session clean snapshot
  loop across GitHub Issue #1 (`KennyG1990/aether-sc-companion`), Git `dev`, local
  ledger docs, Notion read-only legacy fallback, and isolated QA gates. Use at
  session start or on any AETHER research, code, prompt, build, or UI task.
---

# AETHER Closed-Loop Operating Protocol (`0 -> 9`)

Treat GitHub (`KennyG1990/aether-sc-companion`, owning Issue #1) and repository documentation (`docs/PROJECT_ADAPTER_AND_LEDGER.md`, `docs/ARCHITECTURE.md`, `docs/STAR_CITIZEN_AND_AETHER_API.md`) as the authoritative engineering source of truth rather than memory or assumptions. Notion (`AETHER — Project Hub and North Star`) is **read-only fallback** for unmigrated historical context — do **not** duplicate routine updates to Notion (handled by the separate migration agent). Tie-breaker on conflicts: **Live Codebase / Git State / Runtime Telemetry > `docs/PROJECT_ADAPTER_AND_LEDGER.md` > GitHub Issue #1 > Notion (read-only legacy view)**.

## Always-Active Rules & Status Words
- **Status Words (Use Exactly):** `VERIFIED` · `PARTIAL` · `FAILED` · `BLOCKED` · `SPECIFIED`.
- **Lifecycle Distinction & Timezone:** Always separate **Implemented**, **Tested**, **Deployed**, and **Verified** in checkpoints, and timestamp updates in `America/Toronto`.
- **Observed vs. Inferred:** Separate observed facts from inference (`[HYPOTHESIS]`). Never claim unverified behavior works.
- **Two-Strike Rule:** Stuck after two failed attempts at the same problem? Stop and research root cause before trying a third time.
- **Ask Only at Real Decision Points:** Unresolved design choices, destructive/irreversible actions, spending money, credentials, or out-of-scope requests.
- **Public-Repo Privacy Gate:** `KennyG1990/aether-sc-companion` is public. Never commit, push, or post real secrets, personal player handles, `C:\Users\<user>` paths, local settings hashes, or private Notion UUIDs.

## Session Commands & End of Session
- **`rehydrate`**: Execute Step `0. REHYDRATE` completely and state in **2–3 lines** what you found and what you will do next.
- **`sit rep`**: Report done, in progress, blocked, and next action in a few lines.
- **`confirm protocol`**: Restate the `0–9` protocol, Status Words, and AETHER invariants in your own words and confirm adherence.
- **`snapshot`**: Persist current state (public-safe Status Word, `Implemented/Tested/Deployed/Verified` status, evidence, `America/Toronto` timestamp, open items, next action) to `docs/PROJECT_ADAPTER_AND_LEDGER.md` and GitHub Issue #1 (`gh issue comment 1 --repo KennyG1990/aether-sc-companion`), scan for secrets & privacy leaks, commit cleanly, and push strictly to `dev` (never `main`).
- **`END OF SESSION`**: Take a final `snapshot` to GitHub Issue #1 + `docs/PROJECT_ADAPTER_AND_LEDGER.md`, run the secret & privacy scan, push strictly to `dev`, and leave ports/scratch state clean (`LISTEN_8786=0`, scratch `AETHER_DATA_DIR` removed, user `:8785` and `backend/data/aether_settings.json` untouched).

---

## Stage Pipeline (`0 -> 9`)

### 0. REHYDRATE (Start of Every Session)
1. Read owning GitHub Issue #1 (`gh issue view 1 --repo KennyG1990/aether-sc-companion --comments`) and `docs/PROJECT_ADAPTER_AND_LEDGER.md`; consult Notion (`AETHER — Project Hub and North Star`) read-only only if unmigrated legacy history/ADRs are needed and link from Issue #1 until migrated.
2. Read repository state: current branch (`git branch --show-current`), `git status --short`, recent commits (`git log -n 5 --oneline`).
3. Rebuild your picture of: goal, what is implemented/tested/deployed/verified, what is in progress, what is blocked, and ownership. Flag any drift explicitly.
4. Verify files, builds, active listeners (`:8785` / `:8786`), and environments before editing.
5. State in **2–3 lines** what you found and what you will do next.

### 1. RESEARCH
- Learn the problem before solving it: Star Citizen domain mechanics (`<StarCitizen>\LIVE\Game.log`, `actionmaps.xml`, SC Wiki / UEX schemas), comparable tools, and platform limits (`backend-rs/` Axum/`wry`/`tao`, `frontend/` Three.js, Player2/OpenRouter APIs).
- Prefer primary sources (official docs, actual code/platform files, measured runtime behavior) over memory or guesswork. Record what you learned and exact provenance.

### 2. DEFINE INTENT
- Write down **who, what, when, where, why**: target pilot workflow, desired experience, end state, and **who consumes the result**.
- Critically challenge weak logic immediately. If you cannot state cleanly what "done" looks like, ask before building.

### 3. RECONCILE
- Before designing anything new, map what already exists across Rust (`backend-rs/`), UI (`frontend/`), Python (`backend/`), SQLite schemas, settings, prior ADRs, and earlier attempts.
- Search by **behavior and data flow**, not only by names. Decide whether to **reuse, repair, extend, or connect** existing code—never rebuild parallel infrastructure or assume something is missing without checking.
- List the concrete gaps.

### 4. SPECIFY
- Lock the bounded specification into `docs/PROJECT_ADAPTER_AND_LEDGER.md` (Active Task Record) and reference/link it from GitHub Issue #1:
  - Scope boundaries (`in-scope` vs `out-of-scope`), requirements, acceptance criteria, **user-facing settings/controls**, risks, required proofs, and rollback method.
- If a genuine design choice is unresolved, record the question, recommendation, and alternatives on Issue #1 and continue independent work rather than guessing.

### 5. DELEGATE
- Ensure every file or component has **one clear owner**. Coordinate subagents/workers explicitly through the shared board rather than silently editing each other's files.
- Use isolated worktrees/branches for parallel edits and agree on HTTP/JSON/TypeScript interfaces before coding against them.

### 6. IMPLEMENT
- Work in small, bounded, reversible steps toward the specification. Keep each change coherent and documented; preserve work that is not yours.
- Do not expand scope mid-step—log unrelated findings to `Open Backlog` and stay on track.
- Enforce schemas, hardpoint limits (`=S#`), ship identity, and speech sanitization deterministically in code rather than relying on LLM prompts alone.

### 7. VERIFY
- Run all applicable automated checks after final edits:
  1. `Push-Location backend-rs; cargo test; Pop-Location` (`0` failed, `0` warnings)
  2. `Push-Location frontend; npm run build; Pop-Location` (`tsc -b && vite build`, `0` errors)
  3. `Push-Location backend; .\.venv\Scripts\python.exe -m pytest -q; Pop-Location`
  4. `.\build-exe.ps1` (`dist\AETHER.exe` rebuilt + `--headless-smoke` exit `0`)
- **Add a regression check for what you changed that would have failed on the old behavior.**
- Never weaken, skip, or rewrite a check just to pass; fix the underlying cause or report `FAILED`.

### 8. VALIDATE
- Prove the change works in the real environment: live `:8786` daemon (`$env:AETHER_DATA_DIR = "<scratch>"; .\dist\AETHER.exe --headless-server --port 8786`), actual runtime logs/receipts/outcomes, `1280×800` Chromium visual screenshot inspection (`read_file` with `0px` overlap & `0` console/page/HTTP `>=400` errors), and real `Game.log` / voice behavior where applicable.
- Test **all three cases**: success path, refusal/failure path, and cleanup (`LISTEN_8786=0`, scratch dir removed, `backend/data/aether_settings.json` SHA256 unchanged, `:8785` undisturbed).
- A unit test or log line alone is not end-to-end outcome proof. If the required real-world witness is unavailable, state exactly what is missing and mark status **`PARTIAL`**.

### 9. PRESERVE KNOWLEDGE
1. Update **GitHub Issue #1 (`KennyG1990/aether-sc-companion`)** and **`docs/PROJECT_ADAPTER_AND_LEDGER.md`** (leave routine Notion publishing to the separate documentation/migration agent):
   - Objective, current status (`VERIFIED | PARTIAL | FAILED | BLOCKED | SPECIFIED` + explicit `Implemented / Tested / Deployed / Verified` breakdown), owner/next actor, branch & commit SHA, verification performed, failures/lessons, blockers, unresolved decisions, and exact next concrete action (timestamped in `America/Toronto`).
   - Verify round-trip via `gh issue view 1 --repo KennyG1990/aether-sc-companion` so the record is clean, public-safe, and self-contained for the next agent.
2. **Git / Secret & Privacy Hygiene (`dev` Branch Policy):**
   - Scan staged diffs and non-binary files for real secrets, DPAPI blobs, `.db`/`.json` leaks, personal player handles, `C:\Users\<user>` host paths, local settings hashes, or private Notion UUIDs.
   - Commit with a clear message and push strictly to `dev` (`origin/dev`).
   - Never push directly to `main`, force-push, rewrite history, or publish a release without explicit user approval.
