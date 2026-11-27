# Smart Personal Finance & Investment Tracker

## Current version
- Version: 0.5.7
- Updated: 2026-11-21
- Changes: fixed person creation so each new person receives a unique persistent ID instead of accidentally reusing an existing record ID; added saved-file open/download/delete controls on investment details; added a native IPC command to remove stored uploaded files without deleting the investment; raised black toast notifications to the highest document z-index.
- Changes: reminder rules are now bound to one investment; investments receive persistent auto-generated IDs; reminder variables are restricted to the selected investment's standard/calculated/custom fields; compare-value controls adapt to the selected value type; missing investment IDs are repaired during state load/import; Excel export includes investment IDs, person IDs, custom-scheme IDs, all core investment fields, calculated values and custom field/value data.
- Changes: corrected Tauri IPC argument envelopes for calculation and SMTP reminder commands; person profiles, investment details, aggregate projections and reminders now send the Rust command parameters in the required shape. Investment detail views now use the same multi-investment calculation path as the other screens. Investment submission validates the selected person and input values, confirms the returned saved ID is present after refresh, and gives actionable failure messages. Rust record creation/deletion now persists a candidate state before swapping the in-memory state, so failed writes cannot leave the running app showing unsaved changes. Custom scheme creator pre-populates editable standard fields; field order controls the investment form layout; term is a single bundled years/months/days field; custom schemes appear by name at the end of the scheme selector; custom investment fields render inline in a single-column form; removed additional-contribution UI; modal form width reduced to about 60% of its previous width; custom fields can be removed even after scheme use, while deleting a scheme referenced by investments remains blocked. Retains v0.2.6 sticky dialog headers and explicit-close-only behavior. Version 0.2.9 fixes the custom scheme editor CSS cascade so every field definition keeps label, type, standard mapping, default/options/formula controls, required checkbox, ordering buttons, and remove action in one horizontal row; narrower windows scroll horizontally within the field editor rather than stacking controls.

## v0.3.5 updates
- Replaced fractional-period compound exponentiation with linear accrual inside each selected compounding period, followed by capitalization only at the period boundary. This applies to daily, monthly, quarterly, half-yearly and annual frequencies.
- FY interest now compares the accrued balance at the close of 31 March with the accrued balance at the close of the previous 31 March. Investment start date is excluded; FY closing date is included.
- NSC therefore accrues a proportional share of its annual coupon during an incomplete certificate year, capitalizes the full coupon on the certificate anniversary, and accrues subsequent days on the increased balance. Example: ₹1,00,000 at 7.7%, bought 31 Oct 2026, yields ₹3,185.48 in FY 2026-27 and approximately ₹7,958.57 (leap-year-aware day count) in FY 2027-28 with 151 days in the first FY; the next FY includes the remaining 214 days of that certificate year and 152 days in the leap-year-spanning next certificate period.
- Current value/current interest and maturity projections for lump-sum schemes use the same date-aware accrual/capitalization engine. Investment detail's "Interest earned to date" therefore refreshes through the PC's local current date.
- KVP standard 115-month maturity is forced to exactly 2× principal at maturity; pre-maturity accrual uses annual anniversary capitalization rather than fractional exponential interpolation.
- Added regression coverage for NSC first partial FY and the following anniversary-crossing FY.

## v0.3.4 updates
- Added a per-investment Interest method selector with Simple interest and Compound interest.
- Compounding frequency is visible only for Compound interest; options are daily, monthly, quarterly, half-yearly and annually.
- Permanent scheme selection auto-fills method and frequency defaults: FD compound/quarterly (indicative default; actual bank product terms must be checked), NSC compound/annually, KVP compound/annually, SCSS simple interest with quarterly payout (interest is paid out and not reinvested), and RD compound/quarterly.
- Existing records without `interest_method` retain scheme-based fallback defaults: SCSS simple; all other permanent schemes compound.
- Maturity and FY accrual calculations read the stored method and compounding frequency. Simple interest accrues linearly by elapsed days. Compound interest accrues linearly inside each selected period and capitalizes at the period boundary. RD instalments use per-instalment accrual.
- KVP's prescribed 115-month / 7.5% / annual-compounding projection continues to target exactly 2× principal; changing method or frequency switches to the generic selected-method projection.
- Custom scheme field builder now includes Interest method as a standard-mapped field and supports its Simple/Compound options. The compounding field is suppressed when Simple is selected.

