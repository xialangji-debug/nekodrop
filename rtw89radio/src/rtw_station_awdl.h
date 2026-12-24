// SPDX-License-Identifier: GPL-2.0-only
#pragma once

#include "airtime.h"
#include "awdl_schedule.h"
#include "rx_ba_reorder.h"
#include "rtw89_txrx.h"
#include <algorithm>
#include <chrono>

namespace rtw89 {

// The admission decision, the rate capability and the RPQ completion must
// have the same clock origin, even when they are in different source files.
inline uint64_t station_time_us() {
    using Clock = std::chrono::steady_clock;
    static const auto start = Clock::now();
    return static_cast<uint64_t>(std::chrono::duration_cast<std::chrono::microseconds>(
        Clock::now() - start).count());
}

constexpr bool awdl_he80_ready(bool station, unsigned channel, unsigned width, bool rx_ba) {
    return station && (channel == 44 || channel == 149) && width == 80 && rx_ba;
}

// Count actual HE80 BA MPDUs separately from merely offering HE to the peer.
constexpr bool received_he80(const RxDescInfo& d) {
    return !d.crc32_err && !d.icv_err && d.bw == 2 && (d.data_rate >> 8) == 3 &&
           ((d.data_rate >> 5) & 7u) < 2 && (d.data_rate & 31u) <= 11;
}

// RX BA belongs to the AWDL client, not the optional Internet station.
// The experimental radio attaches to 10ec:8922 only. Leave other backends
// (and stock builds of this radio) on their original reorder policy.
inline void configure_awdl_rx(mtk::RxBaReorder& rx) {
    rx.set_deliver_late(true);
    rx.set_bounded_window(true);
}

// Fixed-channel station only. Tag the submission, NOT the later RPQ poll:
// a complete ring of failures can be reported after the peer has left.
class AwdlDrain {
public:
    enum class Phase : uint8_t { Unknown, Interior, Leaving, Returning, Hold };
    struct Slot {
        uint64_t sent = 0;
        uint64_t epoch = 0;
        Phase phase = Phase::Unknown;
        uint32_t left = UINT32_MAX; // Cached time to a real departure, not just the next EAW.
        uint64_t opened = 0; // Exact start of this returning EAW only.
    };
    struct Counters {
        uint64_t leaving = 0, returning = 0, interior = 0, unknown = 0;
        uint64_t drains = 0, recoveries = 0, recovered = 0;
        unsigned max_run = 0, peak = 0;
    } stats;

    void reset() {
        ++epoch_;
        valid_ = false;
        run_ = edge_run_ = middle_run_ = 0;
        recovery_ = middle_at_ = 0;
        clean_ = penalty_ = 0;
        extra_ = until_ = edge_at_ = held_to_ = 0;
    }

    // Keep the shared early/late pause. Reuse the computed slot boundary
    // for the depth decision instead of another division on every MPDU.
    Slot admit(const awdl_sched::PeerSchedule* s, uint64_t now) {
        using namespace awdl_sched;
        if (!s || !s->known() || !s->fresh(now) || !s->eawUS) {
            if (valid_) reset();
            return {now, epoch_, Phase::Unknown};
        }
        if (!valid_ || s->sequenceChanges != sequence_ || s->entryOffset() != offset_ ||
            s->ourChannel != channel_ || s->eawUS != period_ ||
            now < last_ || now - last_ >= kPeerScheduleStaleUS) {
            reset();
            valid_ = true;
            sequence_ = s->sequenceChanges;
            offset_ = s->entryOffset();
            channel_ = s->ourChannel;
            period_ = s->eawUS;
        }
        last_ = now;
        if (s->shouldPause(now)) return {now, epoch_, Phase::Hold};
        uint64_t into = 0;
        const uint32_t entry = s->eawAt(now, &into);
        const auto left = s->presentForSend(entry + 1) ? UINT32_MAX :
            static_cast<uint32_t>((std::min)(s->eawUS - into, uint64_t(UINT32_MAX)));
        if (left <= kPeerDrainEarlyUS) {
            if (now < held_to_) return {now, epoch_, Phase::Hold};
            if (now < until_ && left <= kPeerPauseEarlyUS + extra_) {
                ++stats.drains;
                held_to_ = now + left;
                return {now, epoch_, Phase::Hold};
            }
            return {now, epoch_, Phase::Leaving, left};
        }
        if (into < kPeerDrainEarlyUS && !s->presentForSend(entry - 1))
            return {now, epoch_, Phase::Returning, left, now >= into ? now - into : 0};
        return {now, epoch_, Phase::Interior, left};
    }

