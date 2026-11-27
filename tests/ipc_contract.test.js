const vm = require('node:vm');
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const root = path.resolve(__dirname, '..');
const app = fs.readFileSync(path.join(root, 'public', 'app.js'), 'utf8');
const html = fs.readFileSync(path.join(root, 'public', 'index.html'), 'utf8');
const rust = fs.readFileSync(path.join(root, 'src', 'main.rs'), 'utf8');
const cargo = fs.readFileSync(path.join(root, 'Cargo.toml'), 'utf8');
const css = fs.readFileSync(path.join(root, 'public', 'styles.css'), 'utf8');

function contains(source, pattern, message) {
  assert.match(source, pattern, message);
}

test('calculation IPC arguments match the Rust calculate(req) signature', () => {
  contains(app, /url===['"]\/api\/calculate['"]\s*&&\s*method===['"]POST['"]\)\s*\{command=['"]calculate['"];args=\{req:body\};\}/,
    'Frontend must wrap the calculation request under req');
  contains(rust, /async fn calculate\(req:\s*CalcRequest\)/,
    'Rust calculate command must continue to accept req: CalcRequest');
});

test('reminder IPC arguments match the Rust send_reminder(payload) signature', () => {
  contains(app, /url===['"]\/api\/send-reminder['"]\s*&&\s*method===['"]POST['"]\)\s*\{command=['"]send_reminder['"];args=\{payload:body\};\}/,
    'Frontend must wrap reminder data under payload');
  contains(rust, /async fn send_reminder\(payload:\s*ReminderEmailRequest\)/,
    'Rust reminder command must continue to accept payload: ReminderEmailRequest');
});