## v0.3.3 updates
- Explicitly uses the mercantile (accrual) method for FY gross interest earned, rather than cash receipt timing.
- SCSS FY interest is accrued over the actual calendar-day overlap of the financial year and investment term using principal × annual rate × days / 365; quarterly payout dates do not defer earned interest to another FY.
- Removed the Scheme information and Calculation formula and assumptions panels from permanent-scheme investment details; removed the now-unused permanent scheme information copy from the frontend. Investment information, projection summary, user notes and custom field values remain.
- Updated SCSS regression test from payout-date accounting to FY accrual accounting; expected FY 2026-27 interest for ₹1,00,000 at 8.2% from 31 Oct 2026 is ₹3,414.79.

## v0.3.2 updates
- Replaced proportional lifetime-interest allocation with scheme-specific FY accrual schedules returned by the Rust calculation API as `financial_year_interest`.
- FD FY interest is computed from cumulative balance changes over actual FY calendar-day overlap using the selected compounding frequency and a 365-day convention.
- NSC interest accrues linearly within each annual certificate period and capitalizes at the anniversary; gross income is reported before any potentially eligible Section 80C reinvestment deduction.
- KVP interest is the increase in the accrued balance over the actual FY overlap; standard 115-month 7.5% KVP balance is interpolated to exactly 2× principal at maturity.
- SCSS interest is accrued daily over the FY overlap under the mercantile method, regardless of quarterly cash payout dates; simple interest is principal × annual rate × days / 365.
- RD FY interest is calculated from monthly instalments on the opening-date day-of-month using a monthly-equivalent rate derived from quarterly compounding; interest is measured as accrued balance growth excluding deposits.
- All dashboard, investments, people-profile and detail calculations now send the selected FY to Rust and display the API's scheme-specific amount. Custom schemes use the generic compounding accrual estimate.
- Added Rust regression test cases and updated `CALCULATION_TEST_CASES.md` with a reproducible FY 2026-27 example.

## v0.3.1 updates
- Fixed Add Investment submission failure caused by a duplicate `readCustomValues()` declaration querying the removed `#customValues` element; the remaining reader safely targets `#customValuesWrap` and tolerates a missing wrapper.
- Investments page scheme filter now lists permanent schemes followed by each custom scheme by its actual name. The generic `Custom` filter option is removed; selecting a custom scheme filters by its exact custom scheme ID.
- Added `CALCULATION_TEST_CASES.md` with reproducible inputs, outputs and financial-year taxable-interest estimates for FD, NSC, KVP, SCSS and RD.

## Purpose
A simple local desktop tracker for recording multiple people and their FD, NSC, KVP, SCSS, RD, and user-defined investments. No login or per-person accounts: people are records within one local workspace.

## Technology and architecture
- Desktop shell: Tauri v2, native Windows WebView window.
- Frontend: plain HTML, CSS and JavaScript; no React/Vite/Node build is needed.
- Rust backend: native Tauri `#[tauri::command]` functions invoked through `window.__TAURI__.core.invoke`; there is no Axum server, localhost listener or TCP port.
- Static assets: Tauri bundles the `public/` directory through its asset protocol.
- Persistence: JSON file in Tauri's resolved application-data directory (`data.json`); it is separate from the installation directory. Workspace state includes people, investments, custom schemes, settings and preserved unknown top-level fields.
- Build: `cargo tauri dev` for development and `cargo tauri build` for release.

## Folder structure
- `PROJECT.md` — architecture, data shapes, calculation limitations, feature status.
- `README.md` — setup, run, build, data storage and troubleshooting instructions.
- `CALCULATION_TEST_CASES.md` — reproducible permanent-scheme calculation regression examples and known limitations.
- `tests/ipc_contract.test.js` — Node built-in tests for all frontend/Rust IPC command mappings, calculation and save flows, email self-test behavior and the no-localhost architecture.
- `Cargo.toml` — Rust, Tauri and serialization dependencies.
- `Cargo.lock` — locked Rust dependency versions.
- `build.rs` — invokes Tauri's build-time configuration generation.
- `tauri.conf.json` — app identity, desktop window, frontend assets, bundle metadata and icon configuration.
- `icons/icon.ico` — multi-resolution Windows application and installer icon.
- `src/main.rs` — Tauri entry point, native IPC commands, JSON persistence, calculation engine, exports, reminders and tray handling.
- `public/index.html` — desktop app shell and screens.
- `public/styles.css` — minimal responsive styling and form/card/dialog layout.
- `public/app.js` — navigation, people/scheme CRUD, scheme defaults, custom field builder, projections, settings persistence, backup import/export, Excel workbook generation, IPC routing and UI rendering.