    // Only a queued bulk frame blocked by this peer may avoid the 1 ms
    // sleep before a predicted opening. Do not treat expiry as a return.
    static bool opening_soon(const awdl_sched::PeerSchedule* s, uint64_t now) {
        constexpr uint64_t wake_us = 1000;
        return s && now <= UINT64_MAX - wake_us && s->fresh(now + wake_us) &&
               s->shouldPause(now) && !s->shouldPause(now + wake_us);
    }

    // iwx uses nd_agg_depth before filling the hardware ring. Here ACH0
    // also carries station traffic, so limit only AWDL refills at a known
    // departure. Do not cut the middle of a slot or an adjacent home slot.
    // Use the negotiated cap for a stable 9..12 ms horizon: a draining ring
    // must not reopen at full depth just because its pending count fell.
    bool tail_hold(const awdl_sched::PeerSchedule* s, Slot slot,
                   unsigned pending, unsigned cap) const {
        if (!s || !pending || !cap || slot.epoch != epoch_ ||
            (slot.phase != Phase::Leaving && slot.phase != Phase::Interior))
            return false;
        if (slot.left == UINT32_MAX || slot.left > nd_drain_us(cap) ||
            !s->known() || !s->fresh(slot.sent)) return false;
        return pending >= nd_agg_depth(cap, slot.left, 0, 0);
    }

    // Use the same budget during a local loss burst away from the edge.
    // This is an admission cap, not a change to the peer's BA
    // agreement. An expired or refuted schedule never throttles the ring.
    bool pressure_hold(const awdl_sched::PeerSchedule* s, Slot slot,
                       unsigned pending, unsigned cap) const {
        if (!penalty_ || !cap || !pending || slot.epoch != epoch_ ||
            slot.phase == Phase::Unknown || slot.phase == Phase::Hold ||
            slot.sent < recovery_ || slot.sent - recovery_ >= kRecoveryUS ||
            !s || !s->known() || !s->fresh(slot.sent)) return false;
        return pending >= nd_agg_depth(cap, slot.left, penalty_, 0);
    }

    void released(Slot slot, bool ok, bool retry_limit, uint64_t now) {
        if (slot.epoch != epoch_) return;
        note_pressure(slot, ok, retry_limit, now);
        if (ok || !retry_limit) {
            run_ = 0;
            return;
        }
        stats.max_run = (std::max)(stats.max_run, ++run_);
        if (slot.phase == Phase::Returning) ++stats.returning;
        else if (slot.phase == Phase::Interior) ++stats.interior;
        else if (slot.phase != Phase::Leaving) ++stats.unknown;
        else {
            using namespace awdl_sched;
            ++stats.leaving;
            // Three retry-limit failures in one departure band, not three
            // scattered failures. Out-of-order reports share the same band.
            if (now < slot.sent || now - slot.sent >= kPeerScheduleStaleUS) return;
            const auto delta = edge_at_ > slot.sent ? edge_at_ - slot.sent : slot.sent - edge_at_;
            if (!edge_run_ || delta > kPeerDrainEarlyUS - kPeerPauseEarlyUS) {
                edge_at_ = slot.sent;
                edge_run_ = 0;
            }
            if (++edge_run_ >= 3) {
                extra_ = (std::clamp)(now - slot.sent, uint64_t{1000},
                                       kPeerDrainEarlyUS - kPeerPauseEarlyUS);
                until_ = now + kPeerScheduleStaleUS;
            }
        }
    }
    uint64_t extra_us(uint64_t now) const { return now < until_ ? extra_ : 0; }

private:
    void note_pressure(Slot slot, bool ok, bool retry_limit, uint64_t now) {
        if (penalty_ && (now < recovery_ || now - recovery_ >= kRecoveryUS))
            penalty_ = clean_ = 0;
        if (slot.phase != Phase::Interior || now < slot.sent || now - slot.sent >= kRecoveryUS) {
            middle_run_ = 0;
            return;
        }
        // Reports still draining from before the cap cannot prove recovery.
        if (penalty_ && slot.sent >= recovery_) {
            if (!ok) clean_ = 0;
            else if (++clean_ == 16) {
                penalty_ = 0;
                ++stats.recovered;
            }
        }
        if (ok || !retry_limit) {
            middle_run_ = 0;
            return;
        }
        // Anchor a burst to submission times, not to a batch of RPQ reports.
        const auto delta = middle_at_ > slot.sent ? middle_at_ - slot.sent : slot.sent - middle_at_;
        if (!middle_run_ || delta > kBurstUS) {
            middle_at_ = slot.sent;
            middle_run_ = 0;
        }
        ++middle_run_;
        if (middle_run_ != 4 && middle_run_ != 8) return;
        if (!penalty_) {
            recovery_ = now;
            ++stats.recoveries;
        }
        penalty_ = (std::max)(penalty_, middle_run_ / 4);
        clean_ = 0;
    }

