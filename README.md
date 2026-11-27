# FinTrack v0.5.5 (Tauri desktop)

A local desktop app for recording people and their FD, NSC, KVP, SCSS, RD, and custom investments. No login is used. The app opens in its own desktop window; it is not intended to be run as a browser-based website.

## Requirements to build on Windows
- Windows 10/11
- Rust stable (`rustup` + Cargo)
- Microsoft C++ Build Tools (MSVC toolchain)
- WebView2 Runtime (normally already installed on Windows 10/11)
- Tauri CLI v2: `cargo install tauri-cli --version "^2"`

## Run in development
1. Open PowerShell in the project root.
2. Install Tauri CLI if needed: `cargo install tauri-cli --version "^2"`
3. Run `cargo tauri dev`.

The desktop window loads the bundled HTML/CSS/JS through Tauri's native asset protocol. There is no localhost server, no TCP port, and no web server running inside the app. JavaScript talks to the Rust backend through Tauri IPC commands.

## Build the Windows installer / executable
Run `cargo tauri build`. Output is placed under `target/release/bundle/` (installer bundles) and `target/release/smart-finance-tracker.exe` (application executable). Depending on the selected bundle targets and toolchain, the installer is typically under `target/release/bundle/nsis/`.

## Data storage
Persistent data is stored in the operating system's application-data directory, under `com.techtone.smartfinancetracker/data.json` (resolved by Tauri). It is separate from the installation directory so updates do not overwrite records. Use **Export backup** regularly. Backups include people, investments, custom scheme definitions and values, plus app settings such as the selected financial year. Importing a backup replaces the current workspace and settings. Current versioned backups are wrapped with format/version metadata; older plain JSON backups from previous app versions remain supported.

## Included features
- Multiple people without login accounts.
- FD, NSC, KVP, SCSS, RD and custom investment records.
- Bank/Post Office/institution/branch metadata.
- Reusable custom schemes with editable, reorderable standard fields and additional custom fields; term fields stay grouped as years/months/days.
- Maturity estimates and financial-year taxable-interest estimates.
- Calculation assumptions, scheme notes and versioned JSON backup import/export with legacy-backup compatibility and selected-FY settings.
- Person and investment detail pages, SMTP reminders, file attachments for custom fields, and optional notification-area tray behavior.

## Financial limitations
Rates and term assumptions are editable. Maturity and financial-year interest figures remain estimates, not official maturity quotations or statutory tax calculations. Product rules, historical rates, TDS, cess, tax slabs, and institution-specific rounding are not fully modelled. Verify rates, maturity values and tax treatment with official scheme documents or the institution before making financial decisions.

## Troubleshooting
- If `cargo tauri` is not recognized, install the Tauri CLI with the command above and reopen the terminal.
- If compilation fails on Windows, ensure the MSVC C++ build tools and Rust MSVC target are installed.
- The packaged application does not require a localhost port or local HTTP server. If native actions fail, rebuild from this complete source folder so the bundled `public/` files and Rust commands are from the same version. Verify that `tauri.conf.json`, `Cargo.toml` and `Cargo.lock` all show the same version.


## Scheme default rates (updated 2026-10-12)
For the Oct–Dec 2026 quarter, defaults for government small-savings schemes are NSC 7.7%, KVP 7.5% with a 115-month term, SCSS 8.2%, and Post Office RD 6.7% with quarterly compounding. FD and bank RD rates are not universal and should be entered from the actual institution/product. Official source: https://www.indiapost.gov.in/banking-services/savings.


### Custom scheme fields (v0.2.7)

Every new custom scheme starts with the standard investment fields already created. The field creator allows labels and types to be edited, fields to be removed, new custom fields to be added, and field order to be changed. The term field is a single field type that always renders years, months, and days together. Custom schemes appear by name at the end of the investment scheme selector; selecting one renders its fields in the saved order in the same single-column form. Existing investments are immutable; custom scheme field definitions can be edited after use, while deleting a custom scheme that is referenced by investments remains blocked.


## Calculation test cases
See [CALCULATION_TEST_CASES.md](CALCULATION_TEST_CASES.md) for reproducible inputs and expected outputs for FD, NSC, KVP, SCSS and RD, including the current estimated financial-year interest allocation. These are application regression estimates, not official maturity quotations or tax advice.


### Excel export (v0.3.8)
The Excel report is saved directly to the current Windows user Downloads folder. After a successful save, FinTrack opens that folder in File Explorer.


### Complete JSON backup (v0.4.0)
Export creates a versioned backup containing the complete workspace state: people, investments (including all saved standard and custom values), custom scheme definitions (including field configuration), and app settings. Import supports both the new versioned format and the earlier plain `{ users, investments, custom_schemes }` format. Imports are validated before replacing the current workspace; missing records, duplicate IDs, and investments referring to missing people are rejected rather than silently producing a partial restore. The selected financial year is now saved as an app setting and travels with new backups. Older backups did not store that setting, so importing one defaults to the current financial year.


## Email reminder testing

The **Send test email** button sends a real test message from the configured SMTP sender address back to that same address. Check the Inbox and Spam/Junk folders. For Gmail, use a Google App Password with two-step verification enabled; the normal account password is not accepted by Gmail SMTP. The test button uses the values currently entered in the SMTP form. Use **Save email settings** separately to persist them for future reminders. SMTP failures include the diagnostic returned by Windows PowerShell, rather than displaying an empty or undefined error.

## Frontend / IPC sanity checks
With Node.js installed, run `node --check public/app.js` and `node --test tests/ipc_contract.test.js` from the project root before building. These checks verify the JavaScript syntax and guard the Tauri IPC argument contracts used by calculations, reminders and record saves. They do not replace a full Windows build or interactive desktop test.
