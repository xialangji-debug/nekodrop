// SPDX-License-Identifier: GPL-2.0-only
#pragma once
#include "rtw8922a.h"
#include "ccmp.h"
#include "sta_device.h"
#include <deque>
#include <vector>

// One owner (radio loop) for firmware commands, TX and station state. Only
// capture() runs inside RX ring processing; it must not call back into the radio.
class RtwStation final : public StaDevice {
public:
    static constexpr uint8_t kMacId = 2, kPort = 1;
    struct Io {
        rtw89::SendH2c send;
        std::function<bool(rtw89::mac::RegisterUpdate)> port;
        std::function<bool()> idle;
        std::function<Rtw8922a::TxResult(std::span<const uint8_t>, bool)> transmit;
        std::function<bool()> room, kick;
        std::function<std::optional<rtw89::Channel>()> channel;
        std::function<rtw89::MacAddress()> awdl;
    };
    explicit RtwStation(Io io) : io_(std::move(io)) {}
    explicit RtwStation(Rtw8922a& device);
    bool sta_join(const StaParams&) override;
    void sta_join_update(const StaParams&) override;
    bool sta_associated(uint16_t aid, uint8_t dtim) override;
    void sta_leave() override;
    const StaParams& sta_params() const override { return params_; }
    bool sta_set_key(bool group, unsigned index, const uint8_t key[16]) override;
    bool sta_set_mfp(bool on) override { return !on; }
    bool sta_set_igtk(unsigned, const uint8_t*, uint64_t) override { return false; }
    bool sta_rate_control() override { return false; } // host-managed, no firmware TLC
    bool sta_tlc() const override { return false; }
    bool sta_add_rx_ba(unsigned, uint16_t, uint16_t) override { return false; }
    bool sta_remove_rx_ba(unsigned) override { return false; }
    int sta_transmit(const uint8_t*, size_t, const TxRate&, bool encrypt) override;
    int sta_transmit_batched(const uint8_t*, size_t, const TxRate&, bool encrypt, bool kick) override;
    bool sta_tx_reports_room() const override { return true; }
    bool sta_tx_has_room() const override { return linked_ && !fatal_ && io_.room(); }
    void sta_kick_tx() override { if (!io_.kick()) fatal_ = true; }
    uint64_t rx_drops() const { return rx_drops_; }
    bool capture(std::span<const uint8_t> frame, int8_t dbm);
    void drain(const std::function<void(const RxFrame&)>& deliver);
    bool fatal() const { return fatal_; }
    bool conflicts(const rtw89::MacAddress&) const;
    static void select_tx_identity(rtw89::TxDescInfo& info) {
        info.mac_id = kMacId;
        info.port = kPort;
    }
private:
    struct Pending { std::vector<uint8_t> frame; int8_t dbm; };
    bool program(uint16_t aid);
    bool tuned(const StaParams&, bool negotiated) const;
    bool send(const rtw89::H2cCommand& command);
    Io io_;
    StaParams params_{};
    bool active_ = false, linked_ = false, role_ = false, port_ = false, fatal_ = false;
    bool negotiated_ = false;
    uint16_t seq_ = 0;
    ccmp::Key ptk_, gtk_[4];
    uint64_t tx_pn_ = 0, rx_pn_[16]{}, group_pn_[4]{};
    std::deque<Pending> pending_;
    uint64_t rx_drops_ = 0;
};

// Firmware ACK waits may drain the same ring as poll_raw. Both queues own
// their bytes; never run the AWDL handler from inside a firmware transaction.
class DeferredAwdl {
    struct Item { rtw89::RxDescInfo desc; std::vector<uint8_t> raw; };
    std::deque<Item> pending_;
    uint64_t drops_ = 0;
public:
    uint64_t drops() const { return drops_; }
    // Return true only for packets retained for the current AWDL client.
    bool capture(RtwStation& sta, bool ready, std::span<const uint8_t> raw,
                 const rtw89::RxDescInfo& desc);
    void discard() { pending_.clear(); }
    void replay(const Rtw8922a::RawRxHandler& receive);
};