    static constexpr uint64_t kRecoveryUS = awdl_sched::kPeerDrainEarlyUS;
    static constexpr uint64_t kBurstUS = kRecoveryUS - awdl_sched::kPeerPauseEarlyUS;
    uint64_t recovery_ = 0, middle_at_ = 0;
    unsigned middle_run_ = 0, penalty_ = 0, clean_ = 0;
    uint64_t epoch_ = 1, last_ = 0, period_ = 0;
    uint64_t edge_at_ = 0, extra_ = 0, until_ = 0, held_to_ = 0;
    unsigned run_ = 0, edge_run_ = 0, sequence_ = 0, offset_ = 0, channel_ = 0;
    bool valid_ = false;
};

// The shared BulkRateControl is still the safe ladder. Only an ACKed,
// aggregated AWDL data stream can borrow its next step. Single frames,
// station data and control frames never use this overlay.
class AwdlRateProbe {
public:
    static constexpr uint16_t kBase = HwRateV1::VhtNss2Mcs0 + awdl::kRateMcs[5];
    static constexpr unsigned kFastStep = 6;
    static constexpr uint16_t kFast = HwRateV1::VhtNss2Mcs0 + awdl::kRateMcs[kFastStep];
    static constexpr unsigned kWarmup = 256, kFirst = 4, kProbes = 16, kCooldown = 2048;
    struct Ticket {
        uint64_t epoch = 0;
        AwdlDrain::Slot slot{};
        uint16_t rate = 0, bytes = 0, depth = 0;
    };
    struct Counters {
        unsigned cap_peak = 0;
        uint64_t base_bytes = 0, fast_bytes = 0, fast_sent = 0, fast_acked = 0, fast_failed = 0;
        uint64_t probes = 0, promoted = 0, backed_off = 0, slower = 0;
        uint64_t return_sent = 0, return_acked = 0;
    } stats;

    void reset() {
        cap_ = 0;
        heard_ = 0;
        penalty_ = 0;
        restart();
    }
    // A later explicit downgrade is authoritative; an HT-only action is not.
    void advertise(uint8_t cap, uint64_t heard) {
        if ((cap >= 8) != (cap_ >= 8) || !fresh(heard)) reset();
        cap_ = cap;
        heard_ = heard;
        stats.cap_peak = (std::max)(stats.cap_peak, unsigned(cap));
    }
    unsigned ceiling(uint64_t now) const { return fresh(now) ? cap_ : 0; }
    bool fast() const { return fast_; }

    // Selecting a descriptor must not spend probe budget until DMA commit.
    Ticket select(const BulkRateControl& base, AwdlDrain::Slot slot, uint16_t size, uint16_t depth) {
        if (base.generation() != generation_) {
            restart(cooldown_);
            generation_ = base.generation();
        }
        if (cap_ && !fresh(slot.sent)) reset();
        // Only four unproven MPDUs, even with 60 free descriptors. Require
        // all four reports before testing the rest of the 16-frame window.
        const auto limit = acked_ < kFirst ? kFirst : kProbes;
        // A promoted stream need not stay at 7 for the whole 9 ms return
        // band. First prove the peer is back with four ACKs at 7 in this
        // exact opening. Never probe at an edge or use last slot's evidence.
        const bool returning = fast_ && slot.phase == AwdlDrain::Phase::Returning &&
            slot.opened && slot.opened == return_start_ && slot.epoch == return_epoch_ &&
            return_clean_ == kFirst && !return_failed_;
        const bool interior = slot.phase == AwdlDrain::Phase::Interior &&
            (fast_ || (clean_ >= kWarmup && sent_ < limit));
        const bool try_fast = base.rate() == kBase && cap_ >= 8 && (interior || returning);
        return {epoch_, slot, try_fast ? kFast : base.rate(), size, depth};
    }

    void submitted(const Ticket& t) {
        if (t.rate != kFast) return;
        ++stats.fast_sent;
        if (t.slot.phase == AwdlDrain::Phase::Returning) ++stats.return_sent;
        if (!fast_ && ++sent_ == 1) ++stats.probes;
    }

