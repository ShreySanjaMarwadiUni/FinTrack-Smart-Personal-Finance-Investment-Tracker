# Scheme Calculation and Financial-Year Interest Tests — v0.3.5

These are regression cases for the financial-year interest-accrual engine. They calculate gross interest income accrued/earned during the selected FY under the mercantile (accrual) method, before personal tax slabs, deductions, rebates or TDS. They are not a full income-tax return calculation.

## Common test inputs

- Start date: 31 October 2026
- Selected FY: FY 2026-27 (1 April 2026 through 31 March 2027)
- Principal: ₹1,00,000 except RD
- No additional/dated contributions
- Rates and terms: FD 7% / 60 months / quarterly; NSC 7.7% / 60 months / annual; KVP 7.5% / 115 months / annual; SCSS 8.2% / 60 months / quarterly payouts; RD ₹1,000 monthly / 6.7% / 60 months / quarterly-compounded equivalent monthly rate.

## FY 2026-27 expected interest income

| Scheme | Schedule used | Expected gross interest income |
|---|---|---:|
| FD | Linear accrual within the active quarterly period; full quarterly coupon capitalized at the quarter boundary | ₹2,910.11 |
| NSC | Annual coupon accrued linearly over 151 days inside the certificate year; capitalization occurs only on the anniversary | ₹3,185.48 |
| KVP | Accrued balance increase over 151 elapsed days, using 115-month doubling schedule | ₹3,036.48 |
| SCSS | Simple-interest accrual over 151 elapsed days, irrespective of quarterly cash payout date | ₹3,392.33 |
| RD | Six monthly instalments; each is accumulated at equivalent monthly rate `(1 + 0.067/4)^(1/3) - 1`; interest accrued through 31 Mar | ₹83.91 |

### Reproduction formulas

**FD**

`₹1,750 + (₹1,750 × 59/89) = ₹2,910.11` (first quarter: 92 days; second quarter through 31 March: 59 of 89 days)

**NSC**

Mercantile method reports the increase in the annually compounded certificate balance during the FY, even though the certificate does not pay cash interest. For 151 elapsed days: `100000 × 0.077 × (151/365) = ₹3,185.48`. On 31 Oct 2027, the full ₹7,700 first-year coupon is capitalized. In FY 2027-28, the remaining 214 days of the first certificate year earn ₹4,514.52 on ₹1,00,000; after anniversary capitalization, 152 days (Nov 1 through Mar 31, including Feb 29) earn approximately ₹3,444.05 on ₹1,07,700 using the 366-day second certificate-year denominator. Total FY 2027-28 accrual is approximately ₹7,958.57. The app reports gross accrued interest before any potentially eligible Section 80C deduction; eligibility and limits depend on the tax regime and taxpayer.

**KVP**

Mercantile method reports the increase in the KVP balance during the FY. For the standard 115-month / 7.5% example, the tracker uses the equivalent annual rate that reaches exactly 2× principal on the contractual maturity date. The tracker accrues linearly inside each annual certificate period and capitalizes at anniversaries. At the contractual 115-month maturity, the standard issue is reconciled to exactly 2× principal.

**SCSS**

Mercantile accrual recognizes interest as it is earned, not when the quarterly payout is received. For 151 elapsed accrual days from 31 Oct 2026 through 31 Mar 2027: `100000 × 0.082 × 151/365 = ₹3,392.33`. The quarterly cash payment schedule does not move earned interest into a later FY.

**RD**

Equivalent monthly rate: `r = (1 + 0.067/4)^(1/3) − 1`.

For each monthly instalment, calculate its accrued value at the FY boundary using the number of completed monthly periods since its due date. FY interest is the difference in accumulated interest between 1 April and the next 1 April, excluding the new instalments themselves. For the six instalments dated 31 Oct, 30 Nov, 31 Dec, 31 Jan, 28 Feb and 31 Mar, the total is approximately ₹83.91.

## Important tax interpretation