## Key state and data flow
- Tauri loads `public/index.html` and its local CSS/JS directly in the native WebView.
- `public/app.js` retains endpoint-style helper names for the UI, but `api()` maps each logical request directly to a named Tauri IPC command; no HTTP request is made.
- Commands receive argument objects matching their Rust function signatures. In particular, calculations are passed as `{ req: { investments, years_ahead, financial_year } }` and reminder sends as `{ payload: { smtp, receivers, subject, body } }`.
- Rust validates records, writes candidate state to the application-data `data.json` file, and only then replaces the in-memory state.
- The workspace data shape is `{ users, investments, custom_schemes, settings, ...extra }`.

## Main data shapes
- `UserRecord`: `{ id, name, relationship, notes, created_at }`.
- `InvestmentRecord`: `{ id, user_id, scheme_type, name, institution_type, institution_name, branch_name, account_reference, start_date, principal, monthly_deposit, annual_rate, term_months, interest_method, compounding, payout_frequency, notes, custom_values }`.
- `CustomScheme`: `{ id, name, description, fields }`.
- Custom field: `{ id, key, label, type, required, default_value, formula, options }`; `key` optionally maps to a standard investment property; `type: term_fields` always displays years, months and days together.
- `AppState`: `{ users: UserRecord[], investments: InvestmentRecord[], custom_schemes: CustomScheme[], settings: { financial_year: string, ... }, ...unknown_top_level_fields }`. Unknown top-level JSON fields are retained by Rust deserialization/serialization to reduce forward-compatibility data loss.
- `BackupFile` v1: `{ backup_format: "smart-finance-tracker", backup_version: 1, app_version: string, exported_at: RFC3339 string, data: AppState }`. Legacy plain AppState JSON backups are also accepted.
- Calculation response includes per-investment `current_value`, `current_interest`, `future_value`, `future_interest`, estimated tax, current/future net values/gains, and `assumptions`; aggregate response includes totals.

## Features built in v0.2.4
- Native Tauri desktop window; no browser tab or manually opened website required.
- Multiple person records with CRUD and linked investments.
- Multiple FD, NSC, KVP, SCSS, RD and custom scheme investments per person.
- Institution type/name, branch, reference, dates, principal, monthly deposits, rates, terms, compounding and payout assumptions.
- Per-investment, per-person and workspace current/future estimate summaries.
- People page shows workspace-wide maturity and selected-FY gross interest totals above the people records; person profiles aggregate that person’s schemes; investment detail page shows that scheme’s projections.
- Scheme defaults use current India Post small-savings rates for Oct–Dec 2026 where applicable: NSC 7.7%, KVP 7.5% (115 months), SCSS 8.2%, Post Office RD 6.7% (quarterly compounding). Existing non-empty/manual values are preserved; bank FD and bank RD rates are not assumed universally.
- Backup export writes a timestamped JSON file into Downloads when available, shows the full saved path, and opens the destination folder. Backup import/export controls are located in Settings.
- Estimated tax, net values/gains, formulas and assumptions.
- Custom scheme creator starts with the standard investment fields already populated and allows fields to be edited, removed, reordered and extended with custom fields.
- Custom schemes appear by their names at the end of the scheme selector; their fields render in saved order in the same single-column investment form.
- Custom field defaults are applied when selecting a custom scheme; calculated custom fields recalculate as their input fields change.
- JSON backup export/import from Settings.
- Excel-compatible workbook export from Settings with Summary, People, Investments and FY Projections worksheets.
- Data persists outside the installation directory.

- Custom scheme field editor uses a single-column stacked layout with Up/Down ordering controls. Field definitions remain editable/removable after use; deleting a scheme referenced by investments remains blocked. The extra dated-contribution UI has been removed.

## Planned / not yet built
- Full automated end-to-end UI tests and a verified Windows installer build.
- Product-specific official maturity calculations and historical rate tables by issue date.
- Complete Indian income-tax engine by financial year, slab, deduction, TDS and cess.
- Automated maturity reminders, document attachments, encryption-at-rest and multi-device sync.
- Automated integration tests and signed installer.

