# TM-LMS

Internal video training portal for Triple M. Delivers short OHS / SWP refresher modules with mid-video quiz gates, signature capture, PDF certificate generation, and write-back to the existing SWP/MSSQL system + FileHold.

## Locked decisions

- Open portal (no per-user login for v1).
- StaffID entered at start, validated against MSSQL/SWP. Progress and resume tied to that ID.
- Mid-video quiz gates (TapIntoSafety style). Hard seek block past unanswered gates (admin can seek).
- Fail a gate → restart from that segment + one extra try.
- End of module: drawn signature required + confirmation checkbox + segment tick/cross summary.
- PDF generated from supplied template (pdf-lib on frontend is fine). Contains quiz Q&As, signature, details.
- Push completion to SWP/MSSQL (update Last Completed + Status by EmployeeID + DocID) and upload PDF to FileHold (HR-WHS schema).
- Failures go to an exceptions list for admin.
- Re-completion allowed (refreshers).
- Supervisors/WHS continue using existing SWP matrix. LMS is the delivery portal.
- VideoID = SWP DocID (create SWP entry first).
- Rust app streams MP4s with proper range requests.
- Admin area: `admin` / `admin` while in dev.
- Local employee/work-area cache OK; keep completion history so StaffID entry can show previous dates.
- Show/hide for modules.
- Network only, no offline.

## Tech stack

- Frontend: Vite + SvelteKit + TypeScript + Tailwind CSS
- Lint/format: Biome (a11y rules off)
- Backend: Rust + Axum (streams video, owns Postgres data, calls external APIs)
- Database: PostgreSQL (already running on the host)
- Reverse proxy: Caddy
- Integrations: existing MSSQL/SWP API + FileHold API

## Video storage

Admin-configurable base folder path for the MP4s (RAID mount). No local folder required in the repo.

## Run locally

Postgres for development is a user-owned cluster in `.pgdata` on `127.0.0.1:5433` (the system Postgres on 5432 is a different database). Start it if it is stopped:

```bash
/usr/lib/postgresql/16/bin/pg_ctl -D .pgdata -l .pgdata/server.log -w start
```

Copy `.env.example` to `.env`. `VIDEO_BASE_PATH` must point at a folder of MP4s outside the repo. Then:

```bash
npm run build
npm run server    # http://0.0.0.0:8081  (UI, API, and videos)
```

Open `http://<this-machine>:8081` from the LAN or the VPN. Ports 8080, 5173, and 5174 are left alone. `npm run dev` is only for UI work, on `127.0.0.1:5181`, proxying to 8081.

StaffID lookup uses the Vision API saved under Admin → Staff API. Until that key is saved, StaffIDs `1001` (Workshop), `1002` (Warehouse) and `1003` (Workshop) come from the local cache. Admin is `admin` / `admin`.

## Updates

Admin → Maintenance. Turn maintenance mode on, then **Pull, Build & Restart**. The update is refused with HTTP 400 while maintenance mode is off. Learners see “System under maintenance” until an admin turns it off. The admin login stays available.

The server runs:

1. `git pull`
2. If `package.json` or `Cargo.toml` changed, or **Force npm install and cargo build** is checked: `npm install`, then `cargo build --release`. A `package-lock.json` change installs. A `Cargo.lock` or `server/**/*.rs` change builds the release binary.
3. `npm run build`, so the UI served from `build/` matches the pull.
4. If every step succeeded, restart. A failed command does not restart. stdout and stderr come back in the JSON `output` field.

After a restart the admin page shows that log, counts down, then reloads once `/api/health` answers.

`deploy/tm-lms.service` is the unit. Its `ExecStart` is `deploy/tm-lms-run.sh`, which runs `server/target/release/tm-lms`. The update calls `systemctl restart tm-lms` (then `sudo -n systemctl restart tm-lms`). If both fail, the process writes `run/restart-requested` and exits. The wrapper starts the new binary when that file is present. `Restart=on-failure` does not restart a clean exit, so use the wrapper (or a sudoers rule that allows the restart). Install once, as root, and do not point it at a checkout that is not this tree:

```bash
sudo cp deploy/tm-lms.service /etc/systemd/system/tm-lms.service
sudo systemctl daemon-reload
sudo systemctl enable --now tm-lms
```

Without the unit or the wrapper, a successful update stops the process and leaves it stopped.

## Non-goals for v1

- Offline support
- Per-user passwords / full RBAC beyond admin
- Supervisor dashboards inside the LMS
- Transcoding / HLS
- SCORM or complex course structures