- **FD:** Banks can recognize accrued interest using their own deposit contract, day-count and payout schedule. The tracker uses the entered compounding frequency and a 365-day convention as a transparent estimate.
- **NSC:** Gross interest accrues linearly within each annual certificate period and is capitalized on the certificate anniversary. FY income is the difference between accrued balances at the two 31 March closing dates. Eligible reinvested interest may qualify under Section 80C in the old regime; the app does not calculate the user's available deduction limit or final taxable income after deductions.
- **KVP:** Gross interest is the increase in the accrued balance during the FY. For the standard 115-month / 7.5% example, the balance is interpolated to exactly double at maturity. Verify issue-date-specific terms against the certificate.
- **SCSS:** Under the requested mercantile method, interest is reported in the FY in which it is earned, regardless of the quarterly cash payout date. This tracker accrues simple interest on the principal over the FY overlap using actual calendar days / 365; quarterly payouts are not reinvested.
- **RD:** Monthly instalments are assumed on the opening-date day-of-month, with a monthly-equivalent rate derived from quarterly compounding. Actual Post Office/bank instalment cut-offs, payment timing and rounding may differ.
- The app reports **gross interest income**, not final personal taxable income after slab rates, deductions, rebates or TDS. It does not calculate income tax payable.

Use the institution's account statement/certificate as the authoritative amount. A universal exact figure is not possible for bank FDs/RDs without the institution's specific day-count, deposit schedule, payout option and rounding rules.

## Reference material used for the schedule assumptions

- India Post small-savings scheme overview and stated compounding/payout terms: https://www.indiapost.gov.in/banking-services/savings
- National Savings Institute SCSS payment dates and scheme details: https://www.nsiindia.gov.in/
- Income Tax Department circular on KVP interest being assessed on accrual basis: https://wmstatic-prd.incometaxindia.gov.in/documents/20117/42998/Circular-No-687-dated-19-8-1994_2026-01-13_04-29-51_cf6e23_Unknown.pdf
- Income Tax Department guidance on NSC interest and reinvested interest treatment: https://wm.incometaxindia.gov.in/w/deductions
- SBI SCSS features, including quarterly payment and non-compounding of unclaimed payouts: https://sbi.bank.in/web/personal-banking/investments-deposits/govt-schemes/senior-citizens-savings-scheme

These references establish scheme characteristics; they do not replace the terms on an individual bank/post-office certificate or a taxpayer-specific assessment.


## v0.3.4 — Interest method and frequency controls

The investment form stores `interest_method` as `simple` or `compound`. Compound investments also store `compounding` as `daily`, `monthly`, `quarterly`, `half-yearly`, or `annually`. Simple interest ignores compounding frequency.

Permanent scheme defaults: FD compound/quarterly (indicative bank default), NSC compound/annually, KVP compound/annually, SCSS simple/quarterly payout (cash interest is not reinvested), and RD compound/quarterly. The method and frequency can be changed by the user; projections then follow the selected settings. KVP's special exactly-double maturity rule applies only to 115 months at 7.5% with annual compounding.

Simple interest accrues linearly by elapsed days using a 365-day year. Compound interest accrues linearly inside each selected compounding period and capitalizes the full period coupon only at its boundary. For a compound period, the partial accrual is `(opening period balance × annual rate / periods per year) × (elapsed days in period / actual days in that compounding period)`. FY interest is closing accrued balance at 31 March less the opening accrued balance at the previous 31 March. The investment date is excluded and 31 March is included. For an NSC purchased on 31 Oct 2026, FY 2026-27 includes 151 days (1 Nov 2026 through 31 Mar 2027): `₹1,00,000 × 7.7% × 151/365 = ₹3,185.48`. The annual ₹7,700 coupon is capitalized on 31 Oct 2027. The next FY is leap-year-aware: the annual certificate period containing Feb 29 has 366 days.

RD compounds each monthly deposit from its due date using a monthly-equivalent rate derived from the selected frequency. If Simple is selected, each instalment accrues simple interest for its age in months. This is an estimate; real bank/post-office deposit date and rounding rules may differ.


## v0.3.5 — Linear accrual within periods, capitalization at period boundaries

For compound investments, fractional-period exponential growth is no longer used. The engine accrues a straight-line share of the full period's interest during an incomplete period, then capitalizes the full period interest only when the selected compounding boundary is reached. Current value/current interest are calculated through the PC's local current date using the same engine. Financial-year totals compare the balance at 31 March with the balance at the previous 31 March. This makes anniversary-crossing years and leap-year certificate periods explicit.


## v0.3.6 export/UI note
The dashboard was removed; workspace totals are shown at the top of the People page. Financial-year selection and JSON backup / Excel workbook export are available in Settings. The Excel workbook contains Summary, People, Investments and FY Projections worksheets.