## Calculation and security notes
Calculations are estimates, not official maturity quotations or tax advice. Scheme defaults are based on published scheme characteristics; actual issue-date rules, bank contracts, day-count and rounding can differ. NSC/KVP projections must be reconciled with certificate issue-date schedules; RD and FD may differ from institution statements. There is no login by design. Protect the Windows account and export backups regularly.


## v0.2.5 updates
- Monthly deposit is shown and enabled only for RD.
- Investment records are immutable after creation; only deletion is permitted.
- Term entry uses separate years, months, and days inputs and converts to the internal month-based calculation representation.
- Projection horizon controls were removed; estimates follow the recorded term and show estimated taxable amount alongside tax.
- Dialogs no longer close from backdrop clicks; explicit close/cancel controls remain.


## v0.2.6 behavior notes
- Term year/month/day inputs occupy one normal form-grid field area.
- Every dialog uses a sticky title/close header with a thin bottom border; clicking the backdrop does not dismiss dialogs. Close/cancel buttons are the dismissal path.
- Investment records remain immutable after creation; deletion is available in the Investments list, person profile investment cards, and at the bottom of investment details.
- The dashboard financial-year selector controls the taxable-interest estimate shown throughout investment views. This estimate allocates estimated interest across the recorded term by elapsed calendar-day overlap; it is an approximation, not a statutory income-tax computation.
- Tax regime and effective tax-rate inputs were removed. Projection maturity values are no longer reduced by a user-entered tax percentage.
- Rust maturity projection now targets the recorded term rather than a separate future-years selector.


## v0.2.8 updates
- Custom scheme creator dialog uses 80% of the viewport width (up to 1400px).
- Each custom field definition stays on a single horizontal row, including its label, type, standard-field mapping, default/options/formula controls when applicable, required toggle, ordering buttons and remove button.
- On narrower screens, the field editor keeps its horizontal row layout and uses horizontal scrolling rather than stacking field controls vertically.


## v0.3.3 calculation and tax method notes
- FY taxable-interest display is gross interest earned in that financial year under the mercantile/accrual method, not cash received in the year. SCSS accrues daily over FY overlap even though cash is paid quarterly. NSC/KVP annual accrual schedules and FD/RD accumulation remain scheme-specific estimates. This is not the final personal tax liability.

## v0.3.2 calculation limitations
The FY engine uses product-specific accrual/payout timing rather than spreading total interest over the full term. Compound products accrue linearly within a compounding period and capitalize only at the selected boundary. It reports gross interest income before individual tax slabs, deductions, rebates and TDS. FD/RD day-count, monthly deposit cut-off and institution rounding remain estimates when account-specific terms are not captured. NSC eligible reinvestment deductions are not netted from gross interest. See `CALCULATION_TEST_CASES.md` for assumptions and test outputs.


## v0.3.1 update
- Removed the sidebar Local workspace note and Dashboard Projection note.
- Replaced the financial-year dropdown with paired start/end year inputs. Editing either year automatically sets the other to maintain a consecutive April–March financial year, and refreshes dashboard, investments, person profile, and open investment detail figures.


## Calculation API and FY data flow (v0.3.3)
- `/api/calculate` accepts `financial_year` in `YYYY-YY` form.
- Each `CalcResult` includes `financial_year_interest`, calculated by `scheme_fy_interest()` in Rust.
- Frontend `calculations()` passes `selectedFY()` and `fyTaxableInterest()` reads only the returned scheme-specific value; it no longer allocates future interest proportionally.
- The same selected FY is used by dashboard, Investments list, people profile and investment detail.


## v0.3.8 updates
- Excel export now writes the generated workbook directly into the user Downloads folder through the local Rust API, then opens that folder in Windows Explorer (or the platform file manager). The app reports the saved path and whether the folder was opened.

## v0.3.7 updates
- Restored the dependency lockfile baseline from v0.3.5 because v0.3.6 did not add or change any Rust dependencies. This avoids locking `time 0.3.65` and `dtoa-short 0.3.6`, which are unavailable in the reported Cargo registry index.
- No application source or frontend functionality changed in this dependency repair.

## v0.3.6 updates
- Removed the Dashboard page and its navigation entry entirely. The app opens directly to People.
- Moved JSON backup export/import controls from the top header into a dedicated Settings page.
- Added an Excel workbook export in Settings. It generates an Excel-compatible SpreadsheetML `.xls` workbook with Summary, People, Investments and FY Projections worksheets; the FY sheet includes each investment's gross interest for every financial year from the earliest investment start through the latest maturity year.
- Moved the financial-year start/end controls into Settings. The selected FY continues to drive taxable-interest figures throughout the app.
- Added workspace total maturity amount and selected-FY gross taxable interest at the top of People, before the people records.