test('record save IPC arguments match Rust item parameters', () => {
  contains(app, /url===['"]\/api\/investments['"]\s*&&\s*method===['"]POST['"]\)\s*\{command=['"]save_investment['"];args=\{item:body\};\}/,
    'Investment save must pass the record under item');
  contains(rust, /async fn save_investment\([^\n]*item:\s*Value\)/,
    'Rust investment save must accept item: Value');
  contains(app, /const saved=await saveItem\(['"]\/api\/investments['"],obj\);if\(!saved\?\.id\)/,
    'Frontend must verify that the backend returned a saved investment ID');
  contains(app, /state\.investments\.some\(i=>i\.id===saved\.id\)/,
    'Frontend must verify the saved ID after refreshing the persisted state');
});

test('person and investment View actions wait for calculation before navigating', () => {
  contains(app, /async function showPersonProfile\(id\)[\s\S]*?const calc=await calculations\(investments,0\)[\s\S]*?showPage\(['"]person-profile['"]\)/,
    'Person profile should calculate successfully before switching pages');
  contains(app, /async function showInvestmentDetails\(id\)[\s\S]*?const calculated=await calculations\(\[inv\],0,selectedFY\(\)\)[\s\S]*?showPage\(['"]investment-detail['"]\)/,
    'Investment detail should use the common calculation helper before switching pages');
});

test('all primary pages and forms exist in the HTML shell', () => {
  for (const id of ['page-people', 'page-investments', 'page-person-profile', 'page-reminders', 'page-settings', 'page-investment-detail', 'page-custom', 'personForm', 'investmentForm', 'customForm']) {
    assert.match(html, new RegExp(`id=["']${id}["']`), `Missing HTML element: ${id}`);
  }
});

test('native desktop build contains no Axum or localhost server dependency', () => {
  assert.doesNotMatch(cargo, /\baxum\b|rust-embed|mime_guess/);
  assert.doesNotMatch(cargo, /\"net\"/);
  assert.doesNotMatch(rust, /127\.0\.0\.1:28741|axum::/);
});


test('custom calculated fields evaluate arithmetic without eval or unsafe-eval CSP', () => {
  const definition = app.split('\n').find(line => line.startsWith('function calculateSimpleFormula('));
  assert.ok(definition, 'Formula evaluator must exist');
  const calculate = vm.runInNewContext(`(${definition})`);
  assert.equal(calculate('principal * annual_rate / 100', { principal: 10000, annual_rate: 5 }), 500);
  assert.equal(calculate('(principal + 500) / 2', { principal: 1500 }), 1000);
  assert.equal(calculate('principal / 0', { principal: 100 }), '');
  assert.equal(calculate('globalThis.process', { principal: 100 }), '');
  assert.doesNotMatch(definition, /\bFunction\s*\(/);
});


test('opening a new investment restores standard controls after a custom scheme dialog', () => {
  contains(app, /f\.reset\(\);\$\('#customValuesWrap'\)\.innerHTML='';\$\('#customValuesWrap'\)\.classList\.add\('hidden'\);\$\('#standardInvestmentFields'\)\.classList\.remove\('hidden'\);\$\('#standardInvestmentFields'\)\.querySelectorAll\('input,select,textarea'\)\.forEach\(el=>el\.disabled=false\)/,
    'Opening the form must re-enable standard fields before assigning defaults');
  contains(app, /function formControl\(form,name\)\{const controls=\[\.\.\.form\.elements\]\.filter\(el=>el\.name===name\);return controls\.find\(el=>!el\.disabled\)\|\|null\}/,
    'Form reads must choose the active enabled field when names are duplicated');
});

test('SMTP self-test sends from the configured sender back to that same address', () => {
  contains(app, /receivers:\[smtp\.email\]/,
    'Test email must use the sender address as its only recipient');
  contains(app, /Sender: \$\{smtp\.email\}[\s\S]*Recipient: \$\{smtp\.email\}/,
    'Test email body should identify the sender and self-recipient');
  contains(app, /Test email sent to \$\{smtp\.email\}/,
    'Successful self-test should show the destination address');
  contains(rust, /SFT_SMTP_TLS/,
    'SMTP TLS selection must reach the Windows mail sender');
  contains(rust, /SecurityProtocolType\]::Tls12/,
    'TLS mail sending should explicitly use TLS 1.2');
});

test('SMTP failures preserve PowerShell stderr/stdout and return a non-empty diagnostic', () => {
  contains(rust, /String::from_utf8_lossy\(&output\.stderr\)/,
    'SMTP backend must capture PowerShell stderr');
  contains(rust, /String::from_utf8_lossy\(&output\.stdout\)/,
    'SMTP backend must also capture PowerShell stdout');
  contains(rust, /SMTP send failed \(PowerShell exit code/,
    'SMTP failure should include the process exit code');
  contains(rust, /PowerShell returned no diagnostic text/,
    'SMTP backend must not return an empty error');
  const errorLine = app.split('\n').find(line => line.startsWith('function errorText('));
  assert.ok(errorLine, 'Frontend should normalize plain-string and Error-object rejections');
  const errorText = vm.runInNewContext(`${errorLine}; errorText`);
  assert.equal(errorText('SMTP authentication failed'), 'SMTP authentication failed');
  assert.equal(errorText(undefined, 'No SMTP diagnostic was returned by Windows.'), 'No SMTP diagnostic was returned by Windows.');
});

test('first-time reminder settings are attached to persistent app state', () => {
  const line = app.split('\n').find(item => item.startsWith('function reminderSettings('));
  assert.ok(line, 'Reminder settings initializer must exist');
  const sandbox = { state: { settings: {} } };
  const result = vm.runInNewContext(`${line}; reminderSettings()`, sandbox);
  assert.equal(result.smtp.host, 'smtp.gmail.com');
  assert.equal(result.smtp.port, 587);
  assert.ok(Array.isArray(result.rules));
  assert.equal(sandbox.state.settings.reminders, result, 'Reminder settings should be attached to state, not returned as a temporary default');
  contains(app, /async function saveReminderSettings\(\)\{const reminders=reminderSettings\(\);state\.settings=\{\.\.\.\(state\.settings\|\|\{\}\),reminders\};/,
    'Save email settings should persist the initialized reminder object');
});


test('existing custom file attachments are retained when the investment is resaved', () => {
  contains(app, /data-existing-file=\"\$\{esc\(JSON\.stringify\(fileObj\)\)\}\"/,
    'Saved file metadata must be retained in the existing file input');
  contains(app, /else if\(el\.dataset\.existingFile\)\{try\{obj\[el\.dataset\.customId\]=JSON\.parse\(el\.dataset\.existingFile\)\}/,
    'Reading custom values must keep the old upload when no replacement is selected');
  contains(app, /const fileRequired=f\.required&&!fileObj\?\.data\?'required':''/,
    'An existing required file should satisfy the required upload field without choosing it again');
});


test('every frontend native request maps to a command registered by Rust', () => {
  const mappings = [
    ['get_state', /command=['"]get_state['"]/],
    ['save_settings', /command=['"]save_settings['"]/],
    ['save_user', /command=['"]save_user['"]/],
    ['save_investment', /command=['"]save_investment['"]/],
    ['save_custom_scheme', /command=['"]save_custom_scheme['"]/],
    ['delete_user', /command=['"]delete_user['"]/],
    ['delete_investment', /command=['"]delete_investment['"]/],
    ['delete_custom_scheme', /command=['"]delete_custom_scheme['"]/],
    ['calculate', /command=['"]calculate['"]/],
    ['send_reminder', /command=['"]send_reminder['"]/],
    ['export_state', /command=['"]export_state['"]/],
    ['export_backup_to_file', /command=['"]export_backup_to_file['"]/],
    ['reset_all_data', /command=['"]reset_all_data['"]/],
    ['export_excel_to_downloads', /command=['"]export_excel_to_downloads['"]/],
    ['import_state', /command=['"]import_state['"]/],
  ];
  for (const [name, pattern] of mappings) {
    contains(app, pattern, `Frontend mapping missing for ${name}`);
    contains(rust, new RegExp(`\\b${name}\\s*[,\\)]`), `Rust handler missing for ${name}`);
  }
});

test('native api router sends correct commands and argument envelopes at runtime', async () => {
  const start = app.indexOf('const invoke = window.__TAURI__?.core?.invoke;');
  const end = app.indexOf('\nfunction errorText(', start);
  assert.ok(start >= 0 && end > start, 'Native api router source must be present');
  const calls = [];
  const sandbox = { window: { __TAURI__: { core: { invoke: async (command, args) => { calls.push({ command, args }); return { ok: true }; } } } } };
  const router = vm.runInNewContext(`${app.slice(start, end)}; api`, sandbox);
  const cases = [
    ['/api/state', { method: 'GET' }, 'get_state', {}],
    ['/api/settings', { method: 'POST', body: '{"x":1}' }, 'save_settings', { settings: { x: 1 } }],
    ['/api/users', { method: 'POST', body: '{"id":"u"}' }, 'save_user', { item: { id: 'u' } }],
    ['/api/investments', { method: 'POST', body: '{"id":"i"}' }, 'save_investment', { item: { id: 'i' } }],
    ['/api/custom-schemes', { method: 'POST', body: '{"id":"c"}' }, 'save_custom_scheme', { item: { id: 'c' } }],
    ['/api/users/u1', { method: 'DELETE' }, 'delete_user', { id: 'u1' }],
    ['/api/investments/i1', { method: 'DELETE' }, 'delete_investment', { id: 'i1' }],
    ['/api/custom-schemes/c1', { method: 'DELETE' }, 'delete_custom_scheme', { id: 'c1' }],
    ['/api/calculate', { method: 'POST', body: '{"investments":[]}' }, 'calculate', { req: { investments: [] } }],
    ['/api/send-reminder', { method: 'POST', body: '{"receivers":[]}' }, 'send_reminder', { payload: { receivers: [] } }],
    ['/api/export', { method: 'GET' }, 'export_state', {}],
    ['/api/export-backup', { method: 'POST', body: '{}' }, 'export_backup_to_file', {}],
    ['/api/export-excel', { method: 'POST', body: '{"filename":"x.xls"}' }, 'export_excel_to_downloads', { payload: { filename: 'x.xls' } }],
    ['/api/import', { method: 'POST', body: '{"users":[]}' }, 'import_state', { payload: { users: [] } }],
  ];
  for (const [url, options, command, args] of cases) {
    await router(url, options);
    assert.deepEqual(JSON.parse(JSON.stringify(calls.at(-1))), { command, args }, `${url} IPC call mismatch`);
  }
});

test('reminder form binds one investment and uses investment-specific variables', () => {
  contains(html, /id="reminderInvestment"/, 'Reminder investment selector missing');
  contains(html, /id="reminderValueType"/, 'Reminder value-type selector missing');
  contains(html, /id="reminderCompareValueWrap"/, 'Reminder compare-value wrapper missing');
  contains(app, /function reminderVariablesForInvestment\(inv\)/, 'Investment-specific reminder variable builder missing');
  contains(app, /function renderReminderInvestmentOptions/, 'Reminder investment options renderer missing');
  contains(app, /if\(!obj\.investment_id\)/, 'Reminder save must require an investment');
  contains(app, /The selected variable does not belong to the selected investment\./, 'Reminder save must validate variable ownership');
  contains(app, /renderReminderCompareControl/, 'Reminder compare-value control renderer missing');
});


test('reminder value type is limited to the four supported comparison types', () => {
  contains(html, /id="reminderValueType"[\s\S]*?<option value="text">Text<\/option>[\s\S]*?<option value="number">Number<\/option>[\s\S]*?<option value="date">Date<\/option>[\s\S]*?<option value="boolean">Yes \/ No<\/option>[\s\S]*?<\/select>/,
    'Reminder value type selector must contain only Text, Number, Date and Yes / No');
  assert.doesNotMatch(html, /value="select">Select \/ option text|value="file">File name|value="textarea">Text area|value="calculated">Calculated number\/text|value="term_fields">Term value/,
    'Removed reminder value types must not remain in the HTML');
  contains(app, /else if\(type==='boolean'\)[\s\S]*?else control=`<input name="value" id="reminderCompareValue" type="text"/,
    'Compare value renderer must use only supported text, number, date and boolean controls');
});

test('custom-scheme reminder variables are isolated to that scheme fields', () => {
  contains(app, /if\(inv\.scheme_type==='CUSTOM'\)\{const scheme=getCustom\(inv\.custom_scheme_id\);for\(const f of scheme\?\.fields\|\|\[\]\)/,
    'Custom reminder variables must iterate only the selected scheme fields');
  contains(app, /if\(inv\.scheme_type==='CUSTOM'\)\{[\s\S]*?return vars\}add\('investment_name'/,
    'Generic permanent-investment variables must not be appended to custom-scheme reminders');
  contains(app, /const label=mappedLabels\[f\.key\]\|\|f\.label\|\|f\.id/,
    'Custom scheme variables should use the field definition or its mapped standard-field label');
});

test('investments receive persistent IDs and Excel exports the expanded investment data', () => {
  contains(app, /function ensureInvestmentIds\(\)/, 'Frontend investment ID repair is missing');
  contains(rust, /for collection in \[&mut updated\.users, &mut updated\.investments, &mut updated\.custom_schemes\]/, 'Rust state-load ID repair is missing');
  contains(rust, /for collection in \[&mut incoming\.users, &mut incoming\.investments, &mut incoming\.custom_schemes\]/, 'Rust import ID repair is missing');
  contains(app, /Investment ID.*Person ID.*Custom scheme ID/, 'Excel investment export headers were not expanded');
  contains(app, /Custom values \(JSON\)/, 'Excel custom-value export is missing');
});


test('v0.5.6 person creation uses a fresh persistent id and file actions are wired', () => {
  assert.match(app, /function resetPersonForm\(user=\{\}\).*if\(!user\.id\).*makeId\(\)/s);
  assert.match(app, /data-delete-file/);
  assert.match(app, /delete_investment_file/);
  assert.match(rust, /async fn delete_investment_file/);
});

test('v0.5.6 toast notifications move into an open dialog top layer', () => {
  assert.match(app, /function toast\(msg\).*openDialog.*appendChild\(el\)/s);
  assert.match(css, /z-index:2147483647/);
});


test('v0.5.12 reminder scheduler checks every 10 minutes only while tray mode is active', () => {
  contains(app, /setInterval\(\(\)=>evaluateReminders\(\)\.catch/, 'Reminder periodic scheduler is missing');
  contains(app, /10\*60\*1000/, 'Reminder scheduler must use a 10-minute interval');
  contains(app, /if\(state\.settings\?\.keep_active\)/, 'Reminder scheduler must depend on Keep active in tray');
  contains(app, /if\(rule\.status==='email sent'\)continue/, 'Sent reminders must not be sent again');
  contains(app, /status:'condition not met',sent_at:'',error:''/, 'Editing a reminder must re-arm its status');
});

test('v0.5.12 financial year is PC-date default with persistent editable start/end inputs', () => {
  contains(html, /id="fyStart"/, 'Financial-year start input missing');
  contains(html, /id="fyEnd"/, 'Financial-year end input missing');
  contains(app, /selectedFY\(\)\{const saved=String\(state\.settings\?\.financial_year\|\|''\)/, 'Selected FY must read the saved setting');
  contains(app, /end\.value=y\+1/, 'Changing FY start must update FY end');
  contains(app, /start\.value=y-1/, 'Changing FY end must update FY start');
});

test('v0.5.12 clean all data is wired to native reset and backup import/export remain native', () => {
  contains(html, /id="clearAllDataBtn"/, 'Clean all data button missing');
  contains(app, /api\('\/api\/reset-all-data'/, 'Clean all data must call native reset');
  contains(rust, /async fn reset_all_data/, 'Native reset command missing');
  contains(rust, /export_backup_to_file/, 'Backup export command missing');
  contains(rust, /async fn import_state/, 'Backup import command missing');
});
