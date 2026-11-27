# FinTrack — Smart Personal Finance & Investment Tracker

## Current version
- Version: 0.5.12
- Updated: 2026-11-22
- Desktop app: Tauri v2 + plain HTML/CSS/JS + native Rust IPC; no localhost/Axum server.
- Package identifier remains `com.techtone.smartfinancetracker` so existing app-data storage is preserved.
- v0.5.12 adds reminder polling every 10 minutes when Keep active in tray is enabled; otherwise reminders are checked on app open. Reminder status is one-shot until the reminder is edited and saved.
- v0.5.12 restores a persistent Financial Year picker: first-run/default FY is derived from the PC date, then the user's selected FY is remembered. Start/end inputs always stay exactly one year apart.
- v0.5.12 adds Clean all data with an explicit destructive confirmation and a native full-state reset. Import now repairs IDs across people, investments and custom schemes and synchronizes the tray state; export/import continue to include the complete JSON state including reminders/settings.
- v0.5.12 widens the Add reminder dialog by about 30% compared with the previous maximum width.

## Purpose
A simple local Windows desktop tracker for multiple profiles and their FD, NSC, KVP, SCSS, RD, MIS, and user-defined investments. No login or per-person accounts: profiles are records inside one local workspace.

## Technology and architecture
- Desktop shell: Tauri v2 with native Windows WebView.
- Frontend: plain HTML, CSS and JavaScript; no React/Vite/Node build is required.
- Backend: Rust native Tauri commands invoked through `window.__TAURI__.core.invoke`.
- There is no Axum server, localhost listener, TCP port, or web backend.
- Persistence: JSON file in Tauri's resolved application-data directory (`data.json`), separate from the installation directory.
- Backup: JSON backup envelope containing the full `AppState`; import supports the current envelope and older plain JSON state.
- Build: `cargo tauri dev` for development; `cargo tauri build --bundles msi` for MSI packaging.

## Folder structure
- `PROJECT.md` — complete project context, architecture, state/data schemas, and feature status.
- `README.md` — setup, run, build, data-storage and troubleshooting notes.
- `CALCULATION_TEST_CASES.md` — reproducible permanent-scheme calculation examples and known limitations.
- `tests/ipc_contract.test.js` — Node built-in tests for frontend/Rust IPC contracts, reminder behavior, backup/reset wiring, calculation flows and no-localhost architecture.
- `Cargo.toml` — Rust package metadata and dependencies.
- `Cargo.lock` — locked Rust dependency versions.
- `build.rs` — Tauri build configuration generation only; does not force a Windows GUI subsystem during debug builds.
- `tauri.conf.json` — Tauri app identity, window, frontend asset and bundle configuration.
- `icons/icon.ico` — packaged Windows app icon.
- `public/index.html` — complete application UI markup, pages, forms and dialogs.
- `public/app.js` — frontend state, rendering, validation, calculations IPC mapping, reminders, FY selection, backup/reset controls and tray-aware scheduler.
- `public/styles.css` — application styling, responsive layouts, dialogs, forms, reminder status styling and settings controls.
- `public/fintrack.ico` — frontend/static icon asset.
- `src/main.rs` — Rust Tauri application, persistence, calculation engine, SMTP sending, import/export, tray behavior and native commands.

## Frontend state flow
`state` is the single frontend workspace state:
- `state.users` — profile records.
- `state.investments` — investment records referencing `user_id`.
- `state.custom_schemes` — reusable custom scheme definitions.
- `state.settings` — financial year, SMTP/reminder settings, and tray behavior.

Startup flow:
1. Tauri starts and loads persisted `AppState` from `data.json`.
2. Frontend calls `get_state` through Tauri IPC.
3. Missing/duplicate profile, investment, or custom-scheme IDs are repaired.
4. If no valid saved `financial_year` exists, the first/default FY is calculated from the PC local date and persisted.
5. The saved FY is loaded into the two Settings inputs.
6. Reminder settings are normalized and rendered.
7. Reminders are evaluated once on app open.
8. If `keep_active` is true, a 10-minute reminder interval starts.

## Financial year behavior
- `financialYearFor(date)` determines the Indian-style FY from the PC local date.
- Example: PC date `2026-11-22` defaults to `2026-27`.
- The default is only used when there is no valid saved FY.
- Settings contains `financial_year` as `YYYY-YY`, e.g. `2026-27`.
- Settings UI contains two number inputs: start year and end year.
- Changing start automatically sets end to start + 1.
- Changing end automatically sets start to end - 1.
- The selected FY is passed to every Rust calculation request and is used by investment views, profile summaries, reminders, and Excel exports.

## Reminder lifecycle
Reminder settings are stored under `state.settings.reminders`:
```json
{
  "smtp": {
    "email": "sender@example.com",
    "password": "...",
    "host": "smtp.gmail.com",
    "port": 587,
    "tls": true
  },
  "rules": [
    {
      "id": "uuid",
      "name": "Reminder name",
      "receivers": ["receiver@example.com"],
      "reminding_text": "Text appended to the email body",
      "investment_id": "investment UUID",
      "field_key": "financial_year_interest",
      "operator": ">",
      "value_type": "number",
      "value": "2000",
      "status": "condition not met",
      "sent_at": "",
      "error": ""
    }
  ]
}
```

Reminder email format:
```text
Reminder: reminder name - investment name (profile name)

Matched condition: financial_year_interest > 2000
Date: 2026-11-22

reminding text
```

