#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use chrono::{NaiveDate, Utc, Local, Months, Datelike, Duration};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::{path::PathBuf, sync::{Arc, atomic::{AtomicBool, Ordering}}, process::Command};
use tauri::{Manager, WindowEvent};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tokio::sync::RwLock;
use uuid::Uuid;

#[derive(Clone)] struct AppCtx { file: PathBuf, state: Arc<RwLock<AppState>>, keep_active: Arc<AtomicBool> }
fn default_settings() -> Value { json!({"financial_year": ""}) }
#[derive(Clone, Serialize, Deserialize)]
struct AppState {
    users: Vec<Value>,
    investments: Vec<Value>,
    custom_schemes: Vec<Value>,
    #[serde(default = "default_settings")]
    settings: Value,
    // Preserve additional top-level data introduced by later app versions.
    #[serde(flatten)]
    extra: Map<String, Value>,
}
impl Default for AppState {
    fn default() -> Self {
        Self { users: Vec::new(), investments: Vec::new(), custom_schemes: Vec::new(), settings: default_settings(), extra: Map::new() }
    }
}

async fn persist(ctx: &AppCtx, state: &AppState) -> Result<(), String> {
    let path = ctx.file.clone();
    let data = serde_json::to_vec_pretty(state).map_err(|e| e.to_string())?;
    if let Some(parent) = path.parent() { tokio::fs::create_dir_all(parent).await.map_err(|e| e.to_string())?; }
    let tmp = path.with_extension("json.tmp");
    tokio::fs::write(&tmp, data).await.map_err(|e| e.to_string())?;
    // Windows rename() does not replace an existing destination. Keep a recoverable
    // copy until the new file has been moved into place.
    let backup = path.with_extension("json.previous");
    let had_previous = tokio::fs::metadata(&path).await.is_ok();
    if had_previous {
        if tokio::fs::metadata(&backup).await.is_ok() { tokio::fs::remove_file(&backup).await.map_err(|e| e.to_string())?; }
        tokio::fs::copy(&path, &backup).await.map_err(|e| format!("Could not protect existing data file: {e}"))?;
        tokio::fs::remove_file(&path).await.map_err(|e| e.to_string())?;
    }
    if let Err(error) = tokio::fs::rename(&tmp, &path).await {
        if had_previous { let _ = tokio::fs::copy(&backup, &path).await; }
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(format!("Could not replace data file: {error}"));
    }
    if had_previous { let _ = tokio::fs::remove_file(&backup).await; }
    Ok(())
}
#[tauri::command]
async fn get_state(ctx: tauri::State<'_, AppCtx>) -> Result<Value, String> {
    let mut state = ctx.state.write().await;
    let mut updated = state.clone();
    let mut changed = false;
    for collection in [&mut updated.users, &mut updated.investments, &mut updated.custom_schemes] {
        let mut seen = std::collections::HashSet::new();
        for record in collection.iter_mut() {
            let current = strv(record, "id");
            if current.trim().is_empty() || !seen.insert(current.clone()) {
                record["id"] = json!(id());
                seen.insert(strv(record, "id"));
                changed = true;
            }
        }
    }
    if changed { persist(ctx.inner(), &updated).await?; *state = updated; }
    serde_json::to_value(state.clone()).map_err(|e| e.to_string())
}

#[tauri::command]
async fn save_settings(ctx: tauri::State<'_, AppCtx>, settings: Value) -> Result<Value, String> {
    if !settings.is_object() { return Err("Settings must be a JSON object".into()); }
    let mut state = ctx.state.write().await;
    let mut updated = state.clone();
    updated.settings = settings;
    let keep_active = updated.settings.get("keep_active").and_then(Value::as_bool).unwrap_or(false);
    ctx.keep_active.store(keep_active, Ordering::Relaxed);
    persist(ctx.inner(), &updated).await?;
    *state = updated;
    Ok(json!({"ok": true}))
}

fn strv(v: &Value, key: &str) -> String { v.get(key).and_then(Value::as_str).unwrap_or("").to_string() }
fn num(v: &Value, key: &str) -> f64 { v.get(key).and_then(Value::as_f64).unwrap_or(0.0).max(0.0) }
fn id() -> String { Uuid::new_v4().to_string() }

async fn upsert(collection: &str, mut item: Value, ctx: &AppCtx) -> Result<Value, String> {
    if !item.is_object() { return Err("The record must be a JSON object".into()); }
    if item.get("id").and_then(Value::as_str).unwrap_or("").is_empty() { item["id"] = json!(id()); }
    let key = strv(&item, "id");
    // Persist a candidate copy first. A failed disk write must never leave the
    // in-memory workspace looking as though the record was safely saved.
    let mut state = ctx.state.write().await;
    let mut updated = state.clone();
    let list = match collection { "users" => &mut updated.users, "investments" => &mut updated.investments, _ => &mut updated.custom_schemes };
    if let Some(pos) = list.iter().position(|x| strv(x,"id") == key) { list[pos] = item.clone(); } else { list.push(item.clone()); }
    persist(ctx, &updated).await?;
    *state = updated;
    Ok(item)
}

