# Hardware Subsidy Program & Transparency Log

English · [简体中文](SPONSOR.zh-CN.md) · [Back to README](../README.md)

Porting and validating Wi-Fi drivers for nekodrop requires real hardware across many vendors and chip revisions — far more cards than a single maintainer owns. Under this voluntary sponsorship program, **the maintainer dedicates incoming community sponsorships primarily to subsidizing Wi-Fi card purchases for contributors who port, fix, and test adapters on real Windows hardware**, with all income and payouts logged publicly on this page.

- **Buy Me a Coffee (Global)**: https://buymeacoffee.com/nanohana
- **Afdian 爱发电 (China / WeChat Pay & Alipay)**: https://afdian.com/a/nanohana

---

## 1. Nature of Sponsorship & Priorities

1. **Voluntary creator tips — non-commercial, non-charitable**
   - All sponsorships are voluntary gifts supporting open-source maintenance. They do not constitute charitable fundraising, targeted crowdfunding, an employment or contracting relationship, commercial warranty, or guaranteed feature timelines, and are non-refundable once received.
   - Sponsorships are received via the maintainer's personal creator accounts ([@zheznanohana](https://github.com/zheznanohana)), who handles any platform fees or applicable taxes and voluntarily commits to transparently logging income and hardware subsidies on this page.
2. **Spending priorities**
   - **Priority 1 (Core purpose)**: Subsidize community contributors purchasing target Wi-Fi adapters (plus necessary accessories such as M.2-to-PCIe risers or antennas) to add support for new cards, resolve major regressions, or promote existing cards up the support tiers.
   - **Priority 2 (Surplus only)**: Only when available sponsorship balance exceeds all approved contributor subsidies may surplus be used for maintainer test hardware (uncovered adapters or test devices), code-signing certificates, or essential project infrastructure. Any such expense is announced and logged publicly here as well.

---

## 2. Contributor Hardware Subsidy Process

To ensure limited sponsorship funds avoid duplicate purchases or dead-end chips, hardware subsidies follow a **Pre-approval → Purchase & Develop → Verify & Reimburse** workflow:

### Step 1: Pre-approval (check before buying)
- Open a GitHub Issue (or claim an existing card Issue) detailing:
  1. Target adapter model, chipset, and known PCI ID (see [Card compatibility](COMPATIBILITY.md) and [Card status](CARDS.md));
  2. Estimated purchase cost (including essential accessories and shipping);
  3. Porting plan (reusing an existing backend vs. new port) and available test setup (Windows build + Apple device).
- Once the maintainer verifies that **upstream firmware and an open driver path exist**, **no duplicate claim is active**, and **available sponsorship balance covers the estimate**, the maintainer publicly replies on the Issue with **"Approved + subsidy cap"** to reserve the slot.
- Hardware purchased without prior approval is not guaranteed reimbursement (though the maintainer may grant retroactive reimbursement at discretion if a high-quality PR is merged and surplus balance allows).

### Step 2: Verification & Reimbursement
- **Full actual-cost reimbursement (up to the approved cap)**:
  - A PR is reviewed and merged achieving **two-way AirDrop on real hardware** plus **clean Windows Wi-Fi recovery** (reaching at least `Silver` tier in the README compatibility table, or fixing/promoting an existing `Bronze`/`Silver` card);
  - Accompanied by a redacted diagnostic report, throughput measurements, and relevant documentation updates.
- **Good-faith blocker fallback**:
  - If real-hardware testing reveals a genuine, currently insurmountable firmware or hardware blocker, contributors who deliver thorough, reproducible diagnostic logs, reverse-engineering notes, and a blocker write-up in `docs/` (saving future contributors from hitting the same wall) remain eligible for full or agreed partial hardware reimbursement.
- **Ineligible cases**:
  - Claims with no meaningful code, testing logs, or progress. Reserved slots inactive for more than 30 days without prior extension notice are automatically released.