Lifecycle rules:
- Every app open evaluates all reminder conditions.
- If Keep active in tray is enabled, conditions are evaluated every 10 minutes while the app process remains active, including while the window is hidden in the tray.
- If Keep active in tray is disabled, there is no periodic reminder timer; evaluation occurs on app startup/open.
- `email sent` is a terminal state for that saved reminder. It is not sent again merely because the condition changes from false to true later.
- Editing and saving a reminder resets `status` to `condition not met`, clears `sent_at`, clears the previous error, and therefore re-arms the reminder.
- SMTP failure is stored as `email failed` with the diagnostic in `error`; it may be retried by a future check because it has not reached `email sent`.
- Reminder checks are guarded against overlapping executions.

## Major data schemas
### Profile
```json
{
  "id": "uuid",
  "name": "Profile name",
  "relationship": "Self / Parent / etc.",
  "notes": "...",
  "created_at": "ISO timestamp"
}
```

### Investment
```json
{
  "id": "uuid",
  "user_id": "profile UUID",
  "name": "Investment name",
  "scheme_type": "FD|NSC|KVP|SCSS|RD|MIS|CUSTOM",
  "custom_scheme_id": "custom scheme UUID or empty",
  "institution_type": "Bank|Post Office|...",
  "institution_name": "...",
  "branch_name": "...",
  "account_reference": "...",
  "start_date": "YYYY-MM-DD",
  "maturity_date": "YYYY-MM-DD",
  "principal": 0,
  "monthly_deposit": 0,
  "annual_rate": 0,
  "interest_method": "simple|compound",
  "compounding": "daily|monthly|quarterly|half-yearly|annually",
  "payout_frequency": "maturity|monthly|quarterly|annually",
  "term_months": 0,
  "notes": "...",
  "custom_values": {}
}
```

### Custom scheme
```json
{
  "id": "uuid",
  "name": "Scheme name",
  "description": "...",
  "fields": [
    {
      "id": "lowercase_field_id",
      "key": "standard field mapping or custom key",
      "label": "Field label",
      "type": "text|number|date|select|checkbox|file|calculated|term_fields",
      "default_value": "...",
      "options": "...",
      "formula": "...",
      "required": true
    }
  ],
  "protected_field_ids": []
}
```

### AppState
```json
{
  "users": [],
  "investments": [],
  "custom_schemes": [],
  "settings": {},
  "...unknown top-level fields": "preserved"
}
```

## Backup/export/import
- Export backup creates a JSON envelope containing `backup_format`, `backup_version`, `app_version`, `exported_at`, and complete `data`.
- Import accepts that envelope and older plain JSON state.
- Import validates profile/investment/custom-scheme collections and investment-to-profile references.
- Missing or duplicate IDs are repaired on import across all three record collections.
- Imported settings, reminders, selected FY, SMTP configuration and tray preference are restored.
- Import updates the native tray state to match the imported `keep_active` value.
- Persistence writes through a temporary file and preserves a recoverable previous file while replacing the current data file.
- Clean all data replaces the persisted workspace with `AppState::default()`, clears the native tray-active flag, and reloads the UI as a fresh app state. The frontend requires explicit confirmation before invoking it.

## Native IPC commands
- `get_state` — load and repair saved workspace state.
- `save_settings` — persist settings and update native tray behavior.
- `save_user` — create/update profile.
- `delete_user` — delete profile and its investments according to current app behavior.
- `save_investment` — create/update investment.
- `delete_investment` — delete investment.
- `save_custom_scheme` — create/update custom scheme.
- `delete_custom_scheme` — delete unused custom scheme.
- `calculate` — calculate projections and selected-FY interest.
- `send_reminder` — send reminder email through Windows PowerShell SMTP.
- `export_state` — return raw current state.
- `export_backup_to_file` — write full JSON backup to Downloads.
- `export_excel_to_downloads` — write generated Excel-compatible workbook to Downloads.
- `import_state` — validate and replace workspace with imported state.
- `reset_all_data` — replace workspace with a brand-new default state.

## Calculation engine
- Mercantile/accrual FY interest is used.
- FY close is March 31; investment start date is excluded and FY closing date is included.
- Compound interest accrues linearly inside the selected compounding period and capitalizes at period boundaries.
- Simple interest accrues linearly by elapsed days.
- NSC uses annual certificate anniversary capitalization and proportional accrual inside incomplete certificate years.
- Standard KVP 115-month / 7.5% projection targets exactly 2× principal at maturity.
- SCSS is simple-interest quarterly payout with FY accrual independent of cash payout timing.
- RD uses monthly instalment accrual with a quarterly-equivalent accumulation estimate.
- MIS uses simple monthly payout; principal remains unchanged.
- These are estimates for tracking and are not official tax advice or official bank/post-office quotations.

## Features built
- Multiple profiles.
- Multiple investments per profile with persistent IDs.
- FD, NSC, KVP, SCSS, RD and MIS schemes.
- Custom scheme creator with custom/calculated fields.
- Investment details and projections.
- Persistent selected financial year with PC-date first-run default.
- Reminder rules bound to one investment and its variables.
- Reminder email body with custom reminding text.
- One-shot reminder status with edit-to-rearm behavior.
- 10-minute reminder checks while Keep active in tray is enabled.
- SMTP self-test.
- JSON backup export/import.
- Clean all data reset.
- Excel-compatible export.
- Windows notification tray behavior.
- Uploaded custom-file open/download/delete controls.
- Native IPC architecture with no localhost server.

## Features planned / intentionally deferred
- No external reminder scheduler while FinTrack is completely closed.
- No Windows Task Scheduler/background service yet.
- A future version may add more detailed reminder history/audit records if needed.
- Official bank/post-office product-rate synchronization is not implemented.

## Current verification
- `node --check public/app.js` passes after v0.5.12 changes.
- Rust compilation could not be run in this environment because `cargo` is not installed; verify locally with `cargo tauri dev` before packaging.
