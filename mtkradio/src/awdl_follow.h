// SPDX-License-Identifier: GPL-2.0-only
/*
 * Following an iPhone between two channels (MT7921, mtk_main.cpp).
 *
 * An iPhone joined to a 5 GHz network spends many of its 16 AWDL entries on that network's
 * channel. During a transfer it takes AWDL data there too, so the card goes where the phone's
 * sequence says the phone is and sends in both places. awdld (OWL) sends unicast to a peer
 * only in the entries where the peer's sequence names awdld's own channel. It therefore gets
 * the phone's frames with the second channel written as AWDL's.
 */
#pragma once

#include <array>
#include <chrono>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <deque>
#include <map>
#include <string>
#include <utility>

#include "awdl_tx_window.h"

namespace awdl_follow {

using Clock = std::chrono::steady_clock;

/* In a 16-entry channel sequence (count, encoding, duplicate, step, fill, entries), the
 * entries naming `from` name `to`. True when any changed. */
inline bool map_chanseq(uint8_t *p, size_t n, uint8_t from, uint8_t to) {
  if (n < 6 || p[0] != 15 || p[2] != 0 || p[4] != 0xff || p[5] != 0xff) return false;
  const uint8_t enc = p[1];
  const size_t elen = enc == 0 ? 1 : (enc == 1 || enc == 3) ? 2 : 0;
  if (!elen || n < 6 + 16 * elen) return false;
  bool any = false;
  for (unsigned k = 0; k < 16; k++) {
    uint8_t &ch = p[6 + k * elen + (enc == 1 ? 1 : 0)];
    if (ch != from) continue;
    ch = to;
    any = true;
  }
  return any;
}

/* The same for the sequences of a peer's AWDL action frame: TLV 18, and the one TLV 4
 * carries after its fixed fields (32 bytes in from Apple, 33 from OWL). */
inline bool map_peer_frame(uint8_t *f, size_t len, uint8_t from, uint8_t to) {
  if (len < 40 || f[0] != 0xd0 || f[24] != 0x7f || f[28] != 0x08) return false;
  bool any = false;
  for (size_t i = 40; i + 3 <= len;) {
    const size_t n = size_t(f[i + 1]) | size_t(f[i + 2]) << 8;
    if (i + 3 + n > len) break;
    uint8_t *v = f + i + 3;
    if (f[i] == 18) any |= map_chanseq(v, n, from, to);
    else if (f[i] == 4 && n > 33)
      any |= map_chanseq(v + 32, n - 32, from, to) || map_chanseq(v + 33, n - 33, from, to);
    i += 3 + n;
  }
  return any;
}

/* Tells a transfer from the short exchanges around it (Bonjour, the accept question): it
 * starts after two half-seconds in a row with 40 or more unicast data frames each, and ends
 * after 8 s without one. An idle phone does not answer AWDL unicast on its router's channel,
 * and a check without the long tail loses the phone when a transfer stalls for a moment. */
class TransferDetector {
public:
  static constexpr uint64_t kWindowUs = 500000, kIdleUs = 8000000;
  static constexpr unsigned kFrames = 40, kWindows = 2;

  void note_frame(uint64_t now_us) {
    _frames++;
    _last_us = now_us;
  }

  void tick(uint64_t now_us) {
    if (_active && now_us - _last_us > kIdleUs) {
      _active = false;
      _busy = 0;
    }
    if (now_us - _window_us < kWindowUs) return;
    _busy = _frames >= kFrames ? _busy + 1 : 0;
    if (_busy >= kWindows) _active = true;
    _frames = 0;
    _window_us = now_us;
  }

  bool active() const { return _active; }
  bool quiet(uint64_t now_us) const { return !_last_us || now_us - _last_us > kIdleUs; }

private:
  uint64_t _window_us = 0, _last_us = 0;
  unsigned _frames = 0, _busy = 0;
  bool _active = false;
};

struct Phone {
  std::array<uint8_t, 6> mac{};
  awdl::PeerTxWindow window;
  TransferDetector transfer;
  uint64_t frames = 0;

  /* Its channels in our own 16 entries; `window` must be valid. `our_entry` gives ours a
   * number of microseconds from `at`. The two are compared in the middle of the phone's
   * entry, so a small offset between the clocks does not flip the result. */
  template <class OurEntry>
  std::array<uint8_t, 16> on_our_clock(Clock::time_point at, OurEntry &&our_entry) const {
    const auto to_middle = std::chrono::duration_cast<std::chrono::microseconds>(
        window.eaw_period / 2 - since_anchor(at) % window.eaw_period);
    const unsigned shift = (our_entry(to_middle.count()) - entry(at)) & 15u;
    std::array<uint8_t, 16> out{};
    for (unsigned k = 0; k < 16; k++) out[k] = window.channels[(k - shift) & 15u];
    return out;
  }

private:
  Clock::duration since_anchor(Clock::time_point at) const {
    return at - window.sampled + (window.eaw_period - window.remaining);
  }
  unsigned entry(Clock::time_point at) const {
    return static_cast<unsigned>((window.slot + since_anchor(at) / window.eaw_period) % 16);
  }
};

/* The peers heard lately on any channel, each with its channel sequence and clock, and the
 * one to follow. */
class Phones {
public:
  static constexpr size_t kMax = 8;

