// SPDX-License-Identifier: GPL-2.0-only
#include "rtw_station.h"
#include "rtw89_radiotap.h"
#include <algorithm>

namespace {
using namespace rtw89::mac;
using rtw89::MacAddress;
constexpr uint8_t id = RtwStation::kMacId, port = RtwStation::kPort;
MacAddress mac(const uint8_t* p) {
    MacAddress m{};
    std::copy_n(p, m.size(), m.begin());
    return m;
}
bool valid(const MacAddress& m) {
    return !(m[0] & 1) && m != MacAddress{} && m != rtw89::kAwdlBssid;
}
// Preserve the shared encoders' other fields and their firmware write masks.
template<size_t N>
void set_field(std::array<uint8_t, N>& bytes, size_t word, uint32_t mask, uint32_t value) {
    for (size_t n = 0; n < 4; ++n) {
        auto& b = bytes.at(word * 4 + n);
        b = static_cast<uint8_t>((b & ~(mask >> (8 * n))) | ((value & mask) >> (8 * n)));
    }
}
auto role(bool remove) {
    auto cmd = build_role_maintain_h2c(id, remove, NetType::NoLink);
    set_field(cmd, 0, 7u << 19, port << 19);
    return cmd;
}
auto join(uint16_t aid) {
    auto cmd = build_join_info_v1_h2c(id, !aid, aid ? NetType::Infra : NetType::NoLink);
    set_field(cmd, 0, 7u << 21, port << 21);
    return cmd;
}
auto cam(const StaParams& p, uint16_t aid, bool present) {
    auto cmd = build_addr_cam_v0_h2c(mac(p.addr), mac(p.bssid), id, present,
                                     aid ? NetType::Infra : NetType::NoLink);
    set_field(cmd, 1, 0xff, id);                  // address CAM 2, not self 0 or AWDL BA 1
    set_field(cmd, 3, 0x3f, port);                // BSSID CAM reference
    set_field(cmd, 8, 0x3f00, (port << 8) | (port << 11)); // port / TSF
    set_field(cmd, 9, 0xfff, aid);
    set_field(cmd, 12, 0xff, port);               // BSSID CAM write index
    return cmd;
}
RegisterUpdate config(bool enabled, bool linked) {
    return {rtw89_regs::R_BE_PORT_CFG_P0 + 0x40u * port, 0xc1cu,
            enabled ? 4u | (linked ? 0x818u : 0u) : 0u};
}
} // namespace

bool RtwStation::send(const rtw89::H2cCommand& command) {
    std::string error;
    if (io_.send(command, error)) return true;
    fatal_ = true; // command may have reached firmware; don't retry this session
    return false;
}

bool RtwStation::tuned(const StaParams& p, bool negotiated) const {
    const auto current = io_.channel();
    const auto expected = rtw89::make_channel(rtw89::Band::Ghz5, p.channel, 0, p.width);
    return !p.he && (p.channel == 44 || p.channel == 149) && expected && current &&
           current->band == expected->band &&
           current->primary == expected->primary && (!negotiated ||
           (current->width_mhz == expected->width_mhz && current->center == expected->center));
}

bool RtwStation::conflicts(const MacAddress& m) const {
    return !valid(m) || m == mac(params_.addr) || m == mac(params_.bssid);
}

bool RtwStation::sta_join(const StaParams& p) {
    if (active_ || fatal_ || !tuned(p, false) || !valid(mac(p.addr)) ||
        !valid(mac(p.bssid)) || mac(p.addr) == mac(p.bssid)) return false;
    params_ = p;
    if (conflicts(io_.awdl())) return false;
    const auto wake = build_macid_pause_sleep_h2c(id, false);
    if (!send({1, 9, 0x28, wake, true, false})) return false;
    const auto add = role(false);
    role_ = true; // even a lost ACK requires a best-effort release
    if (!send({1, 8, 4, add, false, true}) || !program(0)) {
        sta_leave();
        return false;
    }
    active_ = true;
    return true;
}

