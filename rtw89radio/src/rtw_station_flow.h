// SPDX-License-Identifier: GPL-2.0-only
#pragma once

#include "rtw89_txrx.h"
#include <array>
#include <span>

namespace rtw89 {

// Share ACH0 with AWDL. Count station descriptors until their actual RPQ
// report, not until a doorbell write or an unrelated AWDL completion.
class StationFlow {
public:
    static constexpr unsigned kMaxPending = 8;
    bool room(const TxReleaseTracker& ring) const {
        return pending_ < kMaxPending && ring.next_slot().has_value();
    }
    // Same ACH0 occupancy test as transmit(AggregateBulk). Never pre-empt
    // validation for a missing agreement, or reserve/release a descriptor.
    static bool aggregate_blocked(const TxReleaseTracker& ring, uint16_t limit) {
        return limit != 0 && ring.pending() >= limit;
    }
    static bool bulk(std::span<const uint8_t> frame) {
        // Protected ToDS unicast data only. Keep association, small control
        // traffic and multicast at the original basic rate.
        return frame.size() >= 1000 && frame[0] == 0x08 && (frame[1] & 0x43u) == 0x41u &&
               !(frame[4] & 1u) && !(frame[16] & 1u);
    }
    uint16_t rate() const { return rates_[step_]; }
    void submitted(uint16_t slot, bool adaptive) {
        slots_[slot] = {true, adaptive ? generation_ : 0};
        ++pending_;
    }
    // Called only after TxReleaseTracker validated the report and slot.
    void released(uint16_t slot, bool ok) {
        const auto entry = slots_[slot];
        if (!entry.station) return;
        slots_[slot] = {};
        --pending_;
        if (entry.generation && !ok) ++failures_;
        if (entry.generation != generation_) return;
        // The device fixes the descriptor rate for hardware retries. Use
        // mandatory 5 GHz OFDM rates, and back off on the first failed MPDU.
        // Late completions of a previous step must not move the new one.
        if (!ok) {
            if (step_) --step_;
            clean_ = 0;
            ++generation_;
        } else if (step_ + 1 < rates_.size() && ++clean_ == 32) {
            ++step_;
            clean_ = 0;
            ++generation_;
        }
    }
    void reset_rate() {
        step_ = clean_ = 0;
        ++generation_;
    }
    uint64_t failures() const { return failures_; }
private:
    struct Slot { bool station = false; uint64_t generation = 0; };
    std::array<Slot, TxReleaseTracker::ring_size> slots_{};
    static constexpr std::array<uint16_t, 3> rates_{HwRateV1::Ofdm6, HwRateV1::Ofdm12, HwRateV1::Ofdm24};
    unsigned pending_ = 0, step_ = 0, clean_ = 0;
    uint64_t generation_ = 1, failures_ = 0;
};

// Time from a blocked head-of-line decision to the next poll iteration,
// including useful RX and station work. Not a measure of radio airtime.
struct AwdlWait {
    enum class Reason { None, PeerAway, Full, Recovery, Tail };
    Reason reason = Reason::None;
    uint64_t since = 0, peer_us = 0, full_us = 0, recovery_us = 0, tail_us = 0;

    void block(Reason why, uint64_t now) {
        reason = why;
        since = now;
    }
    void polled(uint64_t now) {
        if (now >= since) {
            if (reason == Reason::PeerAway) peer_us += now - since;
            if (reason == Reason::Full) full_us += now - since;
            if (reason == Reason::Recovery) recovery_us += now - since;
            if (reason == Reason::Tail) tail_us += now - since;
        }
        reason = Reason::None;
    }
};

// Short transfers can end and return the radio before the next 5 s
// report. Flush one numeric sample after a quiet spell, without emitting
// extra radio heartbeats or using discovery traffic to renew this timer.
class AwdlSamples {
public:
    bool due(uint64_t now, uint64_t rx, uint64_t tx, uint64_t acked, bool periodic) {
        if (rx != rx_ || tx != tx_ || acked != acked_) {
            rx_ = rx;
            tx_ = tx;
            acked_ = acked;
            quiet_at_ = now + 350000;
        }
        if (!periodic && (!quiet_at_ || now < quiet_at_ || now < next_)) return false;
        quiet_at_ = 0;
        next_ = now + 750000;
        return true;
    }
private:
    uint64_t rx_ = 0, tx_ = 0, acked_ = 0, quiet_at_ = 0, next_ = 0;
};

// As in mtk_main, yield briefly between bursts instead of taking a 1 ms
// timer hit on every empty poll. Only AWDL data progress renews the window;
// beacons, a full queue or a peer away from the channel must not spin.
class AwdlBurst {
public:
    bool active(uint64_t now, uint64_t rx, uint64_t tx) {
        if (rx != rx_ || tx != tx_) {
            rx_ = rx;
            tx_ = tx;
            until_ = now + 5000;
        }
        return now < until_;
    }
private:
    uint64_t rx_ = 0, tx_ = 0, until_ = 0;
};

} // namespace rtw89