## v0.3.8 data/export notes
- `/api/export-excel` accepts a workbook filename and SpreadsheetML content, writes the `.xls` file to Downloads, and opens the Downloads folder. No new Rust dependencies were added.

## v0.3.6 data/export notes
- Excel export is generated locally in the frontend and does not upload investment data. The `.xls` file uses Excel 2003 SpreadsheetML, which Excel can open as a multi-worksheet workbook.
- The workbook's taxable-interest columns are gross accrued-interest estimates, not a statutory tax computation. Scheme projections remain subject to the assumptions and limitations documented above.


## v0.3.9 backup and settings updates
- JSON export now creates a versioned backup envelope (`backup_format`, `backup_version`, `app_version`, `exported_at`, `data`). The `data` object includes every saved person, investment, custom scheme and its full field/value definitions, plus app settings. Investment and custom-value objects are retained as JSON values rather than projected into a reduced export schema.
- Selected financial year is now persisted in `AppState.settings.financial_year`, loaded at startup, and included in new backups.
- Import accepts both v1 envelopes and legacy plain JSON backups from earlier versions. Unsupported future backup versions are rejected with an explicit error.
- Import validates required collections, record object shape, non-empty/unique IDs, investment-to-person references, and settings before replacing the active workspace. It persists the candidate state before swapping the in-memory state, protects the previous data file during replacement, and returns imported record counts.
- `AppState` preserves unknown top-level JSON properties through a flattened map so future app-level fields are not silently discarded when an older compatible build imports and saves state.
- Older backups do not contain the financial-year setting; importing them defaults to the current FY.


## v0.5.0 updates
- Windows release executable is linked as a GUI subsystem so the packaged app does not create a console/black window behind the frontend.
- Added permanent Post Office Monthly Income Scheme (MIS) with 7.4% default rate, 5-year default term, simple interest and monthly payout. India Post currently lists MIS at 7.4% payable monthly.
- Added editable maturity date alongside years/months/days. Term and maturity date synchronize from either side.
- Custom field definitions now require unique IDs containing only lowercase letters and underscores; calculated formulas reference these IDs.
- Added Upload file custom field. File data is stored in the investment custom_values object and displayed/downloadable from investment details. Maximum upload size is 10 MB per field.
- Added Reminders page with one SMTP sender, multiple receiver addresses per reminder, field/operator/value conditions, custom-field variables and one-shot-per-match email notifications. Reminder notifications appear on the People page.
- Added optional Windows tray behavior: when enabled, closing the main window hides it to the notification tray; the tray Exit command terminates the application.


## v0.5.0 — Native Tauri desktop architecture

### Important architecture change
The application no longer starts an Axum HTTP server and no longer binds to `127.0.0.1:28741`. The frontend is loaded directly from Tauri's bundled asset protocol. Frontend-to-Rust communication uses Tauri IPC commands through the native bridge. This removes the localhost dependency, TCP port dependency, local HTTP 404 startup failure mode, and any need for a loopback web server.

### Native command flow
`public/app.js` → `window.__TAURI__.core.invoke(...)` → Rust `#[tauri::command]` → local data/calculation/export/email logic.

### v0.5.0 commands
- `get_state` — load complete local workspace state.
- `save_settings` — persist settings and tray preference.
- `save_user` / `delete_user` — people CRUD.
- `save_investment` / `delete_investment` — immutable investment creation/deletion.
- `save_custom_scheme` / `delete_custom_scheme` — custom scheme CRUD.
- `calculate` — local investment calculations.
- `send_reminder` — Windows PowerShell SMTP sender; Internet is required only when the user intentionally sends email.
- `export_state` — native state export command.
- `export_backup_to_file` — local JSON backup creation.
- `export_excel_to_downloads` — local Excel export and folder opening.
- `import_state` — local backup validation/import.

### Removed
- Axum HTTP server.
- Fixed localhost port `28741`.
- Rust static HTTP asset fallback.
- `axum`, `rust-embed`, and `mime_guess` dependencies.
- The unused `net` feature is no longer explicitly enabled in the app's direct Tokio dependency; the desktop app does not open a TCP listener.

