// SPDX-License-Identifier: GPL-2.0-only
#include "rtw_station_awdl.h"
#include "rtw89_rx.h"
#include "rtw89_awdl_ba.h"
#include <array>
#include <cstring>
#include <stdexcept>
#include <string>
#include <vector>

namespace {
using namespace rtw89;
using Phase = AwdlDrain::Phase;
using Probe = AwdlRateProbe;
#define CHECK(x) do { if (!(x)) throw std::runtime_error("AWDL tuning line " + std::to_string(__LINE__) + ": " #x); } while (false)

void capability_maps() {
    // Real TLV 17 parser, including malformed non-contiguous stream maps.
    std::vector<uint8_t> f(40);
    f[0] = 0xd0;
    const std::array<uint8_t, 5> oui{0x7f, 0, 0x17, 0xf2, 8};
    std::copy(oui.begin(), oui.end(), f.begin() + 24);
    f.insert(f.end(), {17,14,0,191,12,0,0,0,0,0xfa,0xff,0,0,0xfe,0xff,0,0,0});
    unsigned valid = 0, eligible = 0;
    for (unsigned m = 0; m <= 0xffff; ++m) {
        f[49] = static_cast<uint8_t>(m);
        f[50] = static_cast<uint8_t>(m >> 8);
        const auto rx = awdl_vht_rx_capabilities(f);
        bool gap = false, bad = false;
        for (unsigned i = 0; i < 16; i += 2) {
            if (((m >> i) & 3u) == 3) gap = true;
            else if (gap) bad = true;
        }
        CHECK(rx.has_value() == (!bad && m != 0xffff));
        if (!rx) continue;
        ++valid;
        const auto pair = m & 15;
        const bool both = pair == 5 || pair == 6 || pair == 9 || pair == 10;
        CHECK((rx->dual_rx_mcs() >= 8) == both);
        CHECK((rx->dual_rx_mcs() == 9) == (pair == 10));
        eligible += both;
    }
    CHECK(valid == 9840 && eligible == 4372);
}

struct Link {
    BulkRateControl base;
    Probe probe;
    uint64_t t = 100000;
    explicit Link(unsigned streams = 2) {
        base.set_peer_modes(true, streams);
        for (int i = 0; i < 128; ++i) base.note(base.generation(), true);
        probe.advertise(9, t);
    }
    Probe::Ticket submit(Phase phase = Phase::Interior) {
        auto a = probe.select(base, {++t, 1, phase}, 3000, 48);
        probe.submitted(a);
        return a;
    }
    void done(Probe::Ticket a, bool ok = true, unsigned delay = 2000, bool current = true) {
        const bool high = probe.released(a, ok, a.slot.sent + delay, current);
        CHECK(high == (a.rate == Probe::kFast));
        if (!high && current) base.note(base.generation(), ok);
    }
    void run(unsigned n, uint16_t rate, unsigned delay = 2000) {
        for (unsigned i = 0; i < n; ++i) {
            const auto a = submit();
            CHECK(a.rate == rate);
            done(a, true, delay);
        }
    }
};

void rate_probe() {
    for (unsigned streams : {0u, 1u}) {
        Link l(streams);
        l.run(1024, l.base.rate());
        CHECK(l.probe.stats.fast_sent == 0);
    }
    Link l;
    CHECK(l.base.rate() == Probe::kBase);
    for (uint8_t cap : std::array<uint8_t, 2>{0, 7}) {
        l.probe.advertise(cap, l.t);
        l.run(1024, Probe::kBase);
    }
    l.probe.advertise(8, l.t);
    l.run(Probe::kWarmup, Probe::kBase);
    std::array<Probe::Ticket, Probe::kFirst> burst{};
    for (auto& a : burst) { a = l.submit(); CHECK(a.rate == Probe::kFast); }
    // Waiting for reports must NOT fill all 60 descriptors with untested MCS 8.
    l.run(60 - Probe::kFirst, Probe::kBase);
    l.done(burst.back(), false);
    for (unsigned i = 0; i < burst.size() - 1; ++i) l.done(burst[i]);
    CHECK(!l.probe.fast() && l.probe.stats.backed_off == 1);
    CHECK(l.probe.stats.fast_failed == 1 && l.probe.stats.fast_acked == 3);
    CHECK(l.base.rate() == Probe::kBase && l.probe.stats.promoted == 0);
    l.run(Probe::kCooldown + Probe::kWarmup, Probe::kBase);
    l.run(Probe::kProbes, Probe::kFast);
    CHECK(l.probe.fast() && l.probe.stats.promoted == 1);
    for (auto phase : {Phase::Unknown, Phase::Leaving, Phase::Returning}) {
        const auto a = l.submit(phase);
        CHECK(a.rate == Probe::kBase);
        l.done(a);
    }
    l.run(512, Probe::kFast, 5000);
    l.run(512, Probe::kFast, 1800); // One good window cancels the first slowdown.
    l.run(1024, Probe::kFast, 5000);
    CHECK(!l.probe.fast() && l.probe.stats.slower == 1);
    l.run(Probe::kCooldown + Probe::kWarmup, Probe::kBase);
    const auto old = l.submit();
    CHECK(old.rate == Probe::kFast);
    l.probe.advertise(7, l.t);
    l.done(old);
    l.run(512, Probe::kBase);
    l.probe.advertise(9, l.t);
    l.run(Probe::kWarmup, Probe::kBase);
    l.run(Probe::kProbes, Probe::kFast);
    auto stale = l.submit();
    l.probe.reset();
    l.done(stale, false);
    CHECK(!l.probe.fast() && l.probe.stats.backed_off == 2);
    l.probe.advertise(9, l.t);
    l.run(Probe::kWarmup, Probe::kBase);
    l.t += awdl_sched::kPeerScheduleStaleUS;
    l.run(64, Probe::kBase);
    CHECK(l.probe.ceiling(l.t) == 0);
    l.probe.advertise(9, l.t);
    l.run(Probe::kWarmup, Probe::kBase);
    l.run(Probe::kProbes, Probe::kFast);
    auto old_rate = l.submit();
    l.base.reset();
    l.done(old_rate, false, 2000, false);
    CHECK(l.submit().rate == HwRateV1::Ofdm12 && !l.probe.fast());
}

void rate_loss_patterns() {
    // Exercise every position, including the shared window reset. Dropping
    // one frame after recovery must not inherit the previous failure.
    for (unsigned offset = 0; offset < 16; ++offset) {
        Link trial;
        trial.run(Probe::kWarmup, Probe::kBase);
        trial.run(Probe::kProbes + offset, Probe::kFast);
        trial.done(trial.submit(), false);
        CHECK(trial.probe.fast());
        trial.done(trial.submit(), false);
        CHECK(!trial.probe.fast() && trial.probe.stats.backed_off == 1);
        trial.run(Probe::kCooldown + Probe::kWarmup, Probe::kBase);
        trial.run(Probe::kProbes, Probe::kFast);
        trial.done(trial.submit(), false);
        CHECK(trial.probe.fast());
    }
    Link l;
    l.run(Probe::kWarmup, Probe::kBase);
    for (unsigned n = 0; n < 6; ++n) {
        auto a = l.submit();
        CHECK(a.rate == Probe::kFast);
        l.done(a, false);
        l.run((Probe::kCooldown << (std::min)(n, 4u)) + Probe::kWarmup, Probe::kBase);
    }
    l.run(Probe::kProbes, Probe::kFast);
    CHECK(l.probe.fast());
    for (unsigned i = 0; i < 8; ++i) {
        l.done(l.submit(), false);
        l.run(128, Probe::kFast);
    }
    l.done(l.submit(Phase::Leaving), false);
    CHECK(l.probe.fast()); // A baseline edge failure is not a failed MCS 8.
    l.done(l.submit(), false);
    l.done(l.submit(), false);
    CHECK(!l.probe.fast());
    l.run(Probe::kCooldown + Probe::kWarmup, Probe::kBase);
    l.run(Probe::kProbes, Probe::kFast);
    for (unsigned i = 0; i < 4; ++i) {
        l.run(3, Probe::kFast);
        l.done(l.submit(), false);
    }
    CHECK(!l.probe.fast()); // Four nonconsecutive failures in a window.
}

void first_burst(uint8_t ch, unsigned stride) {
    using namespace awdl_sched;
    constexpr uint64_t t = 1000000, e = 65536;
    PeerSyncInfo sync{};
    sync.awPeriodTU = 16;
    sync.downCounterTU = 64;
    for (unsigned k = 0; k < 16; ++k) sync.channels[k] = k % stride ? 6 : ch;
    PeerSchedule s{};
    s.assumeZero = true;
    s.note(sync, t, ch);

    const auto queued = t + e + 100;
    const auto opens = t + stride * e + kPeerResumeLateUS;
    AwdlBaTx ba({2, 1, 1, 1, 1, 1}, {2, 2, 2, 2, 2, 2});
    std::array<uint8_t, AwdlBaTx::kManagementFrameLength> action{};
    // Queued in a single SHM batch; no negotiation for a short exchange.
    for (unsigned sent = 0; sent < awdl::kBaTxBulkFrames; ++sent)
        CHECK(!ba.note_frame_count(queued, sent));
    CHECK(ba.note_frame_count(queued, awdl::kBaTxBulkFrames));
    CHECK(ba.asking() && ba.ask_count() == 0 && ba.next_sequence() == 0);
    CHECK(!ba.defer_first_ask(queued - 1, kPeerPauseCeilingUS));
    CHECK(!ba.defer_first_ask(queued + kPeerPauseCeilingUS, kPeerPauseCeilingUS));
    for (auto now = queued; now < opens; now += 100) {
        CHECK(s.shouldPause(now) && ba.defer_first_ask(now, kPeerPauseCeilingUS));
        CHECK(AwdlDrain::opening_soon(&s, now) == (opens - now <= 1000));
        CHECK(!ba.tick(now, 100, 0));
    }
    CHECK(AwdlDrain::opening_soon(&s, opens - 1000));
    CHECK(!AwdlDrain::opening_soon(&s, opens - 1001));
    CHECK(!AwdlDrain::opening_soon(&s, opens) && !s.shouldPause(opens));
    CHECK(ba.build_addba_request(action, opens) == action.size());
    CHECK(ba.ask_count() == 1 && ba.next_sequence() == 0);
    CHECK(!ba.defer_first_ask(opens + 1, kPeerPauseCeilingUS));
    CHECK(!ba.addba_due(opens + awdl::kBaTxAskIntervalUS - 1));
    CHECK(ba.addba_due(opens + awdl::kBaTxAskIntervalUS));
    CHECK(!AwdlDrain::opening_soon(nullptr, opens - 1));
    CHECK(!AwdlDrain::opening_soon(&s, UINT64_MAX));
    s.refuted = true;
    CHECK(!AwdlDrain::opening_soon(&s, opens - 1));
    s.refuted = false;
    s.heardUS = opens - 1000;
    CHECK(!AwdlDrain::opening_soon(&s, s.heardUS + kPeerScheduleStaleUS - 10));
}

void return_rate(uint8_t ch) {
    using namespace awdl_sched;
    constexpr uint64_t t = 1000000, e = 65536;
    PeerSyncInfo sync{};
    sync.awPeriodTU = 16;
    sync.downCounterTU = 64;
    for (unsigned k = 0; k < 16; ++k) sync.channels[k] = k % 2 ? 6 : ch;
    PeerSchedule s{};
    s.assumeZero = true;
    s.note(sync, t, ch);
    AwdlDrain d;
    Link l;
    l.run(Probe::kWarmup, Probe::kBase);
    l.run(Probe::kProbes, Probe::kFast);
    CHECK(l.probe.fast());
    const auto submit = [&](uint64_t at, uint16_t expected) {
        const auto slot = d.admit(&s, at);
        CHECK(slot.phase == Phase::Returning);
        const auto ticket = l.probe.select(l.base, slot, 3000, 32);
        CHECK(ticket.rate == expected);
        l.probe.submitted(ticket);
        return ticket;
    };
    const auto prove = [&](uint64_t start) {
        std::array<Probe::Ticket, Probe::kFirst> tickets{};
        for (auto& a : tickets) a = submit(start + 3000, Probe::kBase);
        for (unsigned k = 0; k < tickets.size(); ++k) {
            // Submission alone cannot authorize fast TX.
            CHECK(l.probe.select(l.base, d.admit(&s, start + 3100 + k), 3000, 32).rate == Probe::kBase);
            l.done(tickets[k], true, 100 + k);
        }
    };
    prove(t);
    l.done(submit(t + 3400, Probe::kFast), true, 100);
    l.done(submit(t + 3600, Probe::kFast), false, 100);
    for (int i = 0; i < 8; ++i) l.done(submit(t + 3800 + i * 200, Probe::kBase), true, 100);
    CHECK(l.probe.fast()); // one loss closes this opening, not the entire stream
    prove(t + 2 * e);
    l.done(submit(t + 2 * e + 3600, Probe::kFast), true, 100);
    ++s.sequenceChanges;
    l.done(submit(t + 2 * e + 3800, Probe::kBase), true, 100);
    CHECK(l.probe.stats.return_sent == 3 && l.probe.stats.return_acked == 2);

    // Late ACKs and stale generations cannot authorize a new window.
    for (unsigned i = 0; i < Probe::kFirst; ++i) {
        l.done(submit(t + 4 * e + 3000 + i, Probe::kBase), true, 100, false);
    }
    std::array<Probe::Ticket, Probe::kFirst> old{};
    for (auto& a : old) a = submit(t + 4 * e + 4000, Probe::kBase);
    for (auto& a : old) l.done(a, true, 6000);
    prove(t + 6 * e);
    const auto a = submit(t + 6 * e + 3500, Probe::kFast);
    const auto b = submit(t + 6 * e + 3501, Probe::kFast);
    l.done(a, false);
    l.done(b, false);
    CHECK(!l.probe.fast() && l.probe.stats.backed_off == 1);
    l.done(submit(t + 6 * e + 7600, Probe::kBase), true, 100);
}

void tail_depth(uint8_t ch) {
    using namespace awdl_sched;
    constexpr uint64_t t = 1000000, end = t + 65536;
    PeerSyncInfo sync{};
    sync.awPeriodTU = 16;
    sync.downCounterTU = 64;
    for (unsigned k = 0; k < 16; ++k) sync.channels[k] = k % 2 ? 6 : ch;
    PeerSchedule s{};
    s.assumeZero = true;
    s.note(sync, t, ch);
    AwdlDrain d;
    const auto hold = [&](unsigned left, unsigned pending, unsigned cap = 60) {
        return d.tail_hold(&s, d.admit(&s, end - left), pending, cap);
    };
    CHECK(!hold(12001, 59));
    CHECK(!hold(12000, 5) && hold(12000, 6));
    CHECK(!hold(11000, 5) && hold(11000, 6));
    CHECK(!hold(10999, 1) && hold(10999, 2));
    CHECK(!hold(9001, 15, 16) && hold(9000, 2, 16));
    CHECK(!hold(7000, 1) && hold(7000, 2));
    CHECK(!hold(6999, 0) && hold(6999, 1));
    CHECK(!hold(6500, 1, 0));
    const auto edge = d.admit(&s, end - 6200);
    CHECK(!d.tail_hold(nullptr, edge, 59, 60));
    CHECK(d.admit(&s, end - 6000).phase == Phase::Hold);
    ++s.sequenceChanges;
    d.admit(&s, end);
    CHECK(!d.tail_hold(&s, edge, 59, 60));
    CHECK(!d.tail_hold(&s, d.admit(&s, t + kPeerScheduleStaleUS), 59, 60));

    // The next home slot is contiguous: never taper at a nominal EAW edge.
    sync.channels[1] = ch;
    s = {};
    s.assumeZero = true;
    s.note(sync, t, ch);
    CHECK(!hold(11000, 59) && !hold(6200, 59) && !hold(1, 59));
}

void recovery(uint8_t ch) {
    using namespace awdl_sched;
    constexpr uint64_t t = 1000000, start = t + 20000;
    PeerSyncInfo sync{};
    sync.awPeriodTU = 16;
    sync.downCounterTU = 64;
    for (unsigned k = 0; k < 16; ++k) sync.channels[k] = k % 2 ? 6 : ch;
    PeerSchedule s{};
    s.assumeZero = true;
    s.note(sync, t, ch);
    AwdlDrain d;
    const auto a = d.admit(&s, start);
    CHECK(a.phase == Phase::Interior);
    for (int i = 0; i < 3; ++i) d.released(a, false, true, start + 2000);
    auto capped = d.admit(&s, start + 2001);
    CHECK(!d.pressure_hold(&s, capped, 59, 60));
    d.released(a, false, true, start + 2001);
    CHECK(d.pressure_hold(&s, capped, 30, 60) && !d.pressure_hold(&s, capped, 29, 60));
    CHECK(!d.pressure_hold(nullptr, capped, 59, 60) && !d.pressure_hold(&s, capped, 59, 0));
    CHECK(!d.pressure_hold(&s, capped, 0, 1) && !d.pressure_hold(&s, a, 59, 60));
    for (int i = 0; i < 4; ++i) d.released(a, false, true, start + 2001);
    CHECK(d.pressure_hold(&s, capped, 15, 60) && !d.pressure_hold(&s, capped, 14, 60));
    CHECK(d.stats.recoveries == 1 && d.extra_us(start + 2001) == 0);
    for (int i = 0; i < 16; ++i) d.released(a, true, false, start + 2002);
    for (int i = 0; i < 15; ++i) d.released(capped, true, false, start + 3000);
    CHECK(d.pressure_hold(&s, capped, 15, 60) && !d.stats.recovered);
    d.released(capped, true, false, start + 3000);
    CHECK(!d.pressure_hold(&s, capped, 59, 60) && d.stats.recovered == 1);

    // Late, isolated or non-retry failures cannot start a new penalty.
    for (int i = 0; i < 8; ++i) d.released(a, false, true, start + kPeerDrainEarlyUS);
    for (int i = 0; i < 8; ++i) d.released(capped, false, false, start + 9500);
    for (int i = 0; i < 3; ++i) d.released(capped, false, true, start + 9500);
    auto next = d.admit(&s, start + 9600);
    d.released(next, false, true, next.sent + 20);
    CHECK(d.stats.recoveries == 1);
    for (int i = 0; i < 3; ++i) d.released(next, false, true, next.sent + 20);
    CHECK(d.stats.recoveries == 2);
    const auto end = next.sent + 20 + kPeerDrainEarlyUS;
    CHECK(d.pressure_hold(&s, d.admit(&s, end - 1), 31, 60));
    CHECK(!d.pressure_hold(&s, d.admit(&s, end), 31, 60));
    auto tail = d.admit(&s, t + 65536 - 11000);
    for (int i = 0; i < 4; ++i) d.released(tail, false, true, tail.sent + 100);
    auto close = d.admit(&s, tail.sent + 200);
    CHECK(d.pressure_hold(&s, close, 2, 60) && !d.pressure_hold(&s, close, 1, 60));
    ++s.sequenceChanges;
    auto fresh = d.admit(&s, close.sent + 100);
    for (int i = 0; i < 30; ++i) d.released(tail, false, true, fresh.sent);
    CHECK(!d.pressure_hold(&s, fresh, 59, 60) && d.stats.recoveries == 3);
}

void schedule(uint8_t ch) {
    using namespace awdl_sched;
    PeerSyncInfo sync{};
    sync.awPeriodTU = 16;
    sync.downCounterTU = 64;
    for (unsigned k = 0; k < 16; ++k) sync.channels[k] = (k % 2) ? 6 : ch;
    constexpr uint64_t t = 1000000, e = 65536;
    PeerSchedule s{};
    s.assumeZero = true;
    s.note(sync, t, ch);
    AwdlDrain drain;
    for (uint64_t dt = 0; dt < 2 * e; dt += 32) {
        const auto a = drain.admit(&s, t + dt);
        CHECK((a.phase == Phase::Hold) == s.shouldPause(t + dt));
    }
    const auto body = drain.admit(&s, t + 2 * e + 20000);
    CHECK(body.phase == Phase::Interior);
    for (int i = 0; i < 60; ++i) drain.released(body, false, true, body.sent + 2000);
    CHECK(drain.extra_us(body.sent + 2000) == 0 && drain.stats.max_run == 60);
    const auto end = t + 3 * e;
    const auto tail = drain.admit(&s, end - 7400);
    CHECK(tail.phase == Phase::Leaving);
    for (int i = 0; i < 2; ++i) drain.released(tail, false, true, tail.sent + 2000);
    CHECK(drain.extra_us(tail.sent + 2000) == 0);
    drain.released(tail, false, true, tail.sent + 2000);
    CHECK(drain.extra_us(tail.sent + 2000) == 2000);
    CHECK(drain.admit(&s, end - 4000).phase == Phase::Hold);
    auto back = drain.admit(&s, end + e + kPeerResumeLateUS);
    CHECK(back.phase == Phase::Returning);
    drain.released(back, false, true, back.sent + 7000);
    CHECK(drain.stats.returning == 1);
    CHECK(drain.admit(&s, end + 2 * e - 8001).phase == Phase::Leaving);
    CHECK(drain.admit(&s, end + 2 * e - 8000).phase == Phase::Hold);
    CHECK(drain.admit(&s, end + 2 * e - 7800).phase == Phase::Hold);
    CHECK(drain.stats.drains == 1 && drain.stats.leaving == 3);
    ++s.sequenceChanges;
    CHECK(drain.admit(&s, end + 4 * e - 7000).phase == Phase::Leaving);
    drain.released(tail, false, true, end + 4 * e);
    CHECK(drain.extra_us(end + 4 * e) == 0);
    CHECK(drain.admit(&s, t + kPeerScheduleStaleUS).phase == Phase::Unknown);
    CHECK(drain.admit(nullptr, t + kPeerScheduleStaleUS).phase == Phase::Unknown);
}

void he80() {
    for (unsigned ch : {6u, 36u, 44u, 149u}) {
        CHECK(awdl_he80_ready(true, ch, 80, true) == (ch == 44 || ch == 149));
        CHECK(!awdl_he80_ready(false, ch, 80, true));
        CHECK(!awdl_he80_ready(true, ch, 40, true));
        CHECK(!awdl_he80_ready(true, ch, 80, false));
    }
    RxDescInfo d{};
    d.data_rate = HwRateV1::HeNss2Mcs0 + 10;
    d.bw = 2;
    CHECK(received_he80(d));
    d.bw = 1;
    CHECK(!received_he80(d));
    d.bw = 2;
    d.icv_err = true;
    CHECK(!received_he80(d));
    d.icv_err = false;
    d.data_rate = HwRateV1::VhtNss2Mcs0 + 9;
    CHECK(!received_he80(d));

    // Exercise the actual 12-bit rate / 3-bit bandwidth descriptor path.
    // Count only MCS 0..11 on the two supported HE streams at 80 MHz.
    RxDescShortV2 raw{};
    std::array<uint8_t, sizeof(RxDescLongV2) + sizeof(RxDescPhyRptV2)> rx{};
    const auto decode = [&] {
        std::memcpy(rx.data(), &raw, sizeof(raw));
        return query_rxdesc_v2(rx.data());
    };
    for (uint32_t bw = 0; bw < 8; ++bw) {
        for (uint32_t rate = 0; rate < 4096; ++rate) {
            raw.dword4 = (rate << 20) | (bw << 12);
            const auto decoded = decode();
            const bool he = (rate >= 0x300 && rate <= 0x30b) || (rate >= 0x320 && rate <= 0x32b);
            CHECK(received_he80(decoded) == (bw == 2 && he));
        }
    }
    raw.dword4 = (0x329u << 20) | (2u << 12);
    raw.dword3 = kBeRxdCrc32Err;
    CHECK(!received_he80(decode()));

    // The receive advertisement must not unlock HE transmission. The VHT
    // probe's exact two-stream rate must fit both fields of the TXWD.
    std::array<uint8_t, 1500> frame{};
    frame[0] = 0x88;
    CHECK(!build_tx_mpdu_desc(frame, HwRateV1::HeNss2Mcs0, 2, false));
    auto tx = build_tx_mpdu_desc(frame, Probe::kFast, 2, false);
    CHECK(tx && !tx->no_ack && tx->use_rate);
    tx->agg_en = true;
    TxWdBodyV2 body{};
    TxWdInfoV2 info{};
    std::array<uint8_t, sizeof(body) + sizeof(info)> wd{};
    fill_txdesc_v2(*tx, wd.data());
    std::memcpy(&body, wd.data(), sizeof(body));
    std::memcpy(&info, wd.data() + sizeof(body), sizeof(info));
    CHECK(((body.dword7 >> 16) & 0xfffu) == 0x228u);
    CHECK(((body.dword7 >> 28) & 7u) == 2u);
    CHECK(((info.dword1 >> 16) & 0xfffu) == 0x228u);
}
} // namespace

void test_awdl_tuning() {
    capability_maps();
    rate_probe();
    rate_loss_patterns();
    for (uint8_t ch : std::array<uint8_t, 2>{44, 149}) {
        schedule(ch);
        first_burst(ch, 4);
        first_burst(ch, 2);
        return_rate(ch);
        tail_depth(ch);
        recovery(ch);
    }
    he80();
}
