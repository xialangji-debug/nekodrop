// SPDX-License-Identifier: GPL-2.0-only
// nekodrop NPP-Radio v1 daemon for Intel Wireless-AC 9560 (8086:A370, 9000-series).
// Speaks winawdl's \\.\pipe\winawdl-radio + SHM protocol to awdld.exe.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <timeapi.h>

#include <algorithm>
#include <array>
#include <atomic>
#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <deque>
#include <filesystem>
#include <mutex>
#include <span>
#include <string>
#include <string_view>
#include <thread>
#include <vector>

#include "awdl_policy.h"
#include "iwm.h"
#include "pipe_server.h"
#include "plat.h"
#include "radio_link.h"

namespace {

std::atomic<bool> g_stop{false};

BOOL WINAPI ctrl_handler(DWORD) {
  g_stop.store(true);
  return TRUE;
}

bool service_stdin_available() {
  const HANDLE h = GetStdHandle(STD_INPUT_HANDLE);
  return h != nullptr && h != INVALID_HANDLE_VALUE && GetFileType(h) == FILE_TYPE_PIPE;
}

void read_service_stdin() {
  const HANDLE h = GetStdHandle(STD_INPUT_HANDLE);
  std::string pending;
  std::array<char, 256> buf{};
  while (!g_stop.load()) {
    DWORD avail = 0;
    if (!PeekNamedPipe(h, nullptr, 0, nullptr, &avail, nullptr)) break;
    if (avail == 0) {
      Sleep(10);
      continue;
    }
    const DWORD req = (std::min)(avail, static_cast<DWORD>(buf.size()));
    DWORD got = 0;
    if (!ReadFile(h, buf.data(), req, &got, nullptr) || got == 0) break;
    pending.append(buf.data(), got);
    for (;;) {
      const size_t nl = pending.find('\n');
      if (nl == std::string::npos) break;
      std::string line = pending.substr(0, nl);
      pending.erase(0, nl + 1);
      if (!line.empty() && line.back() == '\r') line.pop_back();
      if (line == "quit") {
        g_stop.store(true);
        return;
      }
    }
  }
  if (!pending.empty() && pending.back() == '\r') pending.pop_back();
  if (pending == "quit") g_stop.store(true);
}

void log_line(const std::string &s) {
  std::printf("radio: %s\n", s.c_str());
  std::fflush(stdout);
}

std::filesystem::path exe_dir() {
  wchar_t p[MAX_PATH]{};
  const DWORD n = GetModuleFileNameW(nullptr, p, MAX_PATH);
  if (n == 0 || n >= MAX_PATH) return L".";
  return std::filesystem::path(p).parent_path();
}

std::string resolve_firmware_path(const std::string &explicit_dir) {
  static constexpr const char *kNames[] = {
      "iwlwifi-9000-pu-b0-jf-b0-46.ucode",
      "iwm-9000-46",
  };
  std::vector<std::filesystem::path> cands;
  if (!explicit_dir.empty()) {
    const std::filesystem::path p(explicit_dir);
    for (const char *name : kNames) cands.push_back(p / name);
    cands.push_back(p);
  }
  const auto ed = exe_dir();
  for (const char *name : kNames) cands.push_back(ed / "firmware" / name);
  for (const char *name : kNames) cands.push_back(ed / name);
  cands.push_back(ed / ".." / ".." / "third_party" / "linux-firmware-iwm9000" / kNames[0]);
  cands.push_back(ed / ".." / ".." / "third_party" / "ForbiddenItlwm" / "itlwm" / "firmware" / kNames[1]);
  std::error_code ec;
  for (const auto &c : cands) {
    if (std::filesystem::is_regular_file(c, ec)) return c.string();
  }
  return cands.front().string();
}

uint16_t channel_to_mhz(uint8_t ch) {
  if (ch >= 1 && ch <= 13) return static_cast<uint16_t>(2407 + ch * 5);
  if (ch == 14) return 2484;
  return static_cast<uint16_t>(5000 + ch * 5);
}

#pragma pack(push, 1)
struct MinimalRadiotap {
  uint8_t version;
  uint8_t pad;
  uint16_t length;
  uint32_t present; /* bit 3 = Channel, bit 5 = Antenna signal (dBm) */
  uint16_t freq_mhz;
  uint16_t flags;
  int8_t dbm;
  uint8_t pad2;
};
#pragma pack(pop)
static_assert(sizeof(MinimalRadiotap) == 14);

struct TxRadiotapInfo {
  bool no_ack = false;
  uint8_t legacy_mbps_x2 = 0; /* 0 = unspecified */
  bool has_mcs = false;
  uint8_t mcs_idx = 0;
  uint8_t mcs_bw = 0; /* 0=20, 1=40 */
  bool mcs_sgi = false;
};

bool parse_tx_radiotap(std::span<const uint8_t> pkt, std::span<const uint8_t> &frame, TxRadiotapInfo &info) {
  if (pkt.size() < 8 || pkt[0] != 0) return false;
  const uint16_t rt_len = static_cast<uint16_t>(pkt[2] | (pkt[3] << 8));
  if (rt_len < 8 || rt_len >= pkt.size()) return false;
  frame = pkt.subspan(rt_len);
  if (frame.size() < 16) return false;

  info = TxRadiotapInfo{};
  info.no_ack = (frame[4] & 1u) != 0; /* multicast/broadcast */

  auto le32 = [&](size_t off) -> uint32_t {
    return uint32_t(pkt[off]) | (uint32_t(pkt[off + 1]) << 8) |
           (uint32_t(pkt[off + 2]) << 16) | (uint32_t(pkt[off + 3]) << 24);
  };
  const uint32_t present0 = le32(4);
  size_t pos = 8;
  uint32_t cur = present0;
  while (cur & (1u << 31)) {
    if (pos + 4 > rt_len) return false;
    cur = le32(pos);
    pos += 4;
  }

  struct Field { uint8_t align, size; };
  static constexpr std::array<Field, 22> kFields{{
      {8, 8}, {1, 1}, {1, 1}, {2, 4}, {2, 2}, {1, 1}, {1, 1}, {2, 2},
      {2, 2}, {2, 2}, {1, 1}, {1, 1}, {1, 1}, {1, 1}, {2, 2}, {2, 2},
      {1, 1}, {1, 1}, {4, 8}, {1, 3}, {4, 8}, {2, 12},
  }};
  for (size_t bit = 0; bit < kFields.size(); bit++) {
    if (!(present0 & (1u << bit))) continue;
    pos = (pos + kFields[bit].align - 1) & ~size_t(kFields[bit].align - 1);
    if (pos + kFields[bit].size > rt_len) return false;
    if (bit == 2 && pkt[pos] > 0) {
      info.legacy_mbps_x2 = pkt[pos];
    } else if (bit == 15) {
      const uint16_t tx_flags = static_cast<uint16_t>(pkt[pos] | (pkt[pos + 1] << 8));
      if (tx_flags & 0x0008u) info.no_ack = true;
    } else if (bit == 19) {
      const uint8_t known = pkt[pos];
      const uint8_t flags = pkt[pos + 1];
      const uint8_t mcs = pkt[pos + 2];
      if (known & 0x02u) {
        info.has_mcs = true;
        info.mcs_idx = mcs;
        info.mcs_bw = (known & 0x01u) ? (flags & 0x03u) : 0;
        info.mcs_sgi = (known & 0x04u) && ((flags & 0x04u) != 0);
      }
    }
    pos += kFields[bit].size;
  }
  return true;
}

enum class TxRateMode {
  Ht2ss,    /* HT MCS 15, 2SS ANT_AB, 20 MHz, SGI (0xE10F = 144.4 Mbps) */
  Ht2ssLgi, /* HT MCS 15, 2SS ANT_AB, 20 MHz, LGI (0xC10F = 130.0 Mbps) */
  Ht1ss,    /* HT MCS 7,  1SS ANT_A,  20 MHz, SGI (0x6107 = 72.2 Mbps)  */
  Ht40,     /* HT MCS 15, 2SS ANT_AB, 40 MHz, SGI (0xE90F = 300.0 Mbps) */
  Vht80,    /* VHT MCS 7, 2SS ANT_AB, 80 MHz, SGI+LDPC (0x0C00F017 = 650 Mbps) */
};

const char *tx_rate_mode_name(TxRateMode m) {
  switch (m) {
    case TxRateMode::Ht2ss: return "ht2ss (0xE10F, 144M)";
    case TxRateMode::Ht2ssLgi: return "ht2ss-lgi (0xC10F, 130M)";
    case TxRateMode::Ht1ss: return "ht1ss (0x6107, 72M)";
    case TxRateMode::Ht40: return "ht40 (0xE90F, 300M)";
    case TxRateMode::Vht80: return "vht80 (0x0C00F017, 650M)";
  }
  return "ht2ss";
}

uint32_t choose_iwm_rate(uint8_t ch, uint8_t active_width, uint8_t valid_ant, TxRateMode mode,
                         bool is_data, bool is_unicast, const TxRadiotapInfo &info) {
  const uint32_t single_ant = (valid_ant & 1u) ? IWM_RATE_MCS_ANT_A_MSK : IWM_RATE_MCS_ANT_B_MSK;
  const bool has_2ss = (valid_ant & 3u) == 3u;
  if (ch <= 14) {
    /* 2.4 GHz: 6 Mbps OFDM for AWDL actions, 24 Mbps OFDM for unicast data */
    if (is_data && is_unicast) return 0x09u | single_ant; /* 24 Mbps OFDM */
    return 0x0Du | single_ant; /* 6 Mbps OFDM (AWDL always uses OFDM even on Ch 6) */
  }
  /* 5 GHz */
  if (!is_data || !is_unicast) {
    /* AWDL PSF/MIF Action frames & multicast: 6 Mbps OFDM (rock solid!) */
    return 0x0Du | single_ant;
  }
  /* Unicast 5 GHz Data: ignore awdld's legacy radiotap rate hint (awdld stamps 12 Mbps
   * on every frame; iwxradio likewise overrides it with its HT/VHT data rate). */
  (void)info;
  if (has_2ss) {
    switch (mode) {
      case TxRateMode::Vht80:
        if (active_width >= 80) {
          return 0x07u | (1u << IWM_RATE_VHT_MCS_NSS_POS) | IWM_RATE_MCS_VHT_MSK |
                 IWM_RATE_MCS_LDPC_MSK | IWM_RATE_MCS_CHAN_WIDTH_80 | IWM_RATE_MCS_SGI_MSK |
                 IWM_RATE_MCS_ANT_AB_MSK;
        }
        [[fallthrough]];
      case TxRateMode::Ht40:
        if (active_width >= 40) {
          return 0x0Fu | IWM_RATE_MCS_HT_MSK | IWM_RATE_MCS_CHAN_WIDTH_40 |
                 IWM_RATE_MCS_SGI_MSK | IWM_RATE_MCS_ANT_AB_MSK;
        }
        [[fallthrough]];
      case TxRateMode::Ht2ss:
        return 0x0Fu | IWM_RATE_MCS_HT_MSK | IWM_RATE_MCS_SGI_MSK | IWM_RATE_MCS_ANT_AB_MSK;
      case TxRateMode::Ht2ssLgi:
        return 0x0Fu | IWM_RATE_MCS_HT_MSK | IWM_RATE_MCS_ANT_AB_MSK;
      case TxRateMode::Ht1ss:
        break;
    }
  }
  return 0x07u | IWM_RATE_MCS_HT_MSK | IWM_RATE_MCS_SGI_MSK | single_ant; /* HT MCS 7 SGI (72 Mbps) */
}

struct PendingCmd {
  uint16_t type = 0;
  std::vector<uint8_t> payload;
  uint64_t at_us = 0;
};

std::string mac_fmt(const uint8_t m[6]) {
  char buf[24];
  std::snprintf(buf, sizeof(buf), "%02x:%02x:%02x:%02x:%02x:%02x",
                m[0], m[1], m[2], m[3], m[4], m[5]);
  return buf;
}

} // namespace