### Packaging
`tauri.conf.json` now uses `frontendDist: public` without a window URL. `withGlobalTauri` is enabled so the bundled `app.js` can use Tauri's native IPC bridge without downloading JavaScript packages or contacting a CDN.


## v0.5.1 — Custom Schemes page visibility fix

- Fixed malformed HTML nesting in `public/index.html` where the `page-settings` section was not closed before `page-investment-detail` and `page-custom`.
- This caused `page-custom` to remain a child of the hidden Settings page, so clicking Custom schemes could show a blank page even though its content existed.
- `page-investment-detail` and `page-custom` are now sibling pages under `<main>`, so the existing `showPage()` navigation works correctly.


## v0.5.3 — SMTP self-test and error diagnostics

- The Send test email action sends from the configured SMTP sender back to the same sender address as the sole recipient. It uses the current values in the SMTP form and reports the recipient on success.
- PowerShell mail sending now uses terminating error handling and captures both standard error and standard output. Non-zero process exits return a readable SMTP diagnostic plus the exit code; empty PowerShell diagnostics produce an actionable fallback instead of an empty string.
- TLS sending explicitly enables TLS 1.2 before using SMTP over SSL/STARTTLS. Passwords remain passed through child-process environment variables, not command-line arguments or logs.
- Fixed the reminder-settings initializer so a first-time SMTP configuration is attached to `state.settings.reminders` and can actually be saved.
- Added shared frontend error formatting because Tauri IPC command rejections can arrive as plain strings, not JavaScript `Error` objects. This removes `undefined` from email, profile, investment-save, export and other operation error messages.
- Existing custom upload attachments are retained when an investment is resaved without choosing a replacement file.
- Test email now validates the sender address, host, password and port before sending, disables the button while sending, and clearly instructs the user to check Inbox and Spam/Junk after a successful send.

## v0.5.2 — Native IPC and save-flow repair

- Fixed `calculate` IPC argument mapping. The Rust command accepts one `req: CalcRequest` argument, so the frontend now passes `{ req: body }` rather than placing calculation fields at the top level. This repairs People-page totals, person profiles, investment cards, investment-detail views, FY projections and reminder evaluation.
- Fixed `send_reminder` IPC mapping to pass `{ payload: body }`, matching the Rust command signature. Both reminder rule sends and the test-email action now use the required payload envelope.
- Investment detail views now reuse the common multi-investment calculation call and verify a calculation result before opening the page.
- Investment form submission validates the selected person and numeric values, supplies a scheme-name fallback for custom schemes without a mapped investment-name field, checks the returned saved record ID, refreshes state, and confirms the ID is present before displaying success.
- Rust upsert and delete operations now work on a cloned candidate state, persist it first, and swap it into memory only after the disk write succeeds. Failed writes therefore cannot leave the running app showing a record that was never persisted. Investment saves also verify that the selected person still exists.
- Custom investment forms now clear old dynamic fields before switching, read enabled controls when duplicate standard/custom field names exist, and switch back to standard fields before applying permanent-scheme defaults. This avoids `RadioNodeList` ambiguity when a custom scheme and standard form fields reuse the same name.
- Added `tests/ipc_contract.test.js` to guard against regressions in IPC envelopes, save confirmation, detail navigation and localhost removal.
- Static validation completed: JavaScript syntax, Node IPC contract tests, HTML nesting, required page/form IDs, and package-version consistency. A native Windows Rust build still needs to be run on a Windows machine with the Rust/Tauri toolchain.


## v0.5.5 — Reminder value-type cleanup and strict custom-scheme variable isolation

- Removed `Select / option text`, `File name`, `Text area`, `Calculated number/text` and `Term value` from the reminder Value type selector. The selector now contains only Text, Number, Date and Yes / No.
- Compare value controls are limited to the corresponding text, number, date or boolean input. Custom field types such as select, file, textarea and term fields map to Text for reminder comparison unless their field definition is inherently numeric, date or boolean.
- Custom-scheme reminder variables are now scoped strictly to the selected custom scheme's field definitions. Standard fields are exposed only when that custom scheme actually maps a field to that standard field; unrelated generic variables from the permanent-investment reminder set are no longer injected into a custom-scheme reminder.
- Custom calculated fields remain available because they are part of the selected custom scheme, and their calculated numeric type maps to the Number reminder value type.
- Existing permanent-investment reminders retain their permanent-scheme variable set.

