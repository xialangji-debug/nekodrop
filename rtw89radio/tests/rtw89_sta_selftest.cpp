// SPDX-License-Identifier: GPL-2.0-only
// No device, network profile, TAP driver or real network is used here.
#include "rtw_station.h"
#include "rtw_station_awdl.h"
#include "wifi_sta.h"
#include <algorithm>
#include <iostream>
#include <stdexcept>

namespace {
using Address = rtw89::MacAddress;
using Bytes = std::vector<uint8_t>;
using Result = Rtw8922a::TxResult;
using State = WifiStation::State;
#define CHECK(x) do { if (!(x)) throw std::runtime_error(std::string("line ")+std::to_string(__LINE__)+": " #x); } while (false)
constexpr Address self{2,0,0,0,0,1}, ap{2,0,0,0,0,2}, other{2,0,0,0,0,3};
constexpr Address phone{2,0,0,0,0,4}, awdl_mac{2,0,0,0,0,5};
constexpr Address group{255,255,255,255,255,255};
Bytes header(uint8_t fc, uint8_t flags, Address a1, Address a2, Address a3) {
    Bytes b(24);
    b[0] = fc; b[1] = flags;
    std::copy(a1.begin(),a1.end(),b.begin()+4);
    std::copy(a2.begin(),a2.end(),b.begin()+10);
    std::copy(a3.begin(),a3.end(),b.begin()+16);
    return b;
}
Bytes beacon(uint8_t primary, uint8_t center) {
    auto b = header(0x80,0,group,ap,ap);
    b.resize(36); b[32] = 100; b[34] = 1;
    b.insert(b.end(), {0,3,'l','a','b', 1,3,0x8c,0x98,0xb0, 5,4,0,2,0,0,
                       221,7,0,0x50,0xf2,2,0,1,0});
    b.insert(b.end(), {45,26,2,0,0,255,255}); b.resize(b.size()+21);
    b.insert(b.end(), {61,22,primary,1}); b.resize(b.size()+20);
    b.insert(b.end(), {191,12,0,0,0,0,0xfa,0xff,0,0,0xfa,0xff,0,0,
                       192,5,1,center,0,0xff,0xff});
    return b;
}
Bytes auth(uint8_t status = 0) {
    auto b = header(0xb0,0,self,ap,ap);
    b.insert(b.end(), {0,0,2,0,status,0});
    return b;
}
Bytes assoc(uint8_t status = 0, uint16_t aid = 0xc007) {
    auto b = header(0x10,0,self,ap,ap);
    b.insert(b.end(), {1,0,status,0,uint8_t(aid),uint8_t(aid >> 8)});
    return b;
}
Bytes eth(Address dst, Address src) {
    constexpr std::array<uint8_t,10> payload{0x88,0xb5,0,1,2,3,0xff,0,0,7}; // experimental EtherType
    Bytes b(12+payload.size());
    std::copy(dst.begin(),dst.end(),b.begin());
    std::copy(src.begin(),src.end(),b.begin()+6);
    std::copy(payload.begin(),payload.end(),b.begin()+12);
    return b;
}
Bytes data(bool down) {
    auto b = down ? header(8,2,self,ap,other) : header(8,1,ap,self,other);
    b.insert(b.end(), {0xaa,0xaa,3,0,0,0,0x88,0xb5,0,1,2,3,0xff,0,0,7});
    return b;
}


bool tap_up = false;
Bytes tap_rx;
} // namespace

// Only the test executable supplies these definitions, so it does not pull
// the OS TAP implementation from the radiocommon_sta static archive.
TapAdapter::~TapAdapter() = default;
bool TapAdapter::open(const std::string& wanted, std::string&) {
    CHECK(wanted == "memory");
    _name = wanted;
    _mac = self;
    return true;
}
bool TapAdapter::set_connected(bool up) { tap_up = up; return true; }
bool TapAdapter::write_eth(const uint8_t *da, const uint8_t *sa, uint16_t type,
                           const uint8_t *payload, size_t len) {
    CHECK(tap_up);
    tap_rx.assign(da, da + 6);
    tap_rx.insert(tap_rx.end(), sa, sa + 6);
    tap_rx.insert(tap_rx.end(), {uint8_t(type >> 8), uint8_t(type)});
    tap_rx.insert(tap_rx.end(), payload, payload + len);
    return true;
}

