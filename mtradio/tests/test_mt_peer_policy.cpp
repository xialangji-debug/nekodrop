// SPDX-License-Identifier: GPL-2.0-only
#include "mt_peer_policy.h"

#undef NDEBUG
#include <cassert>
#include <cstdio>
#include <string>
#include <vector>

namespace {

void test_parse_scan_command() {
  std::vector<uint8_t> ssid;

  assert(mt_policy::parse_scan_command("scan", ssid) == mt_policy::ScanCommand::Foreground);
  assert(ssid.empty());

  assert(mt_policy::parse_scan_command("scan 486f6d65", ssid) == mt_policy::ScanCommand::Foreground);
  assert((std::string(ssid.begin(), ssid.end()) == "Home"));

  // "scan-bg" shares the "scan" prefix and must route to Background, never Foreground.
  assert(mt_policy::parse_scan_command("scan-bg", ssid) == mt_policy::ScanCommand::Background);
  assert(ssid.empty());

  assert(mt_policy::parse_scan_command("scan-bg 43616665", ssid) == mt_policy::ScanCommand::Background);
  assert((std::string(ssid.begin(), ssid.end()) == "Cafe"));

  assert(mt_policy::parse_scan_command("scanfoo", ssid) == mt_policy::ScanCommand::None);
  assert(mt_policy::parse_scan_command("scan-bgx", ssid) == mt_policy::ScanCommand::None);
  assert(mt_policy::parse_scan_command("quit", ssid) == mt_policy::ScanCommand::None);
  assert(mt_policy::parse_scan_command("", ssid) == mt_policy::ScanCommand::None);
}

void test_peer_idle_no_underflow() {
  // Exact regression: maintain_peers() captures t before recover_stalled_peers();
  // during the ~57 ms drain poll, on_rx() advances last_active_us past t.
  const uint64_t stale_t = 100000000ull;
  const uint64_t newer_rx = stale_t + 57000ull;
  assert(!mt_policy::peer_idle_expired(newer_rx, stale_t));
  assert(!mt_policy::elapsed_at_least(stale_t, newer_rx, 1ull));

  // Never evict when last_active_us is unset (0).
  assert(!mt_policy::peer_idle_expired(0, 90000000ull));

  // Boundary around the 45 s idle eviction threshold.
  const uint64_t base = 50000000ull;
  assert(!mt_policy::peer_idle_expired(base, base));
  assert(!mt_policy::peer_idle_expired(base, base + mt_policy::kPeerIdleEvictUs - 1ull));
  assert(mt_policy::peer_idle_expired(base, base + mt_policy::kPeerIdleEvictUs));
}

void test_sta_add_retry_backoff() {
  mt_policy::StaAddRetry retry;
  assert(retry.fail_count == 0);
  assert(retry.can_retry(0));

  uint64_t t = 10000000ull;
  retry.note_failed(t);
  assert(retry.fail_count == 1);
  assert(retry.cooldown_us() == 500000ull);
  assert(!retry.can_retry(t + 499999ull));
  assert(retry.can_retry(t + 500000ull));

  t += 500000ull;
  retry.note_failed(t);
  assert(retry.fail_count == 2);
  assert(retry.cooldown_us() == 1000000ull);
  assert(!retry.can_retry(t + 999999ull));
  assert(retry.can_retry(t + 1000000ull));

  t += 1000000ull;
  retry.note_failed(t);
  assert(retry.cooldown_us() == 2000000ull);

  t += 2000000ull;
  retry.note_failed(t);
  assert(retry.fail_count == 4);
  assert(retry.cooldown_us() == 4000000ull);
  assert(retry.can_retry(t + 4000000ull));

  // 5th failure hits the 5 s fast cap.
  t += 4000000ull;
  retry.note_failed(t);
  assert(retry.fail_count == 5);
  assert(retry.cooldown_us() == mt_policy::kStaAddRetryMaxUs);
  assert(!retry.in_slow_backoff());
  assert(retry.can_retry(t + mt_policy::kStaAddRetryMaxUs));

  // 6th failure steps down to a low-frequency 30 s retry cadence so a transient
  // outage can still heal without hammering the main loop on broken STAs.
  t += mt_policy::kStaAddRetryMaxUs;
  retry.note_failed(t);
  assert(retry.fail_count == mt_policy::kStaAddRetrySlowThreshold);
  assert(retry.in_slow_backoff());
  assert(retry.cooldown_us() == mt_policy::kStaAddRetrySlowUs);
  assert(!retry.can_retry(t + mt_policy::kStaAddRetrySlowUs - 1ull));
  assert(retry.can_retry(t + mt_policy::kStaAddRetrySlowUs));

  // Repeated failures stay at the 30 s cadence without overflowing fail_count.
  t += mt_policy::kStaAddRetrySlowUs;
  retry.note_failed(t);
  assert(retry.fail_count == mt_policy::kStaAddRetrySlowThreshold);
  assert(retry.cooldown_us() == mt_policy::kStaAddRetrySlowUs);
  assert(retry.can_retry(t + mt_policy::kStaAddRetrySlowUs));

  // Recovery clears backoff immediately.
  retry.note_ok();
  assert(retry.fail_count == 0);
  assert(retry.retry_after_us == 0);
  assert(!retry.in_slow_backoff());
  assert(retry.can_retry(0));
}

void test_bg_scan_yield_policy() {
  const uint64_t t = 100000000ull;

  // Idle radio with no prior AWDL data allows background scan.
  assert(!mt_policy::awdl_busy_for_bg_scan(t, 0, false, 0, 0));

  // Queued unicast TX, inflight unicast frames, or retries force yield.
  assert(mt_policy::awdl_busy_for_bg_scan(t, 0, true, 0, 0));
  assert(mt_policy::awdl_busy_for_bg_scan(t, 0, false, 1, 0));
  assert(mt_policy::awdl_busy_for_bg_scan(t, 0, false, 0, 1));

  // Recent AWDL data within 10 s quiet window forces yield.
  assert(mt_policy::awdl_busy_for_bg_scan(t, t - mt_policy::kBgScanQuietUs + 1ull, false, 0, 0));
  assert(!mt_policy::awdl_busy_for_bg_scan(t, t - mt_policy::kBgScanQuietUs, false, 0, 0));

  // Clock / ordering skew (last_awdl_data_us > now_us) must stay busy rather than underflow.
  assert(mt_policy::awdl_busy_for_bg_scan(t, t + 5000ull, false, 0, 0));
}

} // namespace

int main() {
  test_parse_scan_command();
  test_peer_idle_no_underflow();
  test_sta_add_retry_backoff();
  test_bg_scan_yield_policy();
  std::printf("test-mt-peer-policy: all tests passed\n");
  return 0;
}