## v0.5.4 — Investment-bound reminders, investment IDs and complete Excel export

- Reminder creation now requires selecting exactly one investment after the receiver email IDs. The investment selector displays `investment name (person name)` and stores only the investment ID in the rule.
- Every investment has a persistent background ID. New records receive an ID from the Rust backend, while state loading and backup import repair missing or duplicate investment IDs.
- Reminder variable choices are generated only from the selected investment. Standard investment fields, calculated values and, for custom schemes, that scheme's own custom fields are available; variables from other investments or unrelated custom schemes are not offered.
- Reminder compare-value input now changes according to the selected value type: number, date, yes/no, select option, text area or text/file/term value.
- Reminder evaluation now evaluates only the investment stored in each reminder rule rather than scanning every investment.
- Excel export now includes investment ID, person ID, custom scheme ID, all core investment data, calculated current/maturity values, selected-FY interest, and every custom field/value. Custom fields with the same field ID in different custom schemes are kept in separate Excel columns.
- Added IPC contract tests for investment-bound reminders, persistent investment IDs and expanded Excel export.


## v0.5.11 — Reminder lifecycle, reminding text, and automatic current FY

- Added a `reminding_text` field to every reminder. The sent email body is now:
  - `Reminder: reminder name - investment name (profile name)`
  - blank line
  - `Matched condition: field operator value`
  - `Date: YYYY-MM-DD`
  - blank line
  - the configured reminding text.
- Reminder state is now persistent per reminder with `status`, `sent_at`, and optional `error`. Normal statuses are `condition not met`, `email sent`, and `email failed`.
- Once a reminder email is successfully sent, the reminder is permanently suppressed from automatic re-sending until the reminder is edited and saved. It no longer resets when the condition later becomes false.
- Editing/saving an existing reminder deliberately re-arms it: status returns to `condition not met`, the previous sent timestamp is cleared, and the next evaluation can send again if the condition matches.
- Existing pre-v0.5.11 reminders using the older `triggered` map are migrated on load so a previously sent reminder is not accidentally sent a second time.
- Reminder evaluation remains startup/open based. This is appropriate for a desktop finance tracker because the app cannot evaluate conditions while fully closed. A future periodic check while the app is already running can be added if near-real-time reminders become necessary, but it is not required for the current one-shot reminder model.
- Financial year is now automatically derived from the PC's current date. The stored historical FY selection no longer overrides the current FY, so the app automatically uses April-March FY based on the system date.

### Reminder rule schema

```text
ReminderRule {
  id: String
  name: String
  receivers: String[]
  reminding_text: String
  investment_id: String
  field_key: String
  operator: String
  value_type: String
  value: String
  status: "condition not met" | "email sent" | "email failed"
  sent_at: String
  error: String
}
```

## v0.5.10
- Fixed the packaged Windows release executable so it is explicitly linked with the GUI subsystem. This prevents the extra black console window from appearing behind the FinTrack UI. The release build now applies both the Rust `windows_subsystem = "windows"` attribute and the Windows `/SUBSYSTEM:WINDOWS` linker argument.

## v0.5.7 — FinTrack visual refresh and welcome screen

- Renamed the user-facing desktop application to **FinTrack** while retaining the existing Tauri identifier so existing application data remains in the same app-data location.
- Updated the Tauri product name, window title, tray labels, frontend title and user-facing native bridge/test-email wording to FinTrack.
- Added a dedicated first-entry welcome screen; the app no longer opens directly to People and no sidebar navigation item is active on first launch.
- The existing left navigation remains unchanged in function and no new navigation buttons were added.
- Redesigned the visual system with softer rounded/pill controls, lighter cards, subtle shadows, indigo/violet/mint/coral accents, improved spacing and a more polished modern desktop appearance.
- Added a decorative FinTrack welcome composition with orbiting circles, floating information cards and concise onboarding copy while keeping the welcome screen informational rather than adding extra actions.
- Existing People, Investments, Custom schemes, Reminders and Settings functionality remains available through the existing left navigation.


## v0.5.10 UI changes
- Welcome screen is shown only on initial app launch; navigating from the sidebar hides it.
- Renamed the People navigation/page UI to Profiles.
- Profile deletion confirms that all investments under the profile will also be deleted.
- Removed the top FinTrack branding bar.
- Replaced the sidebar and welcome artwork placeholder marks with the bundled `public/fintrack.ico`, copied from `icons/icon.ico`.