    // Return true only for MCS 8: its status must never train the shared
    // MCS 7 ladder, not even after falling back or changing peer.
    bool released(const Ticket& t, bool ok, uint64_t now, bool current) {
        const bool high = t.rate == kFast;
        if (!high && t.rate != kBase) return false;
        if (ok) {
            (high ? stats.fast_bytes : stats.base_bytes) += t.bytes;
            if (high) ++stats.fast_acked;
        } else if (high) ++stats.fast_failed;
        const bool returning = t.slot.phase == AwdlDrain::Phase::Returning;
        if (high && ok && returning) ++stats.return_acked;
        if (!current || t.epoch != epoch_ || ceiling(now) < 8) return high;
        if (returning && fast_) {
            if (t.slot.opened && now >= t.slot.sent && now - t.slot.opened < awdl_sched::kPeerDrainEarlyUS &&
                t.slot.opened >= return_start_) {
                if (return_start_ != t.slot.opened || return_epoch_ != t.slot.epoch) {
                    return_start_ = t.slot.opened;
                    return_epoch_ = t.slot.epoch;
                    return_clean_ = 0;
                    return_failed_ = false;
                }
                if (!ok) return_failed_ = true;
                else if (!high && return_clean_ < kFirst) ++return_clean_;
            }
            if (!high) return false;
            // Count MCS8 losses in the normal fallback window, including
            // delayed reports. Do not train the interior pace on a short slot.
        } else if (t.slot.phase != AwdlDrain::Phase::Interior) return high;
        if (!high) {
            if (fast_ || sent_) return false;
            if (!ok) restart(cooldown_);
            else if (cooldown_) --cooldown_;
            else {
                if (clean_ < kWarmup) ++clean_;
                reference_.add(t, now);
            }
        } else if (!fast_) {
            if (!ok) {
                fallback();
            } else if (++acked_ == kProbes) {
                fast_ = true;
                feedback_ = {};
                feedback_.step = kFastStep;
                ++epoch_;
                ++stats.promoted;
            }
        } else {
            // Use the same Intel window as the base ladder after proving
            // the rate, but bail out after two consecutive exhausted MPDUs.
            // An isolated drop must not cost thousands of good frames.
            // RateLadder clears its streak at the end of each 16-frame
            // window. The two-loss guard must also catch 15/16 and 16/17.
            feedback_.note(ok, true);
            if (feedback_.step != kFastStep || (!ok && last_failed_)) {
                fallback();
                return true;
            }
            last_failed_ = !ok;
            if (!ok || returning) return true;
            sample_.add(t, now);
            if (sample_.count == 512) {
                // Ignore transient stalls. Two full, busy samples at least
                // 10% worse than the reference are enough to stop forcing 8.
                if (reference_.count >= 64 && sample_.slower_than(reference_)) ++slow_;
                else slow_ = penalty_ = 0;
                sample_ = {};
                if (slow_ == 2) {
                    ++stats.slower;
                    fallback();
                }
            }
        }
        return high;
    }

private:
    // Depth-weighted acknowledged bytes per descriptor residence time is
    // a queue service proxy, not file throughput. Compare only busy queues;
    // do not count time between bursts, sleep or peer-away intervals.
    struct Pace {
        uint64_t bytes = 0, us = 0;
        unsigned count = 0;
        void add(const Ticket& t, uint64_t now) {
            if (t.depth < 16 || now <= t.slot.sent || now - t.slot.sent > 15000) return;
            bytes += uint64_t(t.bytes) * t.depth;
            us += now - t.slot.sent;
            ++count;
        }
        bool slower_than(const Pace& ref) const {
            return 10 * bytes * ref.us < 9 * ref.bytes * us;
        }
    };
    bool fresh(uint64_t now) const {
        return now >= heard_ && now - heard_ < awdl_sched::kPeerScheduleStaleUS;
    }
    void restart(unsigned cooldown = 0) {
        ++epoch_;
        clean_ = sent_ = acked_ = slow_ = 0;
        cooldown_ = cooldown;
        fast_ = last_failed_ = return_failed_ = false;
        return_epoch_ = return_start_ = return_clean_ = 0;
        reference_ = sample_ = {};
    }
    void fallback() {
        ++stats.backed_off;
        // Repeatedly rejected trials back off up to 32768 base ACKs. A
        // healthy service window or a different agreement forgives them.
        restart(kCooldown << penalty_);
        if (penalty_ < 4) ++penalty_;
    }

    uint64_t epoch_ = 1, generation_ = 0, heard_ = 0;
    unsigned clean_ = 0, sent_ = 0, acked_ = 0, slow_ = 0, cooldown_ = 0, penalty_ = 0;
    uint64_t return_epoch_ = 0, return_start_ = 0;
    unsigned return_clean_ = 0;
    bool return_failed_ = false;
    uint8_t cap_ = 0;
    bool fast_ = false, last_failed_ = false;
    awdl::RateLadder feedback_{};
    Pace reference_, sample_;
};

} // namespace rtw89
