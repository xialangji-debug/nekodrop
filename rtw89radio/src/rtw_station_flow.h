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