async fn save_record(collection: &'static str, item: Value, ctx: &AppCtx) -> Result<Value, String> {
    if !item.is_object() { return Err("The record must be a JSON object".into()); }
    if collection == "users" && strv(&item,"name").trim().is_empty() { return Err("Person name is required".into()); }
    if collection == "investments" && (strv(&item,"user_id").is_empty() || strv(&item,"name").trim().is_empty()) {
        return Err("A person and investment name are required".into());
    }
    if collection == "investments" {
        let state = ctx.state.read().await;
        let user_id = strv(&item,"user_id");
        if !state.users.iter().any(|user| strv(user,"id") == user_id) {
            return Err("The selected person no longer exists. Refresh the People list and try again.".into());
        }
        let record_id = strv(&item,"id");
        if !record_id.is_empty() && state.investments.iter().any(|existing| strv(existing,"id") == record_id) {
            return Err("Investments are read-only after creation. Delete the record and create a corrected one instead.".into());
        }
    }
    upsert(collection, item, ctx).await
}

#[tauri::command]
async fn save_user(ctx: tauri::State<'_, AppCtx>, item: Value) -> Result<Value, String> { save_record("users", item, ctx.inner()).await }
#[tauri::command]
async fn save_investment(ctx: tauri::State<'_, AppCtx>, item: Value) -> Result<Value, String> { save_record("investments", item, ctx.inner()).await }
#[tauri::command]
async fn save_custom_scheme(ctx: tauri::State<'_, AppCtx>, item: Value) -> Result<Value, String> { save_record("custom_schemes", item, ctx.inner()).await }

async fn remove(collection: &'static str, record_id: String, ctx: &AppCtx) -> Result<(), String> {
    let mut state = ctx.state.write().await;
    if collection == "custom_schemes" && state.investments.iter().any(|inv| strv(inv,"scheme_type").eq_ignore_ascii_case("CUSTOM") && strv(inv,"custom_scheme_id") == record_id) {
        return Err("This custom scheme is already used by an investment, so the scheme itself cannot be deleted. You can still edit its fields.".into());
    }
    let mut updated = state.clone();
    match collection {
        "users" => { updated.users.retain(|x| strv(x,"id") != record_id); updated.investments.retain(|x| strv(x,"user_id") != record_id); },
        "investments" => updated.investments.retain(|x| strv(x,"id") != record_id),
        _ => updated.custom_schemes.retain(|x| strv(x,"id") != record_id),
    }
    persist(ctx, &updated).await?;
    *state = updated;
    Ok(())
}

#[tauri::command]
async fn delete_user(ctx: tauri::State<'_, AppCtx>, id: String) -> Result<Value, String> { remove("users", id, ctx.inner()).await?; Ok(json!({"ok":true})) }
#[tauri::command]
async fn delete_investment(ctx: tauri::State<'_, AppCtx>, id: String) -> Result<Value, String> { remove("investments", id, ctx.inner()).await?; Ok(json!({"ok":true})) }
#[tauri::command]
async fn delete_investment_file(ctx: tauri::State<'_, AppCtx>, investment_id: String, field_id: String) -> Result<Value, String> {
    if investment_id.trim().is_empty() || field_id.trim().is_empty() { return Err("Investment ID and file field ID are required".into()); }
    let mut state = ctx.state.write().await;
    let mut updated = state.clone();
    {
        let investment = updated.investments.iter_mut().find(|x| strv(x, "id") == investment_id).ok_or_else(|| "Investment not found".to_string())?;
        let custom_values = investment.get_mut("custom_values").and_then(Value::as_object_mut).ok_or_else(|| "This investment has no custom file records".to_string())?;
        let value = custom_values.get(&field_id).cloned().ok_or_else(|| "The selected file record was not found".to_string())?;
        if value.get("data").and_then(Value::as_str).is_none() { return Err("The selected custom field is not a stored file".into()); }
        custom_values.remove(&field_id);
    }
    persist(ctx.inner(), &updated).await?;
    *state = updated;
    Ok(json!({"ok":true,"investment_id":investment_id,"field_id":field_id}))
}
#[tauri::command]
async fn delete_custom_scheme(ctx: tauri::State<'_, AppCtx>, id: String) -> Result<Value, String> { remove("custom_schemes", id, ctx.inner()).await?; Ok(json!({"ok":true})) }

#[derive(Deserialize)] struct CalcRequest { investment: Option<Value>, investments: Option<Vec<Value>>, years_ahead: Option<f64>, financial_year: Option<String> }
#[derive(Serialize)] struct CalcResult { id: String, name: String, scheme_type: String, principal: f64, contributions: f64, current_value: f64, current_interest: f64, future_value: f64, future_interest: f64, current_tax: f64, future_tax: f64, current_net_value: f64, future_net_value: f64, current_net_gain: f64, future_net_gain: f64, financial_year_interest: f64, assumptions: Vec<String> }
fn parse_date(s: &str) -> NaiveDate { NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap_or_else(|_| Utc::now().date_naive()) }
fn fy_bounds(fy: &str) -> (NaiveDate, NaiveDate) {
    let y = fy.split('-').next().and_then(|x| x.parse::<i32>().ok()).unwrap_or_else(|| Local::now().date_naive().year());
    (NaiveDate::from_ymd_opt(y,4,1).unwrap(), NaiveDate::from_ymd_opt(y+1,4,1).unwrap())
}
fn add_months(date: NaiveDate, months: u32) -> NaiveDate { date.checked_add_months(Months::new(months)).unwrap_or(date) }
fn interest_method(v: &Value, typ: &str) -> &'static str {
    match strv(v,"interest_method").as_str() {
        "simple" => "simple",
        "compound" => "compound",
        _ => match typ { "SCSS" => "simple", _ => "compound" }
    }
}
fn compounding_periods(v: &Value) -> f64 {
    match strv(v,"compounding").as_str() { "daily"=>365.0,"monthly"=>12.0,"quarterly"=>4.0,"half-yearly"=>2.0,"annually"=>1.0,_=>4.0 }
}
// Accrue linearly day-by-day inside the active compounding period. Capitalize
// the full period's interest only on its boundary (anniversary/month/quarter/etc.).
// The investment date is excluded; the closing date is included.
fn accrued_balance(principal: f64, rate: f64, method: &str, periods: f64, start: NaiveDate, date: NaiveDate, maturity: NaiveDate) -> f64 {
    let end = date.min(maturity);
    if end <= start { return principal; }
    let elapsed_days = (end - start).num_days().max(0) as f64;
    if method == "simple" {
        return principal * (1.0 + rate * elapsed_days / 365.0);
    }
    let period_months: u32 = match periods as u32 { 1 => 12, 2 => 6, 4 => 3, 12 => 1, _ => 0 };
    let mut balance = principal;
    let mut period_start = start;
    loop {
        let period_end = if period_months == 0 { period_start + Duration::days(1) } else { add_months(period_start, period_months) };
        let period_days = (period_end - period_start).num_days().max(1) as f64;
        let segment_start = period_start + Duration::days(1);
        let segment_end = end.min(period_end);
        if segment_end >= segment_start {
            let days = (segment_end - segment_start).num_days() as f64 + 1.0;
            let period_interest = balance * rate / periods;
            if segment_end >= period_end {
                balance += period_interest;
                period_start = period_end;
                if period_start >= end { break; }
            } else {
                return balance + period_interest * days / period_days;
            }
        } else {
            break;
        }
    }
    balance
}

fn scheme_fy_interest(v: &Value, fy: &str) -> f64 {
    let typ = strv(v,"scheme_type").to_uppercase();
    let start = parse_date(&strv(v,"start_date"));
    let months = v.get("term_months").and_then(Value::as_f64).unwrap_or(60.0).max(1.0).round() as u32;
    let maturity = add_months(start, months);
    let (fy_start, fy_end_exclusive) = fy_bounds(fy);
    let fy_opening_close = fy_start - Duration::days(1);
    let fy_closing_date = fy_end_exclusive - Duration::days(1);
    if fy_closing_date < start || fy_opening_close >= maturity { return 0.0; }
    let rate = num(v,"annual_rate") / 100.0;
    let principal = num(v,"principal");
    if rate <= 0.0 { return 0.0; }
    let method = interest_method(v, &typ);
    let periods = compounding_periods(v);
    // Investment date is excluded; 31 March is included in the selected FY.
    match typ.as_str() {
        // Cumulative FD: interest is accrued on the deposit balance during the FY.
        // Compounding frequency follows the recorded deposit terms; banks may use their own day-count convention.
        "FD" | "CUSTOM" => {
            let a = accrued_balance(principal,rate,method,periods,start,fy_opening_close,maturity);
            let b = accrued_balance(principal,rate,method,periods,start,fy_closing_date,maturity);
            (b-a).max(0.0)
        },
        // NSC: accrue the annual coupon linearly during each certificate year,
        // capitalize it only on the certificate anniversary, then accrue on the
        // increased balance. FY income is the closing accrued balance less opening.
        "NSC" => {
            let a = accrued_balance(principal, rate, method, periods, start, fy_opening_close, maturity);
            let b = accrued_balance(principal, rate, method, periods, start, fy_closing_date, maturity);
            (b-a).max(0.0)
        },
        // KVP: accrue the change in annual-compounding balance during the FY.
        // For the standard 115-month / 7.5% issue, use an equivalent rate that reaches
        // the prescribed 2x maturity value exactly at the contractual maturity date.
        "KVP" => {
            let standard_115 = months == 115 && (rate-0.075).abs() < 0.0000001 && method=="compound" && (periods-1.0).abs()<1e-9;
            let balance_at = |date: NaiveDate| -> f64 {
                let date = date.min(maturity);
                if date <= start { return principal; }
                if standard_115 && date >= maturity {
                    principal * 2.0
                } else {
                    accrued_balance(principal,rate,method,periods,start,date,maturity)
                }
            };
            (balance_at(fy_closing_date)-balance_at(fy_opening_close)).max(0.0)
        },
        // SCSS under the mercantile/accrual method: recognize interest as it is earned
        // during the FY, regardless of the quarterly cash payout date.
        // Use simple interest on the deposit principal; payouts are not reinvested.
        "SCSS" => {
            let a = accrued_balance(principal,rate,method,periods,start,fy_opening_close,maturity);
            let b = accrued_balance(principal,rate,method,periods,start,fy_closing_date,maturity);
            (b-a).max(0.0)
        },
        // MIS: simple monthly-payout interest. Interest is earned on principal and paid out monthly, not reinvested.
        "MIS" => {
            let a_date = fy_opening_close.max(start);
            let b_date = fy_closing_date.min(maturity);
            if b_date <= a_date { 0.0 } else { principal * rate * ((b_date - a_date).num_days() as f64) / 365.0 }
        },
        // RD: estimate accrued interest using dated monthly instalments and quarterly-equivalent accumulation.
        // Interest recognized in a FY is the change in account value less instalments paid in that FY.
        "RD" => {
            let monthly = num(v,"monthly_deposit");
            let monthly_rate = if method == "simple" { rate/12.0 } else { (1.0 + rate/periods).powf(periods/12.0) - 1.0 };
            let accrued_at = |at: NaiveDate| -> f64 {
                let mut balance = 0.0; let mut deposits = 0.0;
                for k in 0..months {
                    let due = add_months(start,k);
                    if due >= at || due >= maturity { break; }
                    let mut age_months = 0u32;
                    while add_months(due,age_months+1) <= at && age_months < 1200 { age_months += 1; }
                    balance += if method=="simple" { monthly * (1.0 + rate * age_months as f64 / 12.0) } else { monthly * (1.0+monthly_rate).powf(age_months as f64) };
                    deposits += monthly;
                }
                (balance-deposits).max(0.0)
            };
            (accrued_at(fy_closing_date)-accrued_at(fy_opening_close)).max(0.0)
        },
        _ => 0.0
    }
}
fn calc_one(v: &Value, years_ahead: f64, financial_year: &str) -> CalcResult {
    let typ = strv(v,"scheme_type").to_uppercase(); let name = strv(v,"name");
    let principal = num(v,"principal"); let monthly = num(v,"monthly_deposit"); let rate = num(v,"annual_rate") / 100.0;
    let start = parse_date(&strv(v,"start_date")); let today = Local::now().date_naive();
    let elapsed_days = (today - start).num_days().max(0) as f64;
    let elapsed_years = elapsed_days / 365.2425;
    let term_months = v.get("term_months").and_then(Value::as_f64).unwrap_or(60.0).max(1.0);
    let maturity_date_from_field = strv(v,"maturity_date");
    let periods = compounding_periods(v);
    let method = interest_method(v, &typ);
    let maturity_date = if !maturity_date_from_field.is_empty() { parse_date(&maturity_date_from_field) } else { add_months(start, term_months.round().max(1.0) as u32) };
    let effective_term_years = ((maturity_date - start).num_days().max(0) as f64) / 365.2425;
    let target_years = effective_term_years.max(elapsed_years) + years_ahead.max(0.0);
    let mut extra_total = 0.0; let mut current_extra_value = 0.0; let mut future_extra_value = 0.0;
    if let Some(extras) = v.get("extra_contributions").and_then(Value::as_array) { for e in extras { let amt = num(e,"amount"); let date = parse_date(&strv(e,"date")); let y = ((today-date).num_days().max(0) as f64)/365.2425; let since_start = ((date-start).num_days().max(0) as f64)/365.2425; let remain_to_maturity = (target_years-since_start).max(0.0); extra_total += amt; current_extra_value += amt * (1.0+rate/periods).powf(periods*y); future_extra_value += amt * (1.0+rate/periods).powf(periods*remain_to_maturity); } }
    let (current_value, future_value, contributions, mut assumptions) = if typ == "MIS" {
        (principal + current_extra_value, principal + future_extra_value, principal + extra_total, vec![format!("MIS estimate: monthly payout ≈ principal × annual rate ÷ 12 = {:.2} per month at entered rate.", principal*rate/12.0), "Interest is paid monthly and is not reinvested; maturity principal remains unchanged.".into(), "Post Office MIS has a five-year maturity under the standard scheme; the entered maturity date controls this projection.".into()])
    } else if typ == "SCSS" {
        let quarterly = principal * rate / 4.0; let q_now = (elapsed_years*4.0).floor(); let q_future = (target_years*4.0).floor();
        (principal + current_extra_value, principal + future_extra_value, principal+extra_total, vec![format!("SCSS estimate: quarterly payout ≈ principal × annual rate ÷ 4 = {:.2} per quarter at entered rate.", quarterly), format!("Estimated quarterly periods elapsed: {:.0}; at maturity: {:.0}.", q_now,q_future), "Interest is treated as paid out, not reinvested; payouts are shown as interest earned, not added to principal.".into()])
    } else if typ == "RD" {
        let n_now = (elapsed_years*12.0).floor().max(0.0); let n_future = (target_years*12.0).floor().max(0.0);
        let fv_rd = |n:f64| -> f64 { if monthly <= 0.0 { if method=="simple" { principal*(1.0+rate*n/12.0) } else { principal*(1.0+rate/periods).powf(periods*n/12.0) } } else { let r = if method=="simple" { rate/12.0 } else { (1.0+rate/periods).powf(periods/12.0)-1.0 }; if method=="simple" { monthly * (n + rate/12.0*n*(n-1.0)/2.0) } else if r.abs()<1e-12 { monthly*n } else { monthly*((1.0+r).powf(n)-1.0)/r } } };
        (fv_rd(n_now)+current_extra_value, fv_rd(n_future)+future_extra_value, principal+monthly*n_future+extra_total, vec!["RD estimate: monthly deposits are accumulated using an equivalent monthly rate derived from the selected compounding frequency.".into(), "Actual Post Office/bank RD maturity can differ due to deposit dates, missed/late instalments, and institution-specific rounding.".into()])
    } else {
        let current_base = accrued_balance(principal, rate, method, periods, start, today, maturity_date);
        let future_base = accrued_balance(principal, rate, method, periods, start, maturity_date, maturity_date);
        let mut c = current_base + current_extra_value; let mut f = future_base + future_extra_value;
        if typ == "KVP" && (term_months.round() as u32) == 115 && (rate-0.075).abs() < 0.0000001 && method=="compound" && (periods-1.0).abs()<1e-9 {
            f = principal * 2.0 + future_extra_value;
        }
        let mut calc_assumptions = Vec::new();
        calc_assumptions.push(if method=="simple" { "Simple interest accrues linearly by elapsed days using a 365-day year; no interest is capitalized.".into() } else { format!("Compound interest: accrue linearly within each selected compounding period, then capitalize the full period interest at its boundary; frequency: {}.",strv(v,"compounding")) });
        calc_assumptions.push("Dated extra contributions are compounded from their recorded dates; this is an estimate and does not model every product-specific rule.".into());
        if monthly > 0.0 { let n1=(elapsed_years*12.0).floor(); let n2=(target_years*12.0).floor(); let r=if method=="simple" {rate/12.0} else {(1.0+rate/periods).powf(periods/12.0)-1.0}; let accum=|n:f64| if r.abs()<1e-12 {monthly*n} else {monthly*((1.0+r).powf(n)-1.0)/r}; c+=accum(n1); f+=accum(n2); }
        (c.max(0.0),f.max(0.0),principal+extra_total+monthly*(elapsed_years*12.0).floor(),calc_assumptions)
    };
    let current_interest = if (typ == "SCSS" || typ == "MIS") && method=="simple" { principal * rate * (elapsed_days / 365.0).min(effective_term_years.max(0.0)) } else { (current_value - principal - extra_total - monthly*(elapsed_years*12.0).floor()).max(0.0) };
    let future_contributions = principal + extra_total + monthly*(target_years*12.0).floor();
    let future_interest = if (typ == "SCSS" || typ == "MIS") && method=="simple" { principal * rate * effective_term_years } else { (future_value - future_contributions).max(0.0) };
    let current_tax = 0.0; let future_tax = 0.0;
    assumptions.push(format!("FY {financial_year} interest income is calculated from the scheme accrual schedule, not by spreading total maturity interest evenly over the term."));
    if typ == "NSC" { assumptions.push("NSC accrues interest linearly by elapsed days within each certificate year; the full annual interest is capitalized on each certificate anniversary. FY interest is the change in accrued balance between FY opening and closing dates. Gross interest is shown before any potentially applicable deduction.".into()); }
    if typ == "MIS" { assumptions.push("MIS interest is treated as monthly cash payout and therefore is not capitalized into maturity principal. Gross interest is shown as accrued income.".into()); }
    if typ == "RD" { assumptions.push("RD FY accrual uses monthly instalments on the opening-date day-of-month and a monthly-equivalent rate derived from quarterly compounding; actual Post Office/bank deposit cut-offs and rounding can differ.".into()); }
    if typ == "FD" { assumptions.push("FD FY accrual uses the selected compounding frequency and actual calendar-day overlap on a 365-day basis; bank-specific day-count and payout rules may differ.".into()); }
    CalcResult { id:strv(v,"id"), name, scheme_type:typ, principal, contributions, current_value, current_interest, future_value, future_interest, current_tax, future_tax, current_net_value:current_value, future_net_value:future_value, current_net_gain:current_interest, future_net_gain:future_interest, financial_year_interest: scheme_fy_interest(v, financial_year), assumptions }
}
#[tauri::command]
async fn calculate(req: CalcRequest) -> Result<Value, String> {
    let years = req.years_ahead.unwrap_or(5.0).clamp(0.0,100.0);
    let fy = req.financial_year.unwrap_or_else(|| { let d=Local::now().date_naive(); let y=if d.month()>=4 {d.year()} else {d.year()-1}; format!("{}-{:02}",y,(y+1)%100) });
    if let Some(v)=req.investment { return Ok(json!(calc_one(&v,years,&fy))); }
    let results: Vec<CalcResult> = req.investments.unwrap_or_default().iter().map(|v|calc_one(v,years,&fy)).collect();
    let sum = |f: fn(&CalcResult)->f64| results.iter().map(f).sum::<f64>();
    Ok(json!({"years_ahead":years,"items":results,"totals":{"principal":sum(|x|x.principal),"current_value":sum(|x|x.current_value),"current_interest":sum(|x|x.current_interest),"current_tax":sum(|x|x.current_tax),"current_net_value":sum(|x|x.current_net_value),"current_net_gain":sum(|x|x.current_net_gain),"future_value":sum(|x|x.future_value),"future_interest":sum(|x|x.future_interest),"future_tax":sum(|x|x.future_tax),"future_net_value":sum(|x|x.future_net_value),"future_net_gain":sum(|x|x.future_net_gain)}}))
}
#[derive(Deserialize)]
struct ReminderEmailRequest {
    smtp: Value,
    receivers: Vec<String>,
    subject: String,
    body: String,
}

#[tauri::command]
async fn send_reminder(payload: ReminderEmailRequest) -> Result<Value, String> {
    let smtp = payload.smtp;
    let user = strv(&smtp, "email").trim().to_string();
    let password = strv(&smtp, "password");
    let host = strv(&smtp, "host").trim().to_string();
    let port = smtp.get("port").and_then(Value::as_u64).unwrap_or(587);
    let tls = smtp.get("tls").and_then(Value::as_bool).unwrap_or(true);
    let receivers: Vec<String> = payload.receivers.iter()
        .map(|address| address.trim().to_string())
        .filter(|address| !address.is_empty())
        .collect();

    if user.is_empty() || !user.contains('@') || password.is_empty() || host.is_empty() || receivers.is_empty() {
        return Err("Sender email, SMTP password, SMTP host and at least one valid receiver are required".into());
    }
    if !(1..=65535).contains(&port) {
        return Err("SMTP port must be between 1 and 65535".into());
    }

    #[cfg(target_os = "windows")]
    {
        // Use environment variables instead of embedding credentials or message text
        // in the PowerShell command line. Force terminating errors so SMTP failures
        // are reliably returned to the frontend with their real diagnostic.
        let receivers = receivers.join(";");
        let script = r#"
$ErrorActionPreference = 'Stop'
try {
    $to = @($env:SFT_SMTP_TO -split '[;,]' | ForEach-Object { $_.Trim() } | Where-Object { $_ -ne '' })
    if ($to.Count -eq 0) { throw 'No recipient email address was supplied.' }
    $securePassword = ConvertTo-SecureString $env:SFT_SMTP_PASSWORD -AsPlainText -Force
    $credential = New-Object System.Management.Automation.PSCredential($env:SFT_SMTP_USER, $securePassword)
    $mailArgs = @{
        From = $env:SFT_SMTP_USER
        To = $to
        Subject = $env:SFT_SMTP_SUBJECT
        Body = $env:SFT_SMTP_BODY
        SmtpServer = $env:SFT_SMTP_HOST
        Port = [int]$env:SFT_SMTP_PORT
        Credential = $credential
        ErrorAction = 'Stop'
    }
    if ($env:SFT_SMTP_TLS -eq 'true') {
        [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
        $mailArgs.UseSsl = $true
    }
    Send-MailMessage @mailArgs
    [Console]::Out.WriteLine('SMTP_SENT_TO=' + ($to -join ', '))
    exit 0
} catch {
    $message = $_.Exception.Message
    if ($_.Exception.InnerException) { $message += ' | Details: ' + $_.Exception.InnerException.Message }
    [Console]::Error.WriteLine($message)
    exit 1
}
"#;
        let output = Command::new("powershell.exe")
            .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
            .env("SFT_SMTP_USER", &user)
            .env("SFT_SMTP_PASSWORD", &password)
            .env("SFT_SMTP_HOST", &host)
            .env("SFT_SMTP_PORT", port.to_string())
            .env("SFT_SMTP_TO", receivers)
            .env("SFT_SMTP_SUBJECT", &payload.subject)
            .env("SFT_SMTP_BODY", &payload.body)
            .env("SFT_SMTP_TLS", if tls { "true" } else { "false" })
            .output()
            .map_err(|error| format!("Could not start Windows PowerShell for SMTP email: {error}"))?;

        if output.status.success() {
            return Ok(json!({ "ok": true, "sent_to": payload.receivers }));
        }

        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let detail = if !stderr.is_empty() {
            stderr
        } else if !stdout.is_empty() {
            stdout
        } else {
            "PowerShell returned no diagnostic text. Check the SMTP host, port, TLS setting, credentials and network connection.".to_string()
        };
        let code = output.status.code().map(|value| value.to_string()).unwrap_or_else(|| "unknown".into());
        Err(format!("SMTP send failed (PowerShell exit code {code}): {detail}"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (port, tls, receivers);
        Err("SMTP reminder sending is available in Windows desktop builds only.".into())
    }
}
#[tauri::command]
async fn export_state(ctx: tauri::State<'_, AppCtx>) -> Result<Value, String> { serde_json::to_value(ctx.state.read().await.clone()).map_err(|e| e.to_string()) }

#[tauri::command]
async fn reset_all_data(ctx: tauri::State<'_, AppCtx>) -> Result<Value, String> {
    let fresh = AppState::default();
    persist(ctx.inner(), &fresh).await?;
    let mut state = ctx.state.write().await;
    *state = fresh;
    ctx.keep_active.store(false, Ordering::Relaxed);
    Ok(json!({"ok": true}))
}
#[tauri::command]
async fn export_excel_to_downloads(payload: Value) -> Result<Value, String> {
    let content = match payload.get("content").and_then(Value::as_str) {
        Some(value) if !value.trim().is_empty() => value,
        _ => return Err("Workbook content is missing".into()),
    };
    let requested_name = payload.get("filename").and_then(Value::as_str).unwrap_or("Smart-Finance-Projections.xls");
    let safe_name: String = requested_name.chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') { c } else { '_' }).collect();
    let filename = if safe_name.to_ascii_lowercase().ends_with(".xls") { safe_name } else { format!("{safe_name}.xls") };
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(PathBuf::from));
    let folder = match home {
        Some(home) => home.join("Downloads"),
        None => return Err("Could not locate the user Downloads folder".into()),
    };
    if let Err(e) = tokio::fs::create_dir_all(&folder).await {
        return Err(format!("Could not create Downloads folder: {e}"));
    }
    let path = folder.join(filename);
    if let Err(e) = tokio::fs::write(&path, content.as_bytes()).await {
        return Err(format!("Could not save Excel workbook: {e}"));
    }
    #[cfg(target_os = "windows")]
    let folder_opened = Command::new("explorer.exe").arg(&folder).spawn().is_ok();
    #[cfg(target_os = "macos")]
    let folder_opened = Command::new("open").arg(&folder).spawn().is_ok();
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    let folder_opened = Command::new("xdg-open").arg(&folder).spawn().is_ok();
    Ok(json!({"ok": true, "path": path.to_string_lossy(), "folder": folder.to_string_lossy(), "folder_opened": folder_opened}))
}

#[tauri::command]
async fn export_backup_to_file(ctx: tauri::State<'_, AppCtx>) -> Result<Value, String> {
    let state = ctx.state.read().await.clone();
    let backup = json!({
        "backup_format": "smart-finance-tracker",
        "backup_version": 1,
        "app_version": env!("CARGO_PKG_VERSION"),
        "exported_at": Utc::now().to_rfc3339(),
        "data": state,
    });
    let serialized = serde_json::to_vec_pretty(&backup).map_err(|e| e.to_string())?;
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from).or_else(|| std::env::var_os("HOME").map(PathBuf::from));
    let folder = home.map(|h| h.join("Downloads")).filter(|p| p.is_dir()).unwrap_or_else(|| ctx.file.parent().unwrap_or_else(|| std::path::Path::new(".")).to_path_buf());
    let stamp = Utc::now().format("%Y%m%d-%H%M%S-%3f");
    let path = folder.join(format!("smart-finance-backup-{stamp}.json"));
    tokio::fs::write(&path, serialized).await.map_err(|e| format!("Could not write backup: {e}"))?;
    #[cfg(target_os = "windows")]
    let folder_opened = Command::new("explorer.exe").arg(folder.as_os_str()).spawn().is_ok();
    #[cfg(target_os = "macos")]
    let folder_opened = Command::new("open").arg(folder.as_os_str()).spawn().is_ok();
    #[cfg(all(not(target_os = "windows"), not(target_os = "macos")))]
    let folder_opened = Command::new("xdg-open").arg(folder.as_os_str()).spawn().is_ok();
    Ok(json!({"ok": true, "path": path.to_string_lossy(), "folder": folder.to_string_lossy(), "folder_opened": folder_opened}))
}
fn validate_import(state: &AppState) -> Result<(), String> {
    fn validate_ids(items: &[Value], label: &str) -> Result<(), String> {
        let mut seen = std::collections::HashSet::new();
        for (index, item) in items.iter().enumerate() {
            if !item.is_object() { return Err(format!("{label} record {} is not a JSON object", index + 1)); }
            let record_id = strv(item, "id");
            if record_id.trim().is_empty() { return Err(format!("{label} record {} is missing its ID", index + 1)); }
            if !seen.insert(record_id) { return Err(format!("Duplicate ID found in {label}")); }
        }
        Ok(())
    }
    validate_ids(&state.users, "People")?;
    validate_ids(&state.investments, "Investments")?;
    validate_ids(&state.custom_schemes, "Custom schemes")?;
    let user_ids: std::collections::HashSet<String> = state.users.iter().map(|u| strv(u, "id")).collect();
    for investment in &state.investments {
        let user_id = strv(investment, "user_id");
        if user_id.is_empty() || !user_ids.contains(&user_id) {
            return Err(format!("Investment '{}' refers to a person that is missing from this backup", strv(investment, "name")));
        }
    }
    if !state.settings.is_object() { return Err("Backup settings must be a JSON object".into()); }
    Ok(())
}
#[tauri::command]
async fn import_state(ctx: tauri::State<'_, AppCtx>, payload: Value) -> Result<Value, String> {
    let data = if payload.get("backup_format").and_then(Value::as_str) == Some("smart-finance-tracker") {
        let version = payload.get("backup_version").and_then(Value::as_u64).unwrap_or(0);
        if version == 0 || version > 1 {
            return Err(format!("Unsupported backup version: {version}"));
        }
        match payload.get("data") {
            Some(data) => data.clone(),
            None => return Err("Backup data section is missing".into()),
        }
    } else {
        // Backward compatibility: accept the original v0.2–v0.3 plain JSON shape.
        payload
    };
    let mut incoming: AppState = match serde_json::from_value(data) {
        Ok(value) => value,
        Err(e) => return Err(format!("Invalid or incomplete backup: {e}")),
    };
    for collection in [&mut incoming.users, &mut incoming.investments, &mut incoming.custom_schemes] {
        let mut ids = std::collections::HashSet::new();
        for record in collection.iter_mut() {
            let current = strv(record, "id");
            if current.trim().is_empty() || !ids.insert(current.clone()) {
                let new_id = id();
                record["id"] = json!(new_id.clone());
                ids.insert(new_id);
            }
        }
    }
    if let Err(e) = validate_import(&incoming) {
        return Err(e);
    }
    let mut current = ctx.state.write().await;
    match persist(ctx.inner(), &incoming).await {
        Ok(()) => {
            let counts = json!({"people": incoming.users.len(), "investments": incoming.investments.len(), "custom_schemes": incoming.custom_schemes.len()});
            let keep_active = incoming.settings.get("keep_active").and_then(Value::as_bool).unwrap_or(false);
            ctx.keep_active.store(keep_active, Ordering::Relaxed);
            *current = incoming;
            Ok(json!({"ok": true, "counts": counts}))
        },
        Err(e) => Err(e),
    }
}

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let app_handle = app.handle().clone();
            let data_dir = app_handle.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            let file = data_dir.join("data.json");
            let initial = match std::fs::read(&file) {
                Ok(bytes) => serde_json::from_slice::<AppState>(&bytes).unwrap_or_default(),
                Err(_) => AppState::default(),
            };
            let keep_active_initial = initial.settings.get("keep_active").and_then(Value::as_bool).unwrap_or(false);
            let ctx = AppCtx { file, state: Arc::new(RwLock::new(initial)), keep_active: Arc::new(AtomicBool::new(keep_active_initial)) };
            app.manage(ctx);

            let exit_item = MenuItem::with_id(app, "exit", "Exit", true, None::<&str>)?;
            let show_item = MenuItem::with_id(app, "show", "Open FinTrack", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show_item, &exit_item])?;
            TrayIconBuilder::new().menu(&menu).tooltip("FinTrack").on_menu_event(|app, event| {
                match event.id().as_ref() {
                    "exit" => app.exit(0),
                    "show" => { if let Some(window) = app.get_webview_window("main") { let _ = window.show(); let _ = window.set_focus(); } },
                    _ => {}
                }
            }).build(app)?;

            if let Some(window) = app.get_webview_window("main") {
                let app_handle = app.handle().clone();
                window.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        let keep = app_handle.state::<AppCtx>().keep_active.load(Ordering::Relaxed);
                        if keep {
                            api.prevent_close();
                            if let Some(w) = app_handle.get_webview_window("main") { let _ = w.hide(); }
                        }
                    }
                });
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            save_settings,
            save_user,
            delete_user,
            save_investment,
            delete_investment,
            save_custom_scheme,
            delete_custom_scheme,
            calculate,
            send_reminder,
            export_state,
            reset_all_data,
            export_backup_to_file,
            export_excel_to_downloads,
            import_state,
        ])
        .run(tauri::generate_context!())
        .expect("error while running FinTrack");
}

#[cfg(test)]
mod calculation_tests {
    use super::*;
    use serde_json::json;

    fn investment(kind: &str, principal: f64, monthly: f64, rate: f64, months: u32) -> Value {
        json!({
            "id":"test", "name":"Test", "scheme_type":kind,
            "start_date":"2026-10-31", "principal":principal,
            "monthly_deposit":monthly, "annual_rate":rate,
            "term_months":months,
            "compounding": if kind=="NSC" || kind=="KVP" {"annually"} else {"quarterly"},
            "interest_method": if kind=="SCSS" {"simple"} else {"compound"}
        })
    }
    #[test]
    fn financial_year_interest_uses_scheme_schedule() {
        let fy="2026-27";
        let fd=scheme_fy_interest(&investment("FD",100000.0,0.0,7.0,60),fy);
        let nsc=scheme_fy_interest(&investment("NSC",100000.0,0.0,7.7,60),fy);
        let kvp=scheme_fy_interest(&investment("KVP",100000.0,0.0,7.5,115),fy);
        let scss=scheme_fy_interest(&investment("SCSS",100000.0,0.0,8.2,60),fy);
        let rd=scheme_fy_interest(&investment("RD",0.0,1000.0,6.7,60),fy);
        assert!(fd>0.0, "FD {fd}");
        assert!((nsc-3185.4794520548).abs()<0.05, "NSC {nsc}");
        let nsc_next=scheme_fy_interest(&investment("NSC",100000.0,0.0,7.7,60),"2027-28");
        assert!((nsc_next-7958.57).abs()<0.10, "NSC FY 2027-28 {nsc_next}");
        assert!(kvp>0.0, "KVP {kvp}");
        assert!((scss-3392.3287671233).abs()<0.02, "SCSS {scss}");
        assert!((rd-83.91).abs()<0.05, "RD {rd}");
        // SCSS mercantile accrual is earned daily, even when the quarter's cash payout is later.
        let scss_later_fy=scheme_fy_interest(&investment("SCSS",100000.0,0.0,8.2,60),"2027-28");
        assert!((scss_later_fy-(100000.0*0.082*365.0/365.0)).abs()<0.02, "SCSS full FY accrual {scss_later_fy}");
        let kvp_result=calc_one(&investment("KVP",100000.0,0.0,7.5,115),0.0,fy);
        assert!((kvp_result.future_value-200000.0).abs()<0.01, "KVP maturity {}",kvp_result.future_value);
    }
    #[test]
    fn interest_method_and_frequency_change_fy_accrual() {
        let mut simple_fd=investment("FD",100000.0,0.0,7.0,60);
        simple_fd["interest_method"] = json!("simple");
        let simple=scheme_fy_interest(&simple_fd,"2026-27");
        let mut annual_fd=investment("FD",100000.0,0.0,7.0,60);
        annual_fd["compounding"] = json!("annually");
        let annual=scheme_fy_interest(&annual_fd,"2026-27");
        let quarterly=scheme_fy_interest(&investment("FD",100000.0,0.0,7.0,60),"2026-27");
        assert!(simple>0.0 && annual>0.0 && quarterly>0.0);
        assert!((simple-100000.0*0.07*151.0/365.0).abs()<0.01);
        assert!((annual-quarterly).abs()>0.01, "frequency should affect compound accrual");
    }
}