### Step 3: When Available Balance Is Zero or Insufficient
This program operates strictly on a **pay-as-available, no-overdraft** basis; the maintainer is **under no obligation to pay out of pocket**. If the current sponsorship balance is zero or does not cover the full card price, one of three options is agreed upon upfront on the Issue and logged below:

1. **Add to the adapter wishlist (recommended)**: After confirming technical feasibility, the target card, contributor, and estimated budget are listed in the queue below. **The contributor only purchases the card once general project sponsorships bring the available balance up to the estimate** — zero upfront risk for either side.
2. **Partial subsidy capped at current balance**: If partial balance is available and the contributor is willing to cover the remainder, the Issue explicitly caps the reimbursement at the available balance, settled immediately upon PR verification.
3. **Self-fund first, pro-rata reimbursement queue (no timeline guarantee)**: If contributors choose to buy cards and complete ports before balance is available, once each PR is verified and merged the claim enters the public **Verified / Awaiting Balance** queue. **When multiple verified claims are pending and available balance cannot cover them all in full, payouts are distributed proportionally based on each claim's remaining unpaid approved amount** (for example, if Contributor A has ¥120 unpaid and Contributor B has ¥80 unpaid and ¥100 is available, A receives ¥60 and B receives ¥40; any remaining unpaid balance stays in the queue for future pro-rata rounds until each claim reaches its actual-cost cap). This carries no guaranteed timeline and no personal liability on the maintainer.

### Step 4: Payout & Hardware Ownership
- After verification, the contributor privately shares a redacted purchase receipt (hiding personal address/phone) and payout details. The maintainer reimburses the actual cost (up to the cap) within **7 days** and updates this log.
- **Hardware ownership**: Once reimbursed, **the Wi-Fi card belongs to the contributor** and does not need to be returned. Contributors are encouraged to keep it for future regression testing, or optionally pass it along to another community tester if no longer needed.

---

## 3. Transparency Principles

1. **Open records**: Total net sponsorship income (after platform processing fees), total disbursements, and current available balance are updated regularly on this page whenever new funds arrive or payouts are made.
2. **Traceable payouts**: Every hardware reimbursement links directly to the corresponding GitHub Issue / PR and target adapter model.
3. **Privacy**: Incoming sponsorships are logged in periodic summaries or using the supporter's public platform handle only (never personal payment details). Contact the maintainer anytime to stay anonymous or update your display name.

---

## 4. Transparency Log

> Last updated: `2026-12-22`

### Balance Summary

| Platform / Currency | Net Income | Total Payouts | Available Balance |
|---|---:|---:|---:|
| Afdian (CNY) | `¥140.00` | `¥0.00` | `¥140.00` |
| Buy Me a Coffee (USD) | `$10.00` | `$0.00` | `$10.00` |

### Adapter Wishlist / Active & Pending Queue

| Date | Contributor | Target Card | Budget / Cap | Issue / PR | Status (Wishlist / In Progress / Verified - Awaiting Balance) |
|---|---|---|---:|---|---|
| — | *None yet* | — | — | — | — |

### Income Log

| Date | Platform | Supporter / Note | Net Received | Balance Snapshot |
|---|---|---|---:|---:|
| `2026-12-04` | — | Program initialized | `¥0.00` / `$0.00` | `¥0.00` / `$0.00` |
| `2026-12-06` | Afdian | Community sponsorships summary (as of 2026-12-06) | `+¥45.00` | `¥45.00` |
| `2026-12-06` | Buy Me a Coffee | Community sponsorships summary (as of 2026-12-06) | `+$10.00` | `$10.00` |
| `2026-12-14` | Afdian | Community sponsorships summary (2026-12-07 to 2026-12-14) | `+¥35.00` | `¥80.00` |
| `2026-12-22` | Afdian | Community sponsorships summary (2026-12-15 to 2026-12-22) | `+¥60.00` | `¥140.00` |

### Payout Log

| Date | Currency | Recipient / Purpose | Amount | Issue / PR | Status |
|---|---|---|---:|---|---|
| — | — | *No payouts yet* | — | — | — |

---

*This guide may be updated as the project evolves; all revisions remain publicly visible in Git history.*