  void note_action(const uint8_t mac[6], const uint8_t *frame, size_t len, Clock::time_point at,
                   uint64_t now_us) {
    Phone *p = find(mac);
    if (!p) {
      /* The oldest one goes, but not the followed one or one that moved data lately. */
      for (Phone &q : _phones) {
        if (q.frames && (&q == _followed || !q.transfer.quiet(now_us))) continue;
        if (!p || q.window.sampled < p->window.sampled) p = &q;
      }
      if (!p) return;
      *p = Phone{};
      std::memcpy(p->mac.data(), mac, 6);
    }
    p->window.note_frame(frame, len, at);
    p->frames++;
  }

  /* A unicast data frame from or to a peer. */
  void note_data(const uint8_t mac[6], uint64_t now_us) {
    if (Phone *p = find(mac)) p->transfer.note_frame(now_us);
  }

  /* Chooses the phone to follow: one with a transfer, else the one heard most. It stays until
   * it falls out of step or another one has a transfer and it has none. */
  void tick(Clock::time_point at, uint64_t now_us) {
    const Phone *best = nullptr;
    for (Phone &p : _phones) {
      p.transfer.tick(now_us);
      if (!p.window.valid(at)) continue;
      if (!best || rank(p) > rank(*best)) best = &p;
    }
    if (_followed && _followed->window.valid(at) &&
        (_followed->transfer.active() || !best->transfer.active()))
      return;
    _followed = best;
  }

  /* Null when none is in step. */
  const Phone *followed(Clock::time_point at) const {
    return _followed && _followed->window.valid(at) ? _followed : nullptr;
  }

private:
  static std::pair<bool, uint64_t> rank(const Phone &p) { return {p.transfer.active(), p.frames}; }

  Phone *find(const uint8_t mac[6]) {
    for (Phone &p : _phones)
      if (p.frames && std::memcmp(p.mac.data(), mac, 6) == 0) return &p;
    return nullptr;
  }

  std::array<Phone, kMax> _phones{};
  const Phone *_followed = nullptr;
};

/* Which of 16 entries name `ch`. */
inline std::array<uint8_t, 16> entries_on(const std::array<uint8_t, 16> &channels, uint8_t ch) {
  std::array<uint8_t, 16> out{};
  for (unsigned k = 0; k < 16; k++) out[k] = channels[k] == ch;
  return out;
}

/* Whether 149-161 may be used in this country: the regions of the service's UNII3_REGIONS
 * (radio_backends.rs). An unknown one is not. */
inline bool unii3_allowed(std::string country) {
  for (char &c : country)
    if (c >= 'a' && c <= 'z') c = static_cast<char>(c - 'a' + 'A');
  static constexpr const char *kRegions[] = {"TW", "CN", "HK", "MO", "US", "CA", "MX", "BR",
                                             "AR", "CL", "CO", "PE", "KR", "SG", "MY", "TH",
                                             "VN", "PH", "ID", "IN", "AU", "NZ"};
  for (const char *r : kRegions)
    if (country == r) return true;
  return false;
}

/* Channels the card could not be tuned to. One is tried again after a while: the reason may
 * have been a busy firmware. */
class RefusedChannels {
public:
  static constexpr uint64_t kForUs = 60000000;

  void add(uint8_t ch, uint64_t now_us) { _until_us[ch] = now_us + kForUs; }
  bool has(uint8_t ch, uint64_t now_us) const {
    const auto it = _until_us.find(ch);
    return it != _until_us.end() && now_us < it->second;
  }

private:
  std::map<uint8_t, uint64_t> _until_us;
};

/* Unicast frames for a peer that is not where the card is. They wait here instead of holding
 * up those behind them, and go back in front, so each peer's frames keep their order. */
template <class Frame>
class SetAside {
public:
  /* Moves the first frame of `q` here. True when the oldest one had to go for it. */
  bool take_front(std::deque<Frame> &q, size_t max) {
    _frames.push_back(std::move(q.front()));
    q.pop_front();
    if (_frames.size() <= max) return false;
    _frames.pop_front();
    return true;
  }
  void give_back(std::deque<Frame> &q) {
    for (; !_frames.empty(); _frames.pop_back()) q.push_front(std::move(_frames.back()));
  }

private:
  std::deque<Frame> _frames;
};

/* The channel to use beside AWDL's during a transfer, 0 for none: the one the phone names most
 * (as mtradio on the MT7925), not `refused` and in 149-161 only where `unii3`. A sequence that
 * stops naming `current` leaves its entries empty rather than turning the plan off. */
inline uint8_t second_channel(const Phone &p, uint8_t awdl_ch, uint8_t current,
                              const RefusedChannels &refused, uint64_t now_us, bool unii3) {
  if (awdl_ch <= 14) return 0;
  const auto usable = [&](uint8_t ch) {
    return !refused.has(ch, now_us) && ch != 165 && (ch < 149 || unii3); /* 165 has no 80 MHz */
  };
  awdl::PeerTxWindow w = p.window;
  for (uint8_t &ch : w.channels)
    if (ch != awdl_ch && !usable(ch)) ch = 0;
  uint8_t away[16];
  const uint8_t ch = w.secondary_5g_channel(awdl_ch, away);
  if (ch) return ch;
  return current && usable(current) ? current : uint8_t{0};
}

} // namespace awdl_follow