int main(int argc, char **argv) {
  if (argc < 2) {
    std::fputs("usage: nekodrop-radio-iwm <channel> [--width 20|40|80] [--country XX] [--fw-dir DIR] [--bt-coex 1|2|3] [--tx-rate ht2ss|ht2ss-lgi|ht1ss|ht40|vht80] [--txop US]\n", stderr);
    return 2;
  }

  int init_ch = std::atoi(argv[1]);
  if (init_ch <= 0 || init_ch > 165) {
    std::fputs("nekodrop-radio-iwm: invalid channel\n", stderr);
    return 2;
  }

  int width = (init_ch <= 14) ? 20 : 80;
  int width_5g = 80;
  std::string country;
  std::string fw_dir;
  uint32_t bt_coex = IWM_BT_COEX_NW; /* Balanced network coex (enabled_modules=0, matches iwx; avoids starving BT/AirPods) */
  TxRateMode tx_rate_mode = TxRateMode::Ht2ss;
  uint16_t edca_txop_us = 3008; /* 3 ms BE TXOP burst (matches ForbiddenItlwm-iwm 9560 tuning; --txop 0 disables) */

  for (int i = 2; i < argc; i++) {
    const std::string_view a(argv[i]);
    if (a == "--width" && i + 1 < argc) {
      width = std::atoi(argv[++i]);
      if (width != 20 && width != 40 && width != 80) width = (init_ch <= 14) ? 20 : 80;
      if (init_ch > 14) width_5g = width;
    } else if (a == "--country" && i + 1 < argc) {
      country = argv[++i];
      for (char &c : country) if (c >= 'a' && c <= 'z') c = static_cast<char>(c - 'a' + 'A');
    } else if (a == "--fw-dir" && i + 1 < argc) {
      fw_dir = argv[++i];
    } else if (a == "--bt-coex" && i + 1 < argc) {
      bt_coex = static_cast<uint32_t>(std::atoi(argv[++i]));
      if (bt_coex > 3) bt_coex = IWM_BT_COEX_WIFI;
    } else if (a == "--tx-rate" && i + 1 < argc) {
      const std::string_view v(argv[++i]);
      if (v == "ht2ss") tx_rate_mode = TxRateMode::Ht2ss;
      else if (v == "ht2ss-lgi") tx_rate_mode = TxRateMode::Ht2ssLgi;
      else if (v == "ht1ss") tx_rate_mode = TxRateMode::Ht1ss;
      else if (v == "ht40") tx_rate_mode = TxRateMode::Ht40;
      else if (v == "vht80") tx_rate_mode = TxRateMode::Vht80;
    } else if (a == "--txop" && i + 1 < argc) {
      const int v = std::atoi(argv[++i]);
      if (v >= 0 && v <= 8160) edca_txop_us = static_cast<uint16_t>(v);
    } else if (a == "--he80" || a == "--json-events" || a == "--aggregate" ||
               a == "--fast-unlock" || a == "--coex-plan") {
      /* Accepted and ignored cleanly */
    } else if ((a == "--tx-window" || a == "--sta-config" || a == "--family") && i + 1 < argc) {
      i++; /* Accepted and ignored cleanly */
    }
  }

  SetConsoleCtrlHandler(ctrl_handler, TRUE);
  const bool hires = (timeBeginPeriod(1) == TIMERR_NOERROR);

  std::thread stdin_thread;
  if (service_stdin_available()) stdin_thread = std::thread(read_service_stdin);

  IwmOptions opt;
  opt.fw_path = resolve_firmware_path(fw_dir);
  opt.bt_coex = bt_coex;
  opt.edca_txop_us = edca_txop_us;
  opt.verbose = false;

  IwmDevice dev([](const std::string &s) { log_line(s); }, opt);

  auto shutdown = [&](bool failed) {
    g_stop.store(true);
    if (stdin_thread.joinable()) stdin_thread.join();
    dev.stop();
    if (hires) timeEndPeriod(1);
    return failed ? 1 : 0;
  };

  std::string err;
  if (!dev.start(err)) {
    log_line("firmware/DMA error: " + err);
    return shutdown(true);
  }
  if (g_stop.load()) return shutdown(false);

  if (country.size() == 2 && country != "ZZ" && country != "00") {
    dev.set_country(country);
    log_line("event: country " + country);
  }

  std::array<uint8_t, 6> own_mac = dev.hw_mac();
  own_mac[0] = (own_mac[0] | 0x02u) & ~0x01u;

  if (!dev.start_monitor(static_cast<uint8_t>(init_ch), static_cast<unsigned>(width), own_mac.data())) {
    log_line("firmware/DMA error: start_monitor failed");
    return shutdown(true);
  }
  if (g_stop.load()) return shutdown(false);

  auto stopping = []() -> bool { return g_stop.load(); };
  PipeServer pipe(RADIO_LINK_PIPE_NAME, stopping, 1u << 19);
  if (!pipe.valid()) {
    log_line("cannot create named pipe " RADIO_LINK_PIPE_NAME);
    return shutdown(true);
  }

  std::mutex pipe_mu;
  uint64_t pipe_session = 0;
  bool hello_sent = false;
  std::deque<PendingCmd> cmds;

  uint8_t active_ch = static_cast<uint8_t>(init_ch);
  uint8_t active_width = static_cast<uint8_t>(width);
  std::array<uint8_t, 6> bssid_filter{};
  bool filter_active = false;

  log_line("event: channel " + std::to_string(active_ch) + " active");
  log_line("tx-rate mode=" + std::string(tx_rate_mode_name(tx_rate_mode)) +
           " tx_ant=" + std::to_string(dev.valid_tx_ant()) +
           " edca_txop=" + std::to_string(edca_txop_us) + "us");
  log_line("ready on channel " + std::to_string(active_ch) + ", waiting for a client");

  std::thread reader([&]() {
    while (!stopping()) {
      if (!pipe.wait_for_client()) continue;
      {
        std::lock_guard lk(pipe_mu);
        const radio_link_hello hello{RADIO_LINK_VERSION, active_ch, active_width,
                                     {pipe.shm_cap_flag(), 0}};
        if (!pipe.send_hello(hello)) {
          pipe.drop_client();
          continue;
        }
        ++pipe_session;
        hello_sent = true;
        log_line(std::string("client connected (shm=") + (pipe.shm_cap_flag() ? "1)" : "0)"));
      }
      while (!stopping() && pipe.connected()) {
        radio_link_header hdr{};
        if (!pipe.read_exact(&hdr, sizeof(hdr))) break;
        if (hdr.length > RADIO_LINK_MAX_PAYLOAD) break;
        std::vector<uint8_t> payload(hdr.length);
        if (hdr.length && !pipe.read_exact(payload.data(), hdr.length)) break;
        std::lock_guard lk(pipe_mu);
        if (cmds.size() >= 4096) break;
        cmds.push_back({hdr.type, std::move(payload), now_us()});
      }
      {
        std::lock_guard lk(pipe_mu);
        hello_sent = false;
        cmds.clear();
        pipe.drop_client();
        log_line("client gone");
      }
    }
  });

  awdl::PeerCountry peer_country;
  std::array<uint8_t, 16> peer_seq{};
  unsigned peer_5g = 0;

  std::deque<PendingCmd> tx_q;
  std::deque<PendingCmd> local_q;
  uint64_t session = 0;
  bool client_addr_set = false;
  bool failed = false;

  uint64_t rx_total = 0, rx_awdl = 0, rx_fwd = 0, tx_sent = 0;
  uint64_t tx_boot_base = 0;
  uint64_t tx_hold_until_us = 0;
  unsigned recoveries = 0;
  auto last_recovery = std::chrono::steady_clock::now();
  auto last_stat = std::chrono::steady_clock::now();

  while (!stopping()) {
    local_q.clear();
    {
      std::lock_guard lk(pipe_mu);
      const uint64_t next_s = hello_sent ? pipe_session : 0;
      if (session != next_s) {
        session = next_s;
        tx_q.clear();
        client_addr_set = false;
        filter_active = false;
      }
      local_q.swap(cmds);
    }

    for (auto &c : local_q) {
      if (c.type == RADIO_LINK_TX) {
        if (tx_q.size() < 1024) tx_q.push_back(std::move(c));
      } else if (c.type == RADIO_LINK_SET_CHANNEL && c.payload.size() == 1) {
        const uint8_t next_ch = c.payload[0];
        if (next_ch != 0 && next_ch != active_ch) {
          const uint8_t next_w = static_cast<uint8_t>(next_ch <= 14 ? 20 : width_5g);
          if (!dev.set_channel(next_ch, next_w)) {
            log_line("channel move to " + std::to_string(next_ch) + " skipped (staying on " + std::to_string(active_ch) + ")");
          } else {
            tx_q.clear();
            std::lock_guard lk(pipe_mu);
            active_ch = next_ch;
            active_width = next_w;
            log_line("event: channel " + std::to_string(active_ch) + " active");
          }
        }
      } else if (c.type == RADIO_LINK_SET_ADDRESS && c.payload.size() == 6) {
        std::memcpy(own_mac.data(), c.payload.data(), 6);
        if (!dev.set_mac_address(own_mac.data())) {
          log_line("set_mac_address failed");
        } else {
          client_addr_set = true;
          log_line("address set to " + mac_fmt(own_mac.data()));
        }
      } else if (c.type == RADIO_LINK_SET_BSSID_FILTER && c.payload.size() == 6) {
        std::memcpy(bssid_filter.data(), c.payload.data(), 6);
        filter_active = std::any_of(bssid_filter.begin(), bssid_filter.end(),
                                    [](uint8_t b) { return b != 0; });
      }
    }

    if (client_addr_set) {
      std::lock_guard lk(pipe_mu);
      if (hello_sent && session == pipe_session) {
        PendingCmd shm_tx{RADIO_LINK_TX, {}, now_us()};
        while (tx_q.size() < 1024 && pipe.pop_shm_tx(shm_tx.payload)) {
          tx_q.push_back(std::move(shm_tx));
          shm_tx.payload.clear();
        }
      }
    }

    const uint64_t now = now_us();
    const uint64_t boot_acks = (dev.tx_acked_count() + dev.tx_failed_count() >= tx_boot_base)
                                   ? (dev.tx_acked_count() + dev.tx_failed_count() - tx_boot_base)
                                   : 0;
    const uint16_t max_inflight = (boot_acks < 25) ? 1u : 32u;
    if (now >= tx_hold_until_us) {
      while (client_addr_set && !tx_q.empty() && dev.tx_queued() < max_inflight) {
        const auto &c = tx_q.front();
        std::span<const uint8_t> frame;
        TxRadiotapInfo rt_info;
        if (parse_tx_radiotap(c.payload, frame, rt_info) && frame.size() >= 24) {
          const bool is_data = (frame[0] & 0x0Cu) == 0x08u;
          const bool is_unicast = (frame[4] & 1u) == 0;
          if (!is_data && now > c.at_us && (now - c.at_us) > 40000) {
            tx_q.pop_front();
            continue;
          }
          const uint32_t rate = choose_iwm_rate(active_ch, active_width, dev.valid_tx_ant(),
                                                tx_rate_mode, is_data, is_unicast, rt_info);
          const bool expect_ack = is_unicast && !rt_info.no_ack;
          if (dev.transmit_frame(frame.data(), frame.size(), expect_ack, rate)) {
            tx_sent++;
          }
        }
        tx_q.pop_front();
      }
    }

    bool any_rx = false;
    const int n = dev.poll([&](const IwmRxFrame &f) {
      rx_total++;
      if (f.len < 24) return;
      /* Drop own transmitted frames */
      if (std::memcmp(f.data + 10, own_mac.data(), 6) == 0) return;

      /* Optional BSSID filter (addr3) */
      if (filter_active && std::memcmp(f.data + 16, bssid_filter.data(), 6) != 0) return;

      if (awdl::is_awdl_action(f.data, f.len)) {
        rx_awdl++;
        std::array<uint8_t, 16> slots{};
        if (awdl::peer_sequence(f.data, f.len, slots.data()) && slots != peer_seq) {
          peer_seq = slots;
          const unsigned pch = awdl::peer_channel(peer_seq.data());
          if (pch && pch != peer_5g) {
            peer_5g = pch;
            log_line("event: peer-channel " + std::to_string(pch));
          }
        }
        char cc[3]{};
        if (awdl::peer_country(f.data, f.len, cc) && peer_country.note(cc)) {
          log_line("event: peer-country " + std::string(peer_country.confirmed));
          /* Do NOT call dev.set_country() recursively inside dev.poll()!
           * Calling send_cmd(MCC_UPDATE) re-enters poll_once() and asserts LMAC on 9560. */
        }
      }

      if (!client_addr_set) return;

      MinimalRadiotap rt{};
      rt.version = 0;
      rt.length = sizeof(rt);
      rt.present = (1u << 3) | (1u << 5);
      rt.freq_mhz = channel_to_mhz(f.channel ? f.channel : active_ch);
      rt.flags = (active_ch <= 14) ? 0x0080u : 0x0100u;
      rt.dbm = f.rssi_dbm;

      if (pipe.queue_rx({reinterpret_cast<const uint8_t *>(&rt), sizeof(rt)},
                        {f.data, f.len})) {
        rx_fwd++;
        any_rx = true;
      }
    });

    if (n < 0 || !dev.healthy()) {
      const auto err_tp = std::chrono::steady_clock::now();
      if (std::chrono::duration_cast<std::chrono::seconds>(err_tp - last_recovery).count() >= 15) {
        recoveries = 0;
      }
      if (recoveries < 8) {
        recoveries++;
        last_recovery = err_tp;
        tx_q.clear();
        std::string rec_err;
        if (dev.recover(rec_err)) {
          /* Discard stale TX frames that piled up in SHM/pipe during recovery,
           * then let the freshly booted LMAC settle 150 ms before resuming TX. */
          {
            std::lock_guard lk(pipe_mu);
            std::vector<uint8_t> junk;
            while (pipe.pop_shm_tx(junk)) junk.clear();
            cmds.erase(std::remove_if(cmds.begin(), cmds.end(),
                                      [](const PendingCmd &pc) { return pc.type == RADIO_LINK_TX; }),
                       cmds.end());
          }
          tx_boot_base = dev.tx_acked_count() + dev.tx_failed_count();
          tx_hold_until_us = now_us() + 150000;
          continue;
        }
        log_line("firmware/DMA error: recovery failed: " + rec_err);
      } else {
        log_line("firmware/DMA error: device unhealthy");
      }
      failed = true;
      break;
    }
    if (any_rx) pipe.flush_send();

    const auto now_tp = std::chrono::steady_clock::now();
    if (std::chrono::duration_cast<std::chrono::seconds>(now_tp - last_stat).count() >= 10) {
      last_stat = now_tp;
      char rbuf[64];
      std::snprintf(rbuf, sizeof(rbuf), " data_rnf=0x%08X last_st=0x%04X",
                    dev.last_data_tx_rate(), dev.last_tx_status());
      log_line("stats ch=" + std::to_string(active_ch) + " rx=" + std::to_string(rx_total) +
               " awdl=" + std::to_string(rx_awdl) + " fwd=" + std::to_string(rx_fwd) +
               " tx=" + std::to_string(tx_sent) + " ack=" + std::to_string(dev.tx_acked_count()) +
               " fail=" + std::to_string(dev.tx_failed_count()) + rbuf);
    }

    if (n == 0 && tx_q.empty()) delay_us(200);
  }

  g_stop.store(true);
  if (reader.joinable()) reader.join();
  return shutdown(failed);
}