namespace {
struct Command {
    uint8_t cls, fn;
    Bytes bytes;
    uint32_t word(size_t n) const {
        uint32_t v = 0;
        for (size_t i = 0; i != 4; ++i) v |= uint32_t(bytes.at(4 * n + i)) << (8 * i);
        return v;
    }
};
struct Lab {
    std::vector<Command> cmds;
    std::vector<rtw89::mac::RegisterUpdate> ports;
    std::vector<Bytes> sent;
    size_t fail_cmd = 0, fail_port = 0, drains = 0;
    bool idle_ok = true;
    bool room = true, kick_ok = true;
    size_t deferred = 0, kicks = 0;
    Result tx_result = Result::Submitted;
    rtw89::Channel channel = *rtw89::make_channel(rtw89::Band::Ghz5,44,0,80);
    RtwStation dev{RtwStation::Io{
        [this](const rtw89::H2cCommand& c, std::string&) {
            CHECK(c.category == 1);
            cmds.push_back({c.cls, c.function, {c.payload.begin(), c.payload.end()}});
            return cmds.size() != fail_cmd;
        },
        [this](rtw89::mac::RegisterUpdate u) {
            CHECK(u.address == rtw89_regs::R_BE_PORT_CFG_P0 + 0x40 && u.mask == 0xc1c);
            ports.push_back(u);
            return ports.size() != fail_port;
        },
        [this]() { ++drains; return idle_ok; },
        [this](std::span<const uint8_t> f, bool kick) {
            auto info = rtw89::build_tx_mpdu_desc(f,rtw89::HwRateV1::Ofdm6,0,false);
            CHECK(info.has_value());
            RtwStation::select_tx_identity(*info);
            CHECK(info->mac_id == 2 && info->port == 1 && !info->agg_en && !info->no_ack);
            sent.emplace_back(f.begin(), f.end());
            if (!kick) ++deferred;
            return tx_result;
        },
        [this] { return room; }, [this] { ++kicks; return kick_ok; },
        [this]() { return channel; }, []() { return awdl_mac; }
    }};
    StaParams p{};
    Lab() {
        std::copy(self.begin(), self.end(), p.addr);
        std::copy(ap.begin(), ap.end(), p.bssid);
        p.channel = 44;
    }
    void join() {
        CHECK(dev.sta_join(p));
        p.width = 80;
        dev.sta_join_update(p);
    }
    void connect() { join(); CHECK(dev.sta_associated(7,2)); }
    void released(size_t expected_drains = 1) {
        const size_t n = cmds.size();
        CHECK(n >= 3 && drains == expected_drains);
        const auto& down = cmds[n-3];
        CHECK(down.cls == 8 && down.fn == 0 && (down.word(0) & 0x1ff) == 0x102);
        const auto& clear = cmds[n-2];
        CHECK(clear.cls == 6 && clear.fn == 0 && (clear.word(1) & 255) == 2);
        CHECK(!(clear.word(2) & 1) && !(clear.word(13) & 1) && !(clear.word(9) & 4095));
        CHECK((clear.word(12) & 255) == 1);
        const auto& remove = cmds[n-1];
        CHECK(remove.cls == 8 && remove.fn == 4 && (remove.word(0) & 0x4ff) == 0x402);
        CHECK(ports.empty() || !ports.back().value);
        const auto m = ports.size();
        dev.sta_leave();
        CHECK(cmds.size() == n && ports.size() == m && drains == expected_drains);
    }
};
void identities() {
    Lab l;
    l.connect();
    CHECK(l.cmds.size() == 9 && l.ports.size() == 2);
    CHECK(l.ports[0].value == 4 && l.ports[1].value == 0x81c);
    const auto& w = l.cmds[0];
    CHECK(w.cls == 9 && w.fn == 0x28 && w.word(4) == 4 && w.word(12) == 4);
    const auto& role = l.cmds[1];
    CHECK(role.cls == 8 && role.fn == 4 && (role.word(0) & 0x4ff) == 2 && (role.word(0) >> 19 & 7) == 1);
    CHECK(l.cmds[3].cls == 5 && l.cmds[3].fn == 12 && (l.cmds[3].word(0) & 127) == 2);
    for (unsigned aid : {0u, 7u}) {
        const auto& cmac = l.cmds[aid ? 6 : 2];
        const auto& join = l.cmds[aid ? 7 : 4];
        const auto& cam = l.cmds[aid ? 8 : 5];
        CHECK(cmac.cls == 5 && cmac.fn == 0x11 && (cmac.word(0) & 127) == 2);
        CHECK((cmac.word(5) & 7) == 1 && (cmac.word(7) & 0x80000fff) == (0x80000000 | aid));
        CHECK(join.cls == 8 && join.fn == 0 && (join.word(0) & 255) == 2);
        CHECK((join.word(0) >> 21 & 7) == 1 && (join.word(0) >> 8 & 1) == !aid);
        CHECK((join.word(0) >> 24 & 3) == (aid ? 2u : 0u));
        CHECK(cam.cls == 6 && cam.fn == 0 && (cam.word(1) & 255) == 2);
        CHECK((cam.word(2) & 7) == (aid ? 5u : 1u) && (cam.word(3) & 63) == 1);
        CHECK((cam.word(8) & 0x3fff) == 0x902 && (cam.word(9) & 4095) == aid);
        CHECK((cam.word(12) & 255) == 1 && (cam.word(13) & 1));
    }
    const auto f = data(false);
    auto d = rtw89::build_tx_mpdu_desc(f,rtw89::HwRateV1::Ofdm6,0,false);
    CHECK(d && d->mac_id == 0 && d->port == 0);
    RtwStation::select_tx_identity(*d);
    std::array<uint8_t,128> b{};
    rtw89::fill_txdesc_v2(*d,b.data());
    CHECK(b[11] == 2 && (b[sizeof(rtw89::TxWdBodyV2)] & 0x70) == 0x10);
    l.dev.sta_leave();
    l.released();
}
void faults() {
    // Each firmware command, each port write and the TX idle fence fail once.
    for (size_t i=1; i<=16; ++i) {
        Lab l;
        if (i <= 12) l.fail_cmd = i;
        else if (i <= 15) l.fail_port = i - 12;
        else l.idle_ok = false;
        const bool first = l.dev.sta_join(l.p);
        CHECK(first == (i > 6 && i != 13));
        if (first) {
            l.p.width = 80;
            l.dev.sta_join_update(l.p);
            CHECK(l.dev.sta_associated(7,2) == (i > 9 && i != 14));
        }
        l.dev.sta_leave();
        CHECK(l.dev.fatal() && !l.dev.sta_join(l.p));
        if (i == 1) CHECK(l.cmds.size() == 1 && l.ports.empty());
        else l.released();
    }
}
void restrictions() {
    Lab l;
    CHECK(l.dev.conflicts(group));
    for (const auto& a : {ap,awdl_mac,group,Address{}}) {
        auto p = l.p;
        std::copy(a.begin(), a.end(), p.addr);
        CHECK(!l.dev.sta_join(p));
    }
    l.p.channel = 36;
    l.channel = *rtw89::make_channel(rtw89::Band::Ghz5,36,0,80);
    CHECK(!l.dev.sta_join(l.p));
    l.p.channel = 149;
    CHECK(!l.dev.sta_join(l.p) && l.cmds.empty());
    l.channel = *rtw89::make_channel(rtw89::Band::Ghz5,149,0,80);
    l.connect();
    CHECK(l.dev.conflicts(ap) && l.dev.conflicts(self) && !l.dev.conflicts(awdl_mac));
    CHECK(!l.dev.sta_set_mfp(true) && !l.dev.sta_add_rx_ba(0,0,64));
    l.dev.sta_leave();
    for (int i=0; i<7; ++i) {
        Lab bad;
        CHECK(bad.dev.sta_join(bad.p));
        bad.p.width = i == 0 ? 20 : 80;
        if (i == 1) bad.p.he = true;
        if (i == 2) bad.p.addr[5] = 8;
        if (i == 3) bad.p.bssid[5] = 8;
        if (i == 4) ++bad.channel.center;
        bad.dev.sta_join_update(bad.p);
        CHECK(!bad.dev.sta_associated(i == 5 ? 0 : i == 6 ? 2008 : 7, 2));
        bad.released();
    }
}
void separation() {
    Lab l;
    l.connect();
    auto& d = l.dev;
    CHECK(!d.capture(header(8,0,awdl_mac,phone,rtw89::kAwdlBssid),-10));
    CHECK(!d.capture(header(0x94,0,awdl_mac,phone,ap),-10));
    CHECK(d.capture(header(8,2,other,ap,phone),-10));
    CHECK(d.capture(header(8,2,self,other,phone),-10));
    CHECK(d.capture(data(false),-10));
    auto down = data(true);
    CHECK(d.capture(down,-42));
    down.clear();
    CHECK(d.capture(header(8,2,group,ap,phone),-40));
    unsigned n = 0;
    d.drain([&](const RxFrame& r) {
        if (++n == 1) CHECK(r.dbm == -42 && Bytes(r.data,r.data+r.len) == data(true));
        else CHECK(r.data[4] == 255);
    });
    CHECK(n == 2);
    for (int i=0; i!=260; ++i) CHECK(d.capture(data(true),-42));
    n = 0;
    d.drain([&](const RxFrame&) { ++n; });
    CHECK(n == 256 && d.rx_drops() == 4);
    CHECK(d.capture(data(true),-42));
    d.sta_leave();
    l.connect();
    d.drain([](const RxFrame&) { CHECK(false); });
    const auto up = data(false);
    l.tx_result = Result::Busy;
    CHECK(d.sta_transmit(up.data(),up.size(),{},false) < 0 && !d.fatal());
    l.tx_result = Result::Failed;
    CHECK(d.sta_transmit(up.data(),up.size(),{},false) < 0 && d.fatal());
    d.sta_leave();
}
void wait_rx() {
    Lab l;
    l.connect();
    DeferredAwdl q;
    auto packet = header(8,0,awdl_mac,phone,rtw89::kAwdlBssid);
    packet.resize(packet.size()+4); // FCS
    const auto original = packet;
    rtw89::RxDescInfo d{};
    d.pkt_size = static_cast<uint16_t>(packet.size());
    d.pkt_type = static_cast<uint8_t>(rtw89::RxPktType::Wifi);
    d.seq = 8;
    CHECK(!q.capture(l.dev,false,packet,d));
    d.crc32_err = true;
    CHECK(!q.capture(l.dev,true,packet,d));
    d.crc32_err = false;
    CHECK(!q.capture(l.dev,true,Bytes(18),d));
    CHECK(q.capture(l.dev,true,packet,d));
    packet.clear();
    d.seq = 12;
    unsigned n = 0;
    q.replay([&](auto raw, const auto& desc) {
        CHECK(++n == 1 && desc.seq == 8 && Bytes(raw.begin(),raw.end()) == original);
        CHECK(q.capture(l.dev,true,original,d));
    });
    CHECK(n == 1);
    q.replay([&](auto, const auto& desc) { CHECK(++n == 2 && desc.seq == 12); });
    CHECK(n == 2);
    for (int i=0; i<128; ++i) CHECK(q.capture(l.dev,true,original,d));
    CHECK(!q.capture(l.dev,true,original,d));
    CHECK(q.drops() == 1);
    auto down = data(true);
    down.resize(down.size()+4);
    d.pkt_size = static_cast<uint16_t>(down.size());
    CHECK(!q.capture(l.dev,true,down,d));
    l.dev.drain([&](const RxFrame& r) { CHECK(++n == 3 && Bytes(r.data,r.data+r.len) == data(true)); });
    q.discard(); // session, address or filter changed
    q.replay([&](auto, const auto&) { ++n; });
    CHECK(n == 3);
}
void protected_data() {
    Lab l;
    l.connect();
    auto& d = l.dev;
    const uint8_t key[16]{1,2,3,4}; // deterministic fixture, not a network secret
    ccmp::Key peer;
    const auto up = data(false);
    CHECK(d.sta_transmit(up.data(),up.size(),{},true) < 0);
    CHECK(peer.set(key) && d.sta_set_key(false,0,key) && d.sta_set_key(true,1,key));
    CHECK(!d.sta_set_key(false,1,key) && !d.sta_set_key(true,4,key));
    CHECK(d.sta_transmit(up.data(),up.size(),{},true) == 0);
    Bytes opened;
    const auto& tx = l.sent.back();
    CHECK(peer.open(tx.data(),tx.size(),opened));
    CHECK(std::equal(up.begin()+24,up.end(),opened.begin()+32,opened.end()));
    unsigned n = 0;
    for (unsigned k : {0u,1u}) {
        auto down = data(true);
        if (k) std::copy(group.begin(),group.end(),down.begin()+4);
        Bytes frame;
        CHECK(peer.seal(down.data(),down.size(),1,k,frame));
        auto damaged = frame;
        damaged.back() ^= 1;
        CHECK(d.capture(damaged,-42) && d.capture(frame,-42) && d.capture(frame,-42));
        d.drain([&](const RxFrame& r){
            ++n;
            CHECK(r.mic_stripped && r.status == (kStaRxDecDone | kStaRxMicOk));
            CHECK(std::equal(down.begin()+24,down.end(),r.data+32,r.data+r.len));
        });
        CHECK(n == 1 + k);
        CHECK(d.sta_set_key(k != 0,k,key));
        CHECK(d.capture(frame,-42));
        d.drain([](const RxFrame&){ CHECK(false); });
    }
    d.sta_leave();
    l.connect();
    CHECK(d.sta_transmit(up.data(),up.size(),{},true) < 0);
    d.sta_leave();
}
void receive_burst() {
    rtw89::AwdlSamples samples;
    CHECK(!samples.due(1,0,0,0,false));
    CHECK(!samples.due(100,1,10,0,false));
    CHECK(!samples.due(110,1,10,1,false));
    CHECK(!samples.due(350109,1,10,1,false));
    CHECK(samples.due(350110,1,10,1,false));
    CHECK(!samples.due(350120,2,10,1,false));
    CHECK(!samples.due(700120,2,10,1,false));
    CHECK(samples.due(1100110,2,10,1,false));
    CHECK(!samples.due(3000000,2,10,1,false));
    CHECK(samples.due(5000000,2,20,2,true));
    CHECK(!samples.due(5800000,2,20,2,false));
    rtw89::AwdlBurst burst;
    CHECK(!burst.active(100,0,0));
    CHECK(burst.active(110,0,1)); // TX-only poll is not idle
    CHECK(burst.active(5109,0,1) && !burst.active(5110,0,1));
    CHECK(burst.active(5200,1,1) && !burst.active(10200,1,1));

    mtk::RxBaReorder reorder;
    rtw89::configure_awdl_rx(reorder);
    std::vector<unsigned> delivered;
    uint8_t rx_channel = 44;
    const auto emit = [&](const uint8_t* f, size_t n, uint8_t ch, int8_t dbm) {
        CHECK(n == 1500 && ch == rx_channel && dbm == -45);
        delivered.push_back((f[22] | f[23] << 8) >> 4);
    };
    auto qos = header(0x88,0,awdl_mac,phone,rtw89::kAwdlBssid);
    qos.resize(1500);
    const auto feed = [&](unsigned seq, uint64_t now) {
        qos[22] = static_cast<uint8_t>(seq << 4);
        qos[23] = static_cast<uint8_t>(seq >> 4);
        return reorder.process(qos.data(),qos.size(),rx_channel,-45,now,emit);
    };
    reorder.on_addba(phone.data(),0,4094,64,1,emit);
    CHECK(feed(4094,10) && feed(0,20)); // 4095 missing across wrap
    reorder.flush_expired(40019,emit);
    CHECK(delivered.size() == 1);
    reorder.flush_expired(40020,emit);
    CHECK(feed(4095,40021) && feed(4095,40022) && feed(1,40023));
    CHECK(delivered == std::vector<unsigned>({4094,0,4095,1}));
    CHECK(reorder.late() == 1 && reorder.duplicates() == 1 && reorder.timeouts() == 1);
    reorder.on_delba(phone.data(),0,emit);
    CHECK(!feed(2,40024));

    // A frame at the right edge must drain the newly uncovered prefix
    // before accepting itself. A retry can now trail the head by win + 1.
    delivered.clear();
    reorder.on_addba(phone.data(),0,4094,4,41000,emit);
    CHECK(feed(4095,41001) && feed(0,41002) && feed(1,41003) && delivered.empty());
    CHECK(feed(2,41004) && delivered == std::vector<unsigned>({4095,0,1,2}));
    CHECK(reorder.slide_released() == 3);
    CHECK(feed(4094,41005) && feed(4094,41006));
    CHECK(delivered == std::vector<unsigned>({4095,0,1,2,4094}));
    CHECK(reorder.resyncs() == 0 && reorder.duplicates() == 2);
    reorder.on_delba(phone.data(),0,emit);
    delivered.clear();
    reorder.on_addba(phone.data(),0,0,1,42000,emit);
    CHECK(feed(1,42001) && delivered == std::vector<unsigned>({1}));
    reorder.on_delba(phone.data(),0,emit);
    delivered.clear();
    reorder.on_addba(phone.data(),0,0,64,43000,emit);
    for (unsigned i=1; i<=64; ++i) CHECK(feed(i,43000+i));
    CHECK(delivered.size() == 64 && reorder.slide_released() == 66);
    for (unsigned i=0; i<64; ++i) CHECK(delivered[i] == i+1);
    reorder.on_delba(phone.data(),0,emit);

    // Thirty-two equally old holes must not cost 32 successive timeouts.
    delivered.clear();
    reorder.on_addba(phone.data(),0,0,64,44000,emit);
    for (unsigned i=1; i<64; i+=2) CHECK(feed(i,44001));
    reorder.flush_expired(84000,emit);
    CHECK(delivered.empty());
    reorder.flush_expired(84001,emit);
    CHECK(delivered.size() == 32 && reorder.timeouts() == 2);
    for (unsigned i=0; i<32; ++i) CHECK(delivered[i] == i*2+1);
    reorder.on_delba(phone.data(),0,emit);

    // Partial progress must neither renew an old deadline nor expire
    // a younger frame on the far side of an unrelated hole.
    delivered.clear();
    reorder.on_addba(phone.data(),0,0,64,85000,emit);
    CHECK(feed(3,85010) && feed(1,110000) && feed(0,110001) && feed(5,120000));
    reorder.flush_expired(125009,emit);
    CHECK(delivered == std::vector<unsigned>({0,1}));
    reorder.flush_expired(125010,emit);
    CHECK(delivered == std::vector<unsigned>({0,1,3}));
    reorder.flush_expired(159999,emit);
    CHECK(delivered.size() == 3);
    reorder.flush_expired(160000,emit);
    CHECK(delivered == std::vector<unsigned>({0,1,3,5}));
    reorder.on_delba(phone.data(),0,emit);

    // A new ADDBA and a silent sender invalidate the old delivery history.
    delivered.clear();
    reorder.on_addba(phone.data(),0,10,2,170000,emit);
    CHECK(feed(5,170001) && feed(5,5170002));
    CHECK(delivered == std::vector<unsigned>({5,5}) && reorder.resyncs() == 2);
    reorder.on_delba(phone.data(),0,emit);

    // The shared 75% pressure timeout must reach the bounded per-slot
    // scan. A younger frame past another hole keeps its own deadline.
    delivered.clear();
    reorder.set_deliver_late(true);
    reorder.on_addba(phone.data(),0,0,64,5300000,emit);
    for (unsigned i=1; i<=47; ++i) CHECK(feed(i,5300000));
    reorder.flush_expired(5320000,emit);
    CHECK(delivered.empty()); // 47/64 still needs 40 ms
    CHECK(feed(49,5320100));
    reorder.flush_expired(5320100,emit);
    CHECK(delivered.size() == 47 && delivered.front() == 1 && delivered.back() == 47);
    reorder.flush_expired(5360099,emit);
    CHECK(delivered.size() == 47);
    reorder.flush_expired(5360100,emit);
    CHECK(delivered.size() == 48 && delivered.back() == 49);
    CHECK(feed(48,5360101) && feed(48,5360102));
    CHECK(delivered.size() == 49 && delivered.back() == 48);
    reorder.on_delba(phone.data(),0,emit);
    delivered.clear();
    reorder.on_addba(phone.data(),0,4095,64,5400000,emit);
    for (unsigned i=0; i<48; ++i) CHECK(feed(i,5400001));
    reorder.flush_expired(5420000,emit);
    CHECK(delivered.empty());
    reorder.flush_expired(5420001,emit);
    CHECK(delivered.size() == 48 && delivered.front() == 0 && delivered.back() == 47);
    reorder.on_delba(phone.data(),0,emit);

    // Replay the same 16 synthetic 64-MPDU windows with and without the
    // shared late-delivery policy. One retransmission per window arrives
    // after the reorder deadline, then arrives again as a duplicate.
    for (const bool late : {false,true}) {
        delivered.clear();
        reorder.set_deliver_late(late);
        reorder.on_addba(phone.data(),0,0,64,6000000,emit);
        for (unsigned burst_no=0; burst_no<16; ++burst_no) {
            const unsigned base = burst_no*64;
            const uint64_t now = 6000000 + burst_no*50000;
            for (unsigned i=1; i<64; ++i) CHECK(feed(base+i,now+i));
            reorder.flush_expired(now + 41000,emit);
            CHECK(feed(base,now + 41001) && feed(base,now + 41002));
        }
        std::sort(delivered.begin(),delivered.end());
        CHECK(delivered.size() == (late ? 1024u : 1008u));
        CHECK(std::adjacent_find(delivered.begin(),delivered.end()) == delivered.end());
        if (late) {
            for (unsigned i=0; i<1024; ++i) CHECK(delivered[i] == i);
        }
        reorder.on_delba(phone.data(),0,emit);
    }

    // A missing head plus the first frame just past the BA window used to
    // discard a received MPDU on demand. Include wrap and a repeated retry.
    for (uint8_t ch : std::array<uint8_t,2>{149,44}) {
        rx_channel = ch;
        delivered.clear();
        rtw89::configure_awdl_rx(reorder);
        reorder.on_addba(phone.data(),0,4095,64,7000000,emit);
        for (unsigned i=0; i<64; ++i) CHECK(feed(i,7000001+i));
        CHECK(delivered.size() == 64);
        CHECK(feed(4095,7005000) && feed(4095,7005010));
        reorder.on_delba(phone.data(),0,emit);
        CHECK(delivered.size() == 65 && delivered.back() == 4095);
        for (unsigned i=0; i<64; ++i) CHECK(delivered[i] == i);
    }
}

void aggregate_pressure() {
    using namespace rtw89;
    TxReleaseTracker ring;
    CHECK(!StationFlow::aggregate_blocked(ring,0));
    for (uint16_t i=0; i<60; ++i) {
        CHECK(!StationFlow::aggregate_blocked(ring,60));
        const auto slot = ring.next_slot();
        CHECK(slot && *slot == i);
        ring.commit(*slot);
    }
    CHECK(StationFlow::aggregate_blocked(ring,60) && !StationFlow::aggregate_blocked(ring,0));
    CHECK(ring.unpublished() == 60);
    ring.mark_published();
    CHECK(ring.release(0) && StationFlow::aggregate_blocked(ring,60));
    CHECK(ring.consume(2) && !StationFlow::aggregate_blocked(ring,60));
    CHECK(StationFlow::aggregate_blocked(ring,59));
    CHECK(ring.release(1) && !StationFlow::aggregate_blocked(ring,59));
    AwdlWait wait;
    wait.block(AwdlWait::Reason::Full,100);
    wait.polled(140);
    wait.polled(180);
    wait.block(AwdlWait::Reason::PeerAway,210);
    wait.polled(290);
    wait.block(AwdlWait::Reason::Full,500);
    wait.polled(490);
    wait.block(AwdlWait::Reason::Recovery,600);
    wait.polled(620);
    wait.block(AwdlWait::Reason::Tail,650);
    wait.polled(680);
    CHECK(wait.peer_us == 80 && wait.full_us == 40 && wait.recovery_us == 20 && wait.tail_us == 30);
}

void station_window() {
    using namespace rtw89;
    StationFlow flow;
    TxReleaseTracker ring;
    CHECK(flow.room(ring));
    for (uint16_t i=0; i<StationFlow::kMaxPending; ++i) flow.submitted(i,false);
    flow.released(9,true); // AWDL completion cannot open the station window
    CHECK(!flow.room(ring));
    for (uint16_t i=0; i<StationFlow::kMaxPending; ++i) flow.released(i,true);
    CHECK(flow.room(ring));
    while (auto slot = ring.next_slot()) ring.commit(*slot);
    CHECK(!flow.room(ring));
    CHECK(ring.release(0) && !flow.room(ring)); // descriptor still owned by the device
    CHECK(ring.consume(1) && flow.room(ring));

    auto f = header(8,0x41,ap,self,other);
    CHECK(!StationFlow::bulk(f));
    f.resize(1500);
    CHECK(StationFlow::bulk(f));
    f[16] |= 1; CHECK(!StationFlow::bulk(f));
    f[16] &= 0xfe; f[1] = 1; CHECK(!StationFlow::bulk(f));
    CHECK(flow.rate() == HwRateV1::Ofdm6);
    for (unsigned i=0; i<64; ++i) {
        flow.submitted(0,true);
        flow.released(0,true);
    }
    CHECK(flow.rate() == HwRateV1::Ofdm24);
    flow.submitted(0,true); flow.submitted(1,true);
    flow.released(1,false); flow.released(0,false);
    CHECK(flow.rate() == HwRateV1::Ofdm12 && flow.failures() == 2);
    flow.reset_rate();
    CHECK(flow.rate() == HwRateV1::Ofdm6);
    Lab l;
    l.connect();
    l.kick_ok = false;
    l.dev.sta_kick_tx();
    CHECK(l.dev.fatal() && !l.dev.sta_tx_has_room());
    l.dev.sta_leave();
}

void common_station(uint8_t primary, uint8_t center) {
    Lab l;
    tap_rx.clear();
    l.channel = *rtw89::make_channel(rtw89::Band::Ghz5, primary, 0, 80);
    CHECK(l.channel.center == center);
    StaConfig cfg;
    cfg.ssid = "lab"; cfg.open = true; cfg.channel = primary;
    cfg.tap = "memory"; cfg.block_ack = false;
    std::copy(ap.begin(),ap.end(),cfg.bssid);
    WifiStation sta(l.dev, [](const std::string&) {});
    auto feed = [&](const Bytes& frame) {
        CHECK(l.dev.capture(frame,-42));
        l.dev.drain([&](const RxFrame& r){ CHECK(sta.owns(r)); sta.on_frame(r); });
    };
    std::string error;
    CHECK(sta.start(cfg,error));
    sta.tick(1000000);
    CHECK(sta.state() == State::Listening && !tap_up);
    feed(beacon(primary,center));
    sta.tick(1001000); sta.tick(1002000);
    CHECK(sta.state() == State::Authenticating && !l.sent.empty() && l.sent.back()[0] == 0xb0);
    feed(auth());
    sta.tick(1003000);
    CHECK(sta.state() == State::Associating && l.sent.back()[0] == 0);
    feed(assoc());
    CHECK(sta.state() == State::Running && tap_up && l.dev.sta_params().width == 80);
    CHECK(l.dev.sta_params().channel == primary);
    CHECK((l.cmds.at(8).word(9) & 4095) == 7); // raw AID was 0xc007
    feed(data(true));
    CHECK(tap_rx == eth(self,other));
    const auto tx = eth(other,self);
    const auto before = l.sent.size();
    sta.on_ethernet(tx.data(),tx.size());
    CHECK(l.sent.size() == before+1 && (l.sent.back()[1] & 3) == 1);
    CHECK(std::equal(tx.begin()+12,tx.end(),l.sent.back().end()-(tx.size()-12)));
    // Keep an entire burst in the shared host queue while ACH0 is full.
    // No descriptor, sequence or encryption work until there is room.
    const auto sent = l.sent.size(), kicks = l.kicks;
    l.room = false;
    sta.begin_tx_batch();
    for (unsigned i=0; i<8; ++i) {
        auto packet = tx;
        packet.back() = static_cast<uint8_t>(i);
        sta.on_ethernet(packet.data(),packet.size());
    }
    CHECK(!sta.flush_tx() && sta.tx_wait_queued() == 8 && l.sent.size() == sent);
    l.room = true;
    CHECK(sta.flush_tx() && sta.tx_wait_queued() == 0);
    CHECK(l.sent.size() == sent+8 && l.deferred == 8 && l.kicks == kicks+1);
    for (size_t i=0; i<8; ++i) CHECK(l.sent[sent+i].back() == i);
    sta.begin_tx_batch();
    for (unsigned i=0; i<8; ++i) sta.on_ethernet(tx.data(),tx.size());
    sta.flush_tx();
    CHECK(l.deferred == 16 && l.kicks == kicks+2 && l.sent.size() == sent+16);
    // Service "rejoin" uses the shared station's five-second retry, not
    // another radio start. Do not reuse a beacon, association or TAP state.
    sta.rejoin("gateway not responding");
    CHECK(sta.state() == State::Failed && !tap_up && l.drains == 1);
    sta.tick(6003000);
    CHECK(sta.state() == State::Failed && !tap_up);
    sta.tick(6004000);
    CHECK(sta.state() == State::Listening && !tap_up);
    feed(beacon(primary,center));
    sta.tick(6005000); sta.tick(6006000);
    CHECK(sta.state() == State::Authenticating && l.sent.back()[0] == 0xb0);
    feed(auth());
    sta.tick(6007000);
    CHECK(sta.state() == State::Associating && l.sent.back()[0] == 0);
    feed(assoc());
    CHECK(sta.state() == State::Running && tap_up);
    CHECK(l.dev.sta_params().width == 80 && l.dev.sta_params().channel == primary);
    tap_rx.clear();
    feed(data(true));
    CHECK(tap_rx == eth(self,other));
    const auto after = l.sent.size();
    sta.on_ethernet(tx.data(),tx.size());
    CHECK(l.sent.size() == after + 1 && (l.sent.back()[1] & 3) == 1);
    sta.stop();
    CHECK(!tap_up && !l.dev.fatal());
    l.released(2);
}
} // namespace
void test_awdl_tuning();
int main() {
    try {
        identities(); std::cout << "PASS firmware identity and descriptor layout\n";
        faults(); std::cout << "PASS 16 failure and cleanup paths\n";
        restrictions(); std::cout << "PASS channel, address and association guards\n";
        separation(); std::cout << "PASS RX separation, queue bound, rejoin and TX failures\n";
        wait_rx(); std::cout << "PASS firmware wait mixed RX, deferred ownership, bounds and discard\n";
        protected_data(); std::cout << "PASS shared CCMP data, integrity and duplicate rejection\n";
        receive_burst(); std::cout << "PASS bounded AWDL polling and once-only late RX across sequence wrap\n";
        std::cout << "PASS RX window slide, 32 holes in one deadline and independent younger frames\n";
        std::cout << "PASS synthetic RX, 16 delayed frames: 1008 vs 1024 unique of 1024\n";
        aggregate_pressure(); std::cout << "PASS aggregate preflight, both release orders and poll wait accounting\n";
        test_awdl_tuning();
        std::cout << "PASS 4/16 and 8/16 calendars, first ADDBA, depth recovery and RX 20/40 ms (44/149)\n";
        std::cout << "PASS AWDL VHT maps, bounded MCS8 probes, adaptive exit drain and HE80 RX\n";
        station_window(); std::cout << "PASS shared ring pressure, rate feedback isolation and failed kick\n";
        common_station(44,42);
        common_station(149,155);
        std::cout << "PASS shared WifiStation, simulated AP (44/149) and in-memory TAP\n";
        std::cout << "PASS busy-ring FIFO and two batches of eight with one kick each (44/149)\n";
        std::cout << "PASS same-channel rejoin, TAP down/up and two-way data after rejoin (44/149)\n";
    } catch (const std::exception& e) { std::cerr << e.what() << '\n'; return 1; }
}
