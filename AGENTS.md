# AGENTS.md

This file is the source of truth for any coding agent working on TM-LMS.

## Rules

- Treat `README.md` (especially the Locked decisions section) as authoritative. Do not re-litigate auth model, quiz gate behaviour, evidence level, or video serving approach.
- Ask only when something is genuinely blocking implementation.
- Prefer minimal vertical slices over gold-plating.
- Admin credentials are `admin` / `admin` for now (dev only).
- Video files live outside the repo. The app must accept a configurable base path.
- Keep Biome a11y rules disabled.
- Use the versions pinned in `package.json` (patched Vite + SvelteKit 3).

## Suggested parallel tracks

1. Postgres schema + migrations (modules, segments/gates, questions, attempts, completion history, exceptions).
2. Axum range-request MP4 streaming spike.
3. Frontend shell (StaffID entry + validation, module list filterable by work area).
4. Quiz-gate video player (hard seek block, segment restart on fail).
5. Signature canvas + PDF fill from template.
6. MSSQL/SWP + FileHold clients + exceptions queue.

Prove streaming + StaffID flow early.