bool RtwStation::program(uint16_t aid) {
    auto cmac = build_default_cmac_tbl_g7(id, true);
    set_field(cmac, 5, 7, port); // CCTL G7 header precedes W0
    set_field(cmac, 7, 0x80000fffu, 0x80000000u | aid);
    const auto dmac = build_default_dmac_tbl_v2(id);
    const auto link = join(aid);
    const auto address = cam(params_, aid, true);
    if (!send({1, 5, 0x11, cmac, false, true}) ||
        (!aid && !send({1, 5, 0x0c, dmac, false, false})) ||
        !send({1, 8, 0, link, false, true}) || !send({1, 6, 0, address, false, true})) return false;
    port_ = true;
    if (!io_.port(config(true, aid != 0))) fatal_ = true;
    return !fatal_;
}

void RtwStation::sta_join_update(const StaParams& p) {
    negotiated_ = active_ && !linked_ && mac(p.addr) == mac(params_.addr) &&
        mac(p.bssid) == mac(params_.bssid) && p.channel == params_.channel && tuned(p, true);
    if (negotiated_) params_ = p;
}

bool RtwStation::sta_associated(uint16_t wire_aid, uint8_t) {
    // WifiStation forwards the complete Association Response AID field.
    const uint16_t aid = wire_aid & 0x3fff;
    if (!active_ || linked_ || fatal_) return false;
    if (!aid || aid > 2007 || !negotiated_ || !tuned(params_, true) || !program(aid)) {
        sta_leave();
        return false;
    }
    linked_ = true;
    return true;
}

void RtwStation::sta_leave() {
    active_ = linked_ = negotiated_ = false;
    pending_.clear();
    ptk_.clear();
    for (auto& k : gtk_) k.clear();
    std::fill_n(rx_pn_, 16, 0);
    std::fill_n(group_pn_, 4, 0);
    if (role_) {
        if (!io_.idle()) fatal_ = true;
        const auto down = join(0);
        const auto clear = cam(params_, 0, false);
        const auto remove = role(true);
        send({1, 8, 0, down, false, true});
        send({1, 6, 0, clear, false, true});
        send({1, 8, 4, remove, false, true});
        role_ = false;
    }
    if (port_ && !io_.port(config(false, false))) fatal_ = true;
    port_ = false;
}

bool RtwStation::sta_set_key(bool group, unsigned index, const uint8_t key[16]) {
    if (!linked_ || fatal_ || !key || (group ? index > 3 : index != 0)) return false;
    // Keep TX PN monotonic even on key refresh. Reinstalling a key must not
    // reset the RX counters; a fresh join resets them in sta_leave().
    return group ? gtk_[index].set(key) : ptk_.set(key);
}

int RtwStation::sta_transmit(const uint8_t* data, size_t len, const TxRate& rate, bool encrypt) {
    return sta_transmit_batched(data, len, rate, encrypt, true);
}

int RtwStation::sta_transmit_batched(const uint8_t* data, size_t len, const TxRate&, bool encrypt, bool kick) {
    if (!active_ || fatal_ || !data || len < 24 || len > 2400 || !tuned(params_, linked_) ||
        mac(data + 4) != mac(params_.bssid) || mac(data + 10) != mac(params_.addr)) return -1;
    const bool is_data = (data[0] & 0x0c) == 8;
    if (is_data ? (!linked_ || (data[1] & 3) != 1) : ((data[0] & 0x0c) || (data[1] & 3))) return -1;
    std::vector<uint8_t> f(data, data + len);
    seq_ = (seq_ + 1) & 0xfff;
    f[22] = static_cast<uint8_t>((f[22] & 15) | (seq_ << 4));
    f[23] = static_cast<uint8_t>(seq_ >> 4);
    if (encrypt) {
        if (!is_data || !ptk_.valid() || tx_pn_ >= 0xffffffffffffULL) return -1;
        std::vector<uint8_t> sealed;
        f[1] &= 0xbfu;
        if (!ptk_.seal(f.data(), f.size(), ++tx_pn_, 0, sealed)) return -1;
        f.swap(sealed);
    } else if (f[1] & 0x40) return -1;
    const auto result = io_.transmit(f, kick);
    if (result == Rtw8922a::TxResult::Failed) fatal_ = true;
    return result == Rtw8922a::TxResult::Submitted ? 0 : -1;
}

bool RtwStation::capture(std::span<const uint8_t> f, int8_t dbm) {
    if (f.size() < 10 || !valid(mac(params_.addr))) return false;
    const bool ours = mac(f.data() + 4) == mac(params_.addr);
    if (f.size() < 24) return ours;
    if ((f[0] & 0x0c) == 4) return ours; // control frames have no address 3
    const bool from_ap = mac(f.data() + 10) == mac(params_.bssid);
    const bool data = (f[0] & 0x0c) == 8;
    // Never give infrastructure traffic, including unrelated unicast and
    // reflected ToDS frames, to the AWDL client.
    if (!from_ap) return ours || (data && (f[1] & 3)) || mac(f.data() + 16) == mac(params_.bssid);
    if (!active_ || fatal_ || (!ours && !(f[4] & 1)) || f.size() > 4096) return true;
    if (data ? ((f[1] & 3) != 2) : ((f[0] & 0x0c) || (f[1] & 3) || mac(f.data() + 16) != mac(params_.bssid)))
        return true;
    if (pending_.size() >= 256) { ++rx_drops_; return true; }
    pending_.push_back({{f.begin(), f.end()}, dbm});
    return true;
}

void RtwStation::drain(const std::function<void(const RxFrame&)>& deliver) {
    // Snapshot the budget: callbacks may issue H2Cs, enqueue more, or leave.
    size_t budget = pending_.size();
    while (budget-- && active_ && !fatal_ && !pending_.empty()) {
        auto item = std::move(pending_.front());
        pending_.pop_front();
        auto& f = item.frame;
        const bool protected_frame = (f[1] & 0x40) != 0;
        if (protected_frame) {
            const size_t h = ccmp::header_len(f.data(), f.size());
            if (!h || f.size() < h + ccmp::kHeaderLen + ccmp::kMicLen || (f[0] & 0x0c) != 8) continue;
            const unsigned index = f[h + 3] >> 6;
            const bool group = f[4] & 1;
            if (!group && index != 0) continue;
            const auto& key = group ? gtk_[index] : ptk_;
            const auto pn = ccmp::packet_number(f.data() + h);
            auto& last = group ? group_pn_[index] : rx_pn_[(f[0] & 0x80) ? (f[24] & 15) : 0];
            std::vector<uint8_t> opened;
            if (!key.valid() || pn <= last || !key.open(f.data(), f.size(), opened)) continue;
            last = pn;
            f.swap(opened);
        }
        const uint16_t status = protected_frame ? kStaRxDecDone | kStaRxMicOk : 0;
        deliver({f.data(), f.size(), item.dbm, params_.channel, 0, status, protected_frame});
    }
}

bool DeferredAwdl::capture(RtwStation& sta, bool ready, std::span<const uint8_t> raw,
                           const rtw89::RxDescInfo& desc) {
    if (desc.pkt_type != static_cast<uint8_t>(rtw89::RxPktType::Wifi) || desc.crc32_err ||
        desc.icv_err || desc.hdr_cnv_size || raw.size() != desc.pkt_size || raw.size() < 14)
        return false;
    // The station must still receive its packets with no AWDL client or a full queue.
    const int dbm = desc.rssi > 1 && (desc.rssi >> 2) <= 110
        ? static_cast<int>(desc.rssi >> 2) - 110 : -127;
    if (sta.capture(rtw89::radiotap::strip_fcs(raw, true), static_cast<int8_t>(dbm)) ||
        !ready || raw.size() > 8192) return false;
    if (pending_.size() >= 128) { ++drops_; return false; }
    pending_.push_back({desc, {raw.begin(), raw.end()}});
    return true;
}

void DeferredAwdl::replay(const Rtw8922a::RawRxHandler& receive) {
    // Any arrivals during delivery are deferred until the next radio loop.
    size_t budget = pending_.size();
    while (budget-- && !pending_.empty()) {
        auto item = std::move(pending_.front());
        pending_.pop_front();
        receive(item.raw, item.desc);
    }
}
