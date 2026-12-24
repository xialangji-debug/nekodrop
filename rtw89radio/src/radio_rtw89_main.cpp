// SPDX-License-Identifier: GPL-2.0-only
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <timeapi.h>

#include "awdl_policy.h"
#include "awdl_schedule.h"
#include "pipe_server.h"
#include "radio_link.h"
#include "rtw8922a.h"
#include "rtw89_awdl_ba.h"
#include "rtw89_radiotap.h"
#include "rx_ba_reorder.h"
#ifdef RTW89_EXPERIMENTAL_STA
#include "rtw_station.h"
#include "wifi_sta.h"
#endif

#include <algorithm>
#include <array>
#include <atomic>
#include <chrono>
#include <cstdio>
#include <cstring>
#include <deque>
#include <filesystem>
#include <limits>
#include <memory>
#include <mutex>
#include <span>
#include <string>
#include <string_view>
#include <thread>
#include <vector>

namespace {

std::atomic<bool> g_stop{false};
#ifdef RTW89_EXPERIMENTAL_STA
std::atomic<bool> g_rejoin{false};

// This experiment accepts only the standard service data directory. The
// service creates a private run directory and also cleans up on failed starts.
bool service_config_path(const std::filesystem::path& path) {
    std::array<wchar_t, MAX_PATH> root{};
    const auto n = GetEnvironmentVariableW(L"ProgramData", root.data(), static_cast<DWORD>(root.size()));
    if (!n || n >= root.size()) return false;
    const std::filesystem::path base(root.data());
    if (!base.is_absolute() || path != base / L"nekodrop" / L"run" / L"sta.conf") return false;
    for (auto part = path;; part = part.parent_path()) {
        const auto attrs = GetFileAttributesW(part.c_str());
        if (attrs == INVALID_FILE_ATTRIBUTES || (attrs & FILE_ATTRIBUTE_REPARSE_POINT)) return false;
        if (part == path && (attrs & FILE_ATTRIBUTE_DIRECTORY)) return false;
        if (part == base) return true;
        if (part == part.root_path()) return false;
    }
}
#endif

bool service_stdin_available() {
    const HANDLE input = GetStdHandle(STD_INPUT_HANDLE);
    return input != nullptr && input != INVALID_HANDLE_VALUE &&
           GetFileType(input) == FILE_TYPE_PIPE;
}

void read_service_stdin() {
    const HANDLE input = GetStdHandle(STD_INPUT_HANDLE);
    std::string pending;
    std::array<char, 256> bytes{};
    while (!g_stop.load()) {
        DWORD available = 0;
        if (!PeekNamedPipe(input, nullptr, 0, nullptr, &available, nullptr)) break;
        if (available == 0) {
            Sleep(10);
            continue;
        }

        const DWORD requested = (std::min)(available, static_cast<DWORD>(bytes.size()));
        DWORD got = 0;
        if (!ReadFile(input, bytes.data(), requested, &got, nullptr) || got == 0) break;
        pending.append(bytes.data(), got);
        for (;;) {
            const size_t end = pending.find('\n');
            if (end == std::string::npos) break;
            std::string line = pending.substr(0, end);
            pending.erase(0, end + 1);
            if (!line.empty() && line.back() == '\r') line.pop_back();
#ifdef RTW89_EXPERIMENTAL_STA
            if (line == "rejoin") g_rejoin.store(true);
#endif
            if (line == "quit") {
                g_stop.store(true);
                return;
            }
        }
    }
    // A service may close the redirected pipe immediately after writing a
    // command without a trailing newline.
    if (!pending.empty() && pending.back() == '\r') pending.pop_back();
    if (pending == "quit") g_stop.store(true);
}

BOOL WINAPI console_ctrl_handler(DWORD ctrl_type) {
    switch (ctrl_type) {
    case CTRL_C_EVENT:
    case CTRL_BREAK_EVENT:
    case CTRL_CLOSE_EVENT:
    case CTRL_LOGOFF_EVENT:
    case CTRL_SHUTDOWN_EVENT:
        g_stop.store(true);
        return TRUE;
    default:
        return FALSE;
    }
}

void log_line(const std::string& msg) {
    std::printf("radio: %s\n", msg.c_str());
    std::fflush(stdout);
}

int decimal_arg(const char* text) {
    if (!text || !*text) return -1;
    int value = 0;
    for (const char* p = text; *p; ++p) {
        if (*p < '0' || *p > '9') return -1;
        const int digit = *p - '0';
        if (value > ((std::numeric_limits<int>::max)() - digit) / 10) return -1;
        value = value * 10 + digit;
    }
    return value;
}

std::filesystem::path exe_directory() {
    wchar_t path[MAX_PATH]{};
    const DWORD len = GetModuleFileNameW(nullptr, path, MAX_PATH);
    if (len == 0 || len >= MAX_PATH) return L".";
    return std::filesystem::path(path).parent_path();
}

std::filesystem::path resolve_firmware_dir(const std::filesystem::path& explicit_dir) {
    if (!explicit_dir.empty()) return explicit_dir;
    const auto beside_exe = exe_directory() / L"firmware";
    std::error_code ec;
    if (std::filesystem::exists(beside_exe / L"rtw8922a_fw-4.bin", ec) ||
        std::filesystem::exists(beside_exe / L"rtw8922a_fw.bin", ec)) {
        return beside_exe;
    }
    return L"third_party/linux-firmware-rtw8922a";
}

uint64_t now_us() {
#ifdef RTW89_EXPERIMENTAL_STA
    return rtw89::station_time_us();
#else
    static const auto start = std::chrono::steady_clock::now();
    return static_cast<uint64_t>(
        std::chrono::duration_cast<std::chrono::microseconds>(
            std::chrono::steady_clock::now() - start)
            .count());
#endif
}

struct PendingCmd {
    uint16_t type = 0;
    std::vector<uint8_t> payload;
    uint64_t at_us = 0;
};

constexpr size_t kMaxQueuedTx = 1024;

struct PeerSequenceObservation {
    rtw89::MacAddress source;
    std::array<uint8_t, 16> slots;

    bool operator==(const PeerSequenceObservation&) const = default;
};

struct PendingRxBaAction {
    enum class Kind { Addba, Delba } kind = Kind::Addba;
    awdl::AddbaRequest addba{};
    rtw89::MacAddress peer{};
    uint8_t tid = 0;
};

struct RxBaSession {
    bool active = false;
    rtw89::MacAddress peer{};
    uint8_t token = 0;
    uint16_t ssn = 0;
    uint16_t window = 0;
    bool amsdu = false;
};

int default_width_for_channel(int ch) {
    if (ch <= 14) return 20;
    return 80;
}

std::string mac_string(const rtw89::MacAddress& mac) {
    return rtw89::format_mac_address(mac);
}

} // namespace

int main(int argc, char** argv) {
#ifdef RTW89_EXPERIMENTAL_STA
    if (argc == 2 && std::string_view(argv[1]) == "--station-capability") {
        std::puts("rtw8922-sta-v1");
        return 0;
    }
#endif
    if (argc < 2) {
        std::fputs("usage: nekodrop-radio-rtw89 <channel> [--width 20|40|80] [--country XX] "
                   "[--fw-dir DIR] [--aggregate] [--no-tx-amsdu] [--no-rx-block-ack]\n",
                   stderr);
        return 2;
    }

    const int initial_ch = decimal_arg(argv[1]);
    if (initial_ch <= 0 || initial_ch > 165) {
        std::fputs("nekodrop-radio-rtw89: invalid initial channel\n", stderr);
        return 2;
    }

    int width = default_width_for_channel(initial_ch);
    int width_5ghz = 80;
    std::string country;
    bool aggregate = true;
    bool tx_amsdu = true;
    bool rx_block_ack = true;
#ifdef RTW89_EXPERIMENTAL_STA
    std::optional<std::string> sta_path;
    StaConfig sta_cfg;
#endif
    std::filesystem::path fw_dir_arg;
    for (int i = 2; i < argc; ++i) {
        const std::string_view arg(argv[i]);
        if (arg == "--width" && i + 1 < argc) {
            width = decimal_arg(argv[++i]);
            if (width != 20 && width != 40 && width != 80) {
                std::fputs("nekodrop-radio-rtw89: invalid --width\n", stderr);
                return 2;
            }
            width_5ghz = width;
        } else if (arg == "--country" && i + 1 < argc) {
            country = argv[++i];
            if (!rtw89::mac::valid_country_code(country)) {
                std::fputs("nekodrop-radio-rtw89: invalid --country\n", stderr);
                return 2;
            }
            for (char& c : country)
                if (c >= 'a' && c <= 'z') c = static_cast<char>(c - 'a' + 'A');
        } else if (arg == "--aggregate") {
            aggregate = true;
        } else if (arg == "--no-tx-amsdu") {
            tx_amsdu = false;
        } else if (arg == "--no-rx-block-ack") {
            rx_block_ack = false;
#ifdef RTW89_EXPERIMENTAL_STA
        } else if (arg == "--sta-config" && i + 1 < argc && !sta_path) {
            sta_path = argv[++i];
#endif
        } else if (arg == "--fw-dir" && i + 1 < argc) {
            fw_dir_arg = argv[++i];
        } else {
            std::fprintf(stderr, "nekodrop-radio-rtw89: unknown option %s\n", argv[i]);
            return 2;
        }
    }

    const auto band = initial_ch <= 13 ? rtw89::Band::Ghz2 : rtw89::Band::Ghz5;
    const auto init_chan = rtw89::make_channel(band, initial_ch, 0, width);
    if (!init_chan) {
        std::fputs("nekodrop-radio-rtw89: unsupported channel and width\n", stderr);
        return 2;
    }

#ifdef RTW89_EXPERIMENTAL_STA
    if (sta_path) {
        // Only consume the service's ephemeral run/sta.conf, never an arbitrary
        // user-supplied config. Reject unsupported setups before device.attach.
        const std::filesystem::path path(*sta_path);
        if (!service_config_path(path)) {
            log_line("station: expected the service's run/sta.conf");
            return 2;
        }
        std::string error;
        const bool loaded = sta_cfg.load(*sta_path, error);
        if (!loaded || !DeleteFileW(path.c_str()) || sta_cfg.tap.empty() || band != rtw89::Band::Ghz5 ||
            (initial_ch != 44 && initial_ch != 149) || sta_cfg.channel != initial_ch ||
            sta_cfg.max_width < static_cast<unsigned>(width)) {
            log_line("station: need a private config, a dedicated TAP and the same fixed 5 GHz channel");
            log_line("event: wifi failed");
            return 2;
        }
        sta_cfg.max_width = width;
        sta_cfg.he = false;
        sta_cfg.block_ack = false;
        // Use the shared, bounded single FIFO writer. The radio loop also
        // serves AWDL; a slow Windows WriteFile must not delay its Block Acks.
        sta_cfg.tap_writers = 1;
    }
#endif
    SetConsoleCtrlHandler(console_ctrl_handler, TRUE);
    const bool hires = timeBeginPeriod(1) == TIMERR_NOERROR;

    Rtw8922a device([](const std::string& s) { log_line(s); });
#ifdef RTW89_EXPERIMENTAL_STA
    RtwStation adapter(device);
    DeferredAwdl deferred;
    std::unique_ptr<WifiStation> sta;
    WifiStation::State published = WifiStation::State::Idle;
    uint64_t join_since = 0;
#endif
    std::thread service_reader;
    if (service_stdin_available()) service_reader = std::thread(read_service_stdin);
    auto shutdown = [&](bool failed) {
        g_stop.store(true);
        if (service_reader.joinable()) service_reader.join();
#ifdef RTW89_EXPERIMENTAL_STA
        device.set_station_rx({});
        if (sta) sta->stop();
        if (adapter.fatal()) failed = true;
#endif
        std::string close_error;
        if (!device.close(close_error)) {
            log_line("cleanup failed: " + close_error);
            failed = true;
        }
        if (hires) timeEndPeriod(1);
        return failed ? 1 : 0;
    };

    const auto fw_dir = resolve_firmware_dir(fw_dir_arg);
    std::string err;
    if (!device.attach(err) ||
        !device.power_on_and_efuse(err) ||
        !device.init_dma(err) ||
        !device.load_firmware(fw_dir, err) ||
        !device.start_mac_phy(err) ||
        !device.set_regulatory_domain(rtw89::mac::regulatory_domain_for_country(country), err) ||
        !device.set_channel(init_chan->band, init_chan->primary, init_chan->center,
                            init_chan->width_mhz, err) ||
        !device.set_monitor_rx(true, err)) {
        log_line("bring-up failed: " + err);
        return shutdown(true);
    }

    // A service may request stop while the card is still being brought up,
    // before the named-pipe reader exists.
    if (g_stop.load()) return shutdown(false);

    if (!country.empty()) {
        log_line("event: country " + country);
    }

    auto stopping = []() -> bool { return g_stop.load(); };
    PipeServer pipe(RADIO_LINK_PIPE_NAME, stopping, 1u << 19);
    if (!pipe.valid()) {
        log_line("bring-up failed: cannot create named pipe " RADIO_LINK_PIPE_NAME);
        return shutdown(true);
    }

    // Synchronize HELLO and reconnects with the main loop's data-plane access.
    std::mutex pipe_mu;
    uint64_t pipe_session = 0;
    bool hello_sent = false;
    std::deque<PendingCmd> cmds;

    uint8_t active_ch = static_cast<uint8_t>(initial_ch);
    uint8_t active_width = static_cast<uint8_t>(width);
    rtw89::MacAddress own_mac = device.mac_address();
    rtw89::MacAddress bssid_filter{};
    bool filter_active = false;
    bool client_address_set = false;
#ifdef RTW89_EXPERIMENTAL_STA
    if (sta_path) {
        // The station may keep the Windows MAC. Reserve a local AWDL address
        // while waiting for awdld's SET_ADDRESS, and use the normal AWDL filter.
        own_mac[0] = static_cast<uint8_t>((own_mac[0] | 2u) & 0xfeu);
        own_mac[5] ^= 0x80;
        if (!device.set_mac_address(own_mac, err)) {
            log_line("event: wifi failed");
            return shutdown(true);
        }
        sta = std::make_unique<WifiStation>(adapter, log_line);
        device.set_station_rx([&](auto raw, const auto& d) {
            deferred.capture(adapter, client_address_set, raw, d);
        });
        if (!sta->start(sta_cfg, err)) {
            log_line("station: start failed");
            log_line("event: wifi failed");
            return shutdown(true);
        }
        join_since = now_us();
    }
#endif

#ifdef RTW89_EXPERIMENTAL_STA
    // HE MPDUs already use the raw RX path. Only a running, wide, BA-capable
    // station can ask the service to offer HE80 through awdld's TLV 12.
    if (rtw89::awdl_he80_ready(sta != nullptr, active_ch, active_width, rx_block_ack))
        log_line("rtw8922-he80: rx-ready");
#endif
    log_line("event: channel " + std::to_string(active_ch) + " active");
    log_line("ready on channel " + std::to_string(active_ch) + ", waiting for a client");

    std::thread reader([&]() {
        while (!stopping()) {
            if (!pipe.wait_for_client()) continue;
            {
                std::lock_guard lk(pipe_mu);
                const radio_link_hello hello{RADIO_LINK_VERSION, active_ch, active_width,
                                             {pipe.shm_cap_flag(), 0}};
                if (!pipe.send(RADIO_LINK_HELLO, {reinterpret_cast<const uint8_t*>(&hello), sizeof(hello)})) {
                    pipe.drop_client();
                    continue;
                }
                ++pipe_session;
                hello_sent = true;
                log_line("client connected (" + std::string(pipe.shm_cap_flag() ? "shm=1" : "shm=0") + ")");
            }

            while (!stopping() && pipe.connected()) {
                radio_link_header hdr{};
                if (!pipe.read_exact(&hdr, sizeof(hdr))) break;
                if (hdr.length > RADIO_LINK_MAX_PAYLOAD) break;
                std::vector<uint8_t> payload(hdr.length);
                if (hdr.length && !pipe.read_exact(payload.data(), hdr.length)) break;
                std::lock_guard lk(pipe_mu);
                if (cmds.size() == 4096) break;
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
    std::array<PeerSequenceObservation, 16> peer_observations{};
    size_t peer_observations_logged = 0;

    uint64_t rx_total = 0;
    uint64_t rx_self = 0;
    uint64_t rx_awdl = 0;
    uint64_t rx_data = 0;
    uint64_t rx_awdl_data = 0;
    uint64_t rx_awdl_group = 0;
    uint64_t rx_awdl_to_us = 0;
    uint64_t rx_awdl_a1_match = 0;
    uint64_t rx_to_us = 0;
    uint64_t rx_a1_match = 0;
    uint64_t rx_crc = 0;
    uint64_t rx_icv = 0;
    uint64_t rx_converted = 0;
    uint64_t tx_sent = 0;
    uint64_t tx_data_sent = 0;
    uint64_t tx_stale = 0;
    uint64_t tx_invalid = 0;

    std::deque<PendingCmd> tx_q;
    std::deque<PendingCmd> local_q;
    std::vector<uint8_t> rx_batch;
    auto last_report = std::chrono::steady_clock::now();
    uint64_t last_bulk_report = 0;
    uint64_t session = 0;
    bool failed = false;
    std::optional<rtw89::AwdlBaTx> ba;
    mtk::RxBaReorder rx_reorder;
#ifdef RTW89_EXPERIMENTAL_STA
    rtw89::configure_awdl_rx(rx_reorder);
    rtw89::AwdlBurst burst;
    rtw89::AwdlSamples samples;
    rtw89::AwdlWait wait;
    std::vector<uint8_t> tap_frame;
    uint64_t tx_busy = 0, tx_overflow = 0, tx_peak = 0;
    uint64_t preflight = 0, tx_ba_bytes = 0, rx_ba_bytes = 0, rx_ba_retries = 0;
    uint64_t rx_he80 = 0, rx_he80_retry = 0, tail_holds = 0;
    uint64_t he_baseline = 0;
    bool he_notified = false;
    uint64_t early_ba = 0, deferred_ba = 0, return_polls = 0, recovery_holds = 0;
#endif
    std::array<RxBaSession, 8> rx_ba_sessions{};
    std::deque<PendingRxBaAction> rx_ba_actions;
    uint16_t rx_ba_mgmt_seq = 0;
    uint64_t rx_ba_frames = 0;
    uint16_t rx_ba_last_rate = rtw89::HwRateV1::Ofdm6;
    uint64_t last_rx_ba_report = 0;
    bool rx_ba_aggregate_logged = false;
    awdl_sched::PeerSchedule ba_schedule{};
    ba_schedule.assumeZero = true;
    std::optional<rtw89::MacAddress> ba_schedule_peer;
    uint32_t ba_payload_frames = 0;
    uint64_t ba_received = 0;
    bool ba_configured = false;
    std::vector<uint8_t> qos_frame;

    const auto reset_rx_ba = [&] {
        rx_reorder.clear();
        rx_ba_sessions = {};
        rx_ba_actions.clear();
        rx_ba_aggregate_logged = false;
    };

    while (!stopping()) {
        local_q.clear();
        bool session_changed = false;
        {
            std::lock_guard lk(pipe_mu);
            const uint64_t next_session = hello_sent ? pipe_session : 0;
            if (session != next_session) {
                session_changed = true;
                session = next_session;
                tx_q.clear();
                client_address_set = false;
                filter_active = false;
            }
            local_q.swap(cmds);
        }
        if (session_changed) {
#ifdef RTW89_EXPERIMENTAL_STA
            he_baseline = rx_he80;
            he_notified = false;
            deferred.discard();
#endif
            reset_rx_ba();
            ba.reset();
            ba_schedule.reset();
            ba_schedule_peer.reset();
            ba_payload_frames = 0;
            ba_configured = false;
            if (!device.end_all_ba(err)) {
                log_line("Block Ack teardown failed: " + err);
                failed = true;
                break;
            }
        }

        for (auto& c : local_q) {
            if (c.type == RADIO_LINK_TX) {
                if (tx_q.size() < kMaxQueuedTx) tx_q.push_back(std::move(c));
#ifdef RTW89_EXPERIMENTAL_STA
                else ++tx_overflow;
#endif
            } else if (c.type == RADIO_LINK_SET_CHANNEL && c.payload.size() == 1) {
                const int next_ch = c.payload[0];
                // A zero AWDL schedule entry is idle, so stay on the current channel.
                if (next_ch != 0 && next_ch != active_ch) {
#ifdef RTW89_EXPERIMENTAL_STA
                    if (sta) {
                        log_line("station: refusing off-channel AWDL request");
                        failed = true;
                        break;
                    }
#endif
                    const int next_w = next_ch <= 13 ? 20 : width_5ghz;
                    const auto next_b = next_ch <= 13 ? rtw89::Band::Ghz2 : rtw89::Band::Ghz5;
                    if (const auto ch_obj = rtw89::make_channel(next_b, next_ch, 0, next_w)) {
                        if (!device.set_channel(ch_obj->band, ch_obj->primary, ch_obj->center,
                                                ch_obj->width_mhz, err)) {
                            log_line("channel move to " + std::to_string(next_ch) + " failed: " + err);
                            failed = true;
                            break;
                        } else {
                            ba.reset();
                            ba_schedule.reset();
                            ba_schedule_peer.reset();
                            ba_payload_frames = 0;
                            ba_configured = false;
                            reset_rx_ba();
                            tx_q.clear();
                            std::lock_guard lk(pipe_mu);
                            active_ch = static_cast<uint8_t>(next_ch);
                            active_width = static_cast<uint8_t>(next_w);
                            log_line("event: channel " + std::to_string(active_ch) + " active");
                        }
                    } else {
                        log_line("unsupported channel " + std::to_string(next_ch));
                    }
                }
            } else if (c.type == RADIO_LINK_SET_ADDRESS && c.payload.size() == own_mac.size()) {
                rtw89::MacAddress mac;
                std::ranges::copy(c.payload, mac.begin());
#ifdef RTW89_EXPERIMENTAL_STA
                if (sta && adapter.conflicts(mac)) {
                    log_line("station: conflicting AWDL address");
                    failed = true;
                    break;
                }
#endif
                if (!device.set_mac_address(mac, err)) {
                    log_line("set_mac_address failed: " + err);
                    failed = true;
                    break;
                }
#ifdef RTW89_EXPERIMENTAL_STA
                deferred.discard();
#endif
                own_mac = mac;
                ba.reset();
                ba_payload_frames = 0;
                ba_configured = false;
                reset_rx_ba();
                client_address_set = true;
                log_line("address set to " + mac_string(own_mac));
            } else if (c.type == RADIO_LINK_SET_BSSID_FILTER && c.payload.size() == bssid_filter.size()) {
#ifdef RTW89_EXPERIMENTAL_STA
                deferred.discard();
#endif
                std::ranges::copy(c.payload, bssid_filter.begin());
                filter_active = std::any_of(bssid_filter.begin(), bssid_filter.end(),
                                            [](uint8_t b) { return b != 0; });
            }
        }
        if (failed) break;

        // awdld sends SET_ADDRESS over the pipe before it publishes TX in SHM.
        // Wait for the new MAC to take effect before sending that client's frames.
        if (client_address_set) {
            std::lock_guard lk(pipe_mu);
            if (hello_sent && session == pipe_session) {
                PendingCmd shm_tx{RADIO_LINK_TX, {}, now_us()};
                while (tx_q.size() < kMaxQueuedTx && pipe.pop_shm_tx(shm_tx.payload)) {
                    tx_q.push_back(std::move(shm_tx));
                    shm_tx.payload.clear();
                }
            }
        }

        const uint64_t now = now_us();
        const auto tuned = device.current_channel();
#ifdef RTW89_EXPERIMENTAL_STA
        tx_peak = (std::max)(tx_peak, static_cast<uint64_t>(tx_q.size()));
        wait.polled(now);
#endif
        if (ba) {
            const auto& stats = device.tx_stats();
            ba->note_frame_count(now, ba_payload_frames);
            const bool asking = ba->asking();
            const unsigned asks = ba->ask_count();
            ba->tick(now, tx_q.size(), !device.tx_idle());
            if (asking && ba->cooldown())
                log_line("TX Block Ack: no response after " + std::to_string(asks) + " requests");
            if (ba->setup_pending()) {
                if (device.begin_tx_ba(ba->peer(), ba->negotiated_window(), err)) {
                    ba->confirm_setup(now, stats.ampdu_submitted, stats.ampdu_acked);
                    ba_configured = true;
                    log_line("TX Block Ack negotiated, window " + std::to_string(ba->negotiated_window()) +
                             ", A-MSDU=" + std::to_string(ba->amsdu_active()));
                } else {
                    log_line("TX Block Ack peer setup failed: " + err);
                    ba->request_delba(now, true);
                    ba_configured = true; // Complete any partial firmware teardown.
                }
            }
            if (ba->tx_stalled(stats.ampdu_submitted, stats.ampdu_acked)) {
                log_line("TX Block Ack made no progress, returning to single frames");
                ba->request_delba(now, true);
            }
            if (ba_configured && !ba->active()) {
                if (!device.end_tx_ba(err)) {
                    log_line("TX Block Ack teardown failed: " + err);
                    failed = true;
                    break;
                }
                ba_configured = false;
            }
            std::array<uint8_t, rtw89::AwdlBaTx::kManagementFrameLength> action{};
            size_t len = 0;
            const bool peer_away = ba_schedule_peer == ba->peer() && ba_schedule.shouldPause(now);
            if (ba->delba_pending()) {
                if (!peer_away) len = ba->build_delba(action.data(), action.size());
#ifdef RTW89_EXPERIMENTAL_STA
            } else if (peer_away && ba->defer_first_ask(now, awdl_sched::kPeerPauseCeilingUS)) {
                ++deferred_ba;
#endif
            } else if (ba->ask_count() == 0 || !peer_away) {
                len = ba->build_addba_request(action, now);
            }
            if (len) {
                const auto result = device.transmit(std::span(action).first(len), rtw89::HwRateV1::Ofdm12,
                                                    0, false, err);
                if (result == Rtw8922a::TxResult::Failed) {
                    log_line("TX Block Ack action failed: " + err);
                    failed = true;
                    break;
                }
                if (ba->delba_pending()) ba->confirm_delba_submitted(result == Rtw8922a::TxResult::Submitted);
                else if (ba->ask_count() == 1 && result == Rtw8922a::TxResult::Submitted)
                    log_line("TX Block Ack requested");
            }
        }
        while (client_address_set && !tx_q.empty()) {
            const auto& c = tx_q.front();
            std::span<const uint8_t> frame;
            rtw89::radiotap::TxParams tx_params{};
            if (rtw89::radiotap::parse_tx_radiotap(c.payload, frame, tx_params) &&
                frame.size() >= 24 &&
                std::memcmp(frame.data() + 10, own_mac.data(), own_mac.size()) == 0 &&
                tuned && tx_params.matches_primary(tuned->bw, tuned->primary_subband_index)) {
                const bool is_data = (frame[0] & 0x0cu) == 0x08u;
                if (!is_data && now > c.at_us && now - c.at_us > 40000) {
                    ++tx_stale;
                    tx_q.pop_front();
                    continue;
                }
                const auto rt_len = static_cast<uint16_t>(c.payload.size() - frame.size());
                const bool ba_candidate = aggregate && tuned->width_mhz == 80 && frame.size() >= 1200 &&
                    frame[0] == 0x08 && (frame[1] & 3u) == 0 && !(frame[4] & 1u) && !tx_params.no_ack &&
                    tx_params.hw_rate == rtw89::HwRateV1::Ofdm12 &&
                    std::memcmp(frame.data() + 16, rtw89::kAwdlBssid.data(), rtw89::kAwdlBssid.size()) == 0;
                if (ba_candidate) {
                    rtw89::MacAddress peer{};
                    std::memcpy(peer.data(), frame.data() + 4, peer.size());
                    if (!ba) ba.emplace(own_mac, peer, rtw89::kAwdlBssid, tx_amsdu);
                    else if (ba->peer() != peer && !ba_configured && !ba->asking() &&
                             !ba->setup_pending() && !ba->delba_pending()) {
                        ba->set_peer(peer, now);
                        ba_payload_frames = 0;
                    }
                }
#ifdef RTW89_EXPERIMENTAL_STA
                // Seed at zero *before* the first payload gets through. If
                // the first sample is taken after a whole SHM batch, the
                // shared bulk detector ignores that entire first batch.
                if (ba_candidate && !ba->bulk_detector().last_us)
                    ba->note_frame_count(now, ba_payload_frames);
#endif
                const bool ba_peer = ba_candidate &&
                    std::memcmp(frame.data() + 4, ba->peer().data(), ba->peer().size()) == 0;
#ifdef RTW89_EXPERIMENTAL_STA
                if (ba_peer && ba->defer_first_ask(now, awdl_sched::kPeerPauseCeilingUS) &&
                    ba_schedule_peer == ba->peer() && ba_schedule.shouldPause(now)) {
                    wait.block(rtw89::AwdlWait::Reason::PeerAway, now_us());
                    break; // Keep both the unsent payload and the first request.
                }
#endif
                if (ba_peer && ba->active()) {
                    const auto* schedule = ba_schedule_peer == ba->peer() ? &ba_schedule : nullptr;
                    const auto at = now_us();
#ifdef RTW89_EXPERIMENTAL_STA
                    if (sta ? device.hold_aggregate(schedule, at) : schedule && schedule->shouldPause(at)) {
#else
                    if (schedule && schedule->shouldPause(at)) {
#endif
#ifdef RTW89_EXPERIMENTAL_STA
                        wait.block(rtw89::AwdlWait::Reason::PeerAway, at);
#endif
                        break;
                    }
#ifdef RTW89_EXPERIMENTAL_STA
                    // A full BA window cannot move until the next poll. Keep both
                    // MSDUs and the sequence untouched; flush the batch below.
                    if (device.awdl_aggregate_blocked()) {
                        ++tx_busy;
                        ++preflight;
                        wait.block(rtw89::AwdlWait::Reason::Full, now_us());
                        break;
                    }
                    // Keep both MSDUs and their sequence in the host queue
                    // until there is airtime; never delay STA/control sends.
                    if (sta && device.awdl_tail_full(schedule)) {
                        ++tail_holds;
                        wait.block(rtw89::AwdlWait::Reason::Tail, at);
                        break;
                    }
                    if (sta && device.awdl_recovering(schedule)) {
                        ++recovery_holds;
                        wait.block(rtw89::AwdlWait::Reason::Recovery, now_us());
                        break;
                    }
#endif
                }
                bool amsdu = false;
                if (ba_peer && ba->amsdu_active() && tx_q.size() >= 2) {
                    // Use only the next queued frame so pairing adds no wait or reordering.
                    std::span<const uint8_t> next_frame;
                    rtw89::radiotap::TxParams next_params{};
                    if (rtw89::radiotap::parse_tx_radiotap(tx_q[1].payload, next_frame, next_params) &&
                        next_frame.size() >= 1200 && !next_params.no_ack &&
                        next_params.hw_rate == tx_params.hw_rate && next_params.bw == tx_params.bw &&
                        next_params.gi_ltf == tx_params.gi_ltf &&
                        next_params.matches_primary(tuned->bw, tuned->primary_subband_index)) {
                        amsdu = ba->prepare_amsdu_data(frame, next_frame, qos_frame);
                    }
                }
                const bool qos = amsdu || (ba_peer && ba->prepare_qos_data(frame, qos_frame));
                const auto sent = device.transmit(qos ? std::span<const uint8_t>(qos_frame) : frame,
                                                  tx_params.hw_rate, tx_params.bw,
                                                  tx_params.no_ack, err, tx_params.gi_ltf, rt_len,
                                                  Rtw8922a::TxPublish::BatchData,
                                                  qos ? Rtw8922a::TxRatePolicy::AggregateBulk :
                                                        Rtw8922a::TxRatePolicy::AdaptiveBulk);
                if (qos) ba->confirm_qos_submission(sent == Rtw8922a::TxResult::Submitted, now);
                if (sent == Rtw8922a::TxResult::Busy) {
#ifdef RTW89_EXPERIMENTAL_STA
                    ++tx_busy;
                    wait.block(rtw89::AwdlWait::Reason::Full, now_us());
#endif
                    break; // Retain both MSDUs and poll for TX completions.
                }
                if (qos && sent == Rtw8922a::TxResult::InvalidFrame) {
                    log_line("TX Block Ack frame rejected, returning to single frames: " + err);
                    ba->request_delba(now, true);
                    break; // Retain the original frame for the single-frame path.
                }
                if (sent == Rtw8922a::TxResult::Failed) {
                    log_line("TX failed: " + err);
                    failed = true;
                    break;
                }
                if (sent == Rtw8922a::TxResult::Submitted) {
                    ++tx_sent;
                    if (is_data) ++tx_data_sent;
                    if (ba_peer) ba_payload_frames += amsdu ? 2u : 1u;
#ifdef RTW89_EXPERIMENTAL_STA
                    if (qos) tx_ba_bytes += qos_frame.size();
                    if (!qos && ba_peer && !ba->bulk() && ba->note_frame_count(now, ba_payload_frames)) {
                        // At the shared 6-frame threshold, publish the batch,
                        // poll RX, then run the existing negotiation path.
                        ++early_ba;
                        tx_q.pop_front(); // One successfully submitted plain frame.
                        break;
                    }
#endif
                    if (amsdu) tx_q.pop_front(); // One extra dequeue for the paired MSDU.
                }
                if (sent == Rtw8922a::TxResult::InvalidFrame) ++tx_invalid;
            } else {
                ++tx_invalid;
            }
            tx_q.pop_front();
        }
        if (failed) break;
        // Publish queued data before polling for completions, even when the ring filled.
        if (!device.flush_tx(err)) {
            log_line("TX flush failed: " + err);
            failed = true;
            break;
        }

        rx_batch.clear();
        uint64_t got = 0;
        bool country_confirmed = false;
        const Rtw8922a::RawRxHandler receive =
            [&](std::span<const uint8_t> raw, const rtw89::RxDescInfo& desc) {
                ++got;
                if (desc.crc32_err) { ++rx_crc; return; }
                if (desc.icv_err) { ++rx_icv; return; }
                if (desc.hdr_cnv_size) { ++rx_converted; return; }
                const auto f = rtw89::radiotap::strip_fcs(raw, true);
                if (f.size() < 10) return;
#ifdef RTW89_EXPERIMENTAL_STA
                if (sta) {
                    const int dbm = desc.rssi > 1 && (desc.rssi >> 2) <= 110
                        ? static_cast<int>(desc.rssi >> 2) - 110 : -127;
                    if (adapter.capture(f, static_cast<int8_t>(dbm))) return;
                }
#endif
                if (ba && ba->active() && f.size() >= 16 && f[0] == 0x94 &&
                    std::memcmp(f.data() + 4, own_mac.data(), own_mac.size()) == 0 &&
                    std::memcmp(f.data() + 10, ba->peer().data(), ba->peer().size()) == 0)
                    ++ba_received;

                ++rx_total;
                const bool addressed_to_us = f.size() >= 16 &&
                    std::memcmp(f.data() + 4, own_mac.data(), own_mac.size()) == 0;
                if (ba) {
                    const auto t = now_us();
                    if (ba->on_addba_answer(f, t))
                        log_line(ba->setup_pending() ? "TX Block Ack accepted by peer" :
                                                         "TX Block Ack declined by peer");
                    ba->on_delba(f.data(), f.size(), t);
                }
                if (rx_block_ack && addressed_to_us) {
                    awdl::AddbaRequest request{};
                    if (awdl::parse_addba_request(f.data(), f.size(), own_mac.data(), &request)) {
                        if (rx_ba_actions.size() < 16) {
                            PendingRxBaAction action{};
                            action.kind = PendingRxBaAction::Kind::Addba;
                            action.addba = request;
                            std::ranges::copy(request.peer, action.peer.begin());
                            action.tid = request.tid;
                            rx_ba_actions.push_back(action);
                        }
                    } else if (f.size() >= 33 && f[0] == 0xd0 && f[24] == 3 && f[25] == 0 &&
                               ((f[27] | (f[28] << 8)) >> 2 & 0xfu) >= 8) {
                        // awdl::parse_addba_request intentionally rejects TIDs 8..15;
                        // retain enough fields to return the required decline status.
                        const uint16_t params = static_cast<uint16_t>(f[27] | (f[28] << 8));
                        const uint16_t seqctl = static_cast<uint16_t>(f[31] | (f[32] << 8));
                        request.tid = static_cast<uint8_t>((params >> 2) & 0xfu);
                        request.token = f[26];
                        request.immediate = (params & 2u) != 0;
                        request.amsdu = (params & 1u) != 0;
                        const uint16_t asked = static_cast<uint16_t>(params >> 6);
                        request.window = !asked || asked > awdl::kBaWindowMax ?
                            awdl::kBaWindowMax : asked;
                        request.ssn = static_cast<uint16_t>((seqctl >> 4) & 0xfffu);
                        std::memcpy(request.peer, f.data() + 10, 6);
                        std::memcpy(request.bssid, f.data() + 16, 6);
                        if (rx_ba_actions.size() < 16) {
                            PendingRxBaAction action{};
                            action.kind = PendingRxBaAction::Kind::Addba;
                            action.addba = request;
                            std::ranges::copy(request.peer, action.peer.begin());
                            action.tid = request.tid;
                            rx_ba_actions.push_back(action);
                        }
                    }

                    bool peer_was_sender = false;
                    uint8_t tid = 0;
                    if (awdl::parse_delba(f.data(), f.size(), own_mac.data(), &peer_was_sender, &tid) &&
                        peer_was_sender && rx_ba_actions.size() < 16) {
                        PendingRxBaAction action{};
                        action.kind = PendingRxBaAction::Kind::Delba;
                        std::memcpy(action.peer.data(), f.data() + 10, action.peer.size());
                        action.tid = tid;
                        rx_ba_actions.push_back(action);
                    }
                }

                // BAR is a control frame and wifi_addresses() intentionally rejects it.
                if (rx_block_ack && addressed_to_us && f.size() >= 20 && f[0] == 0x84u) {
                    rx_reorder.on_bar(f.data(), f.size(), now_us(),
                                      [&](const uint8_t* d, size_t n, uint8_t ch, int8_t dbm) {
                                          if (client_address_set)
                                              rtw89::radiotap::append_rx_wire(std::span<const uint8_t>(d, n), dbm, ch, rx_batch);
                                      });
                    return;
                }
                if (f.size() >= 16 && std::memcmp(f.data() + 10, own_mac.data(), own_mac.size()) == 0) {
                    ++rx_self;
                    return;
                }
                const auto addresses = rtw89::wifi_addresses(f);
                if (!addresses) return;
                const bool data = (f[0] & 0x0cu) == 0x08u;
                if (data) {
                    ++rx_data;
                    if (addresses->bssid == rtw89::kAwdlBssid) {
                        ++rx_awdl_data;
                        if (addresses->receiver[0] & 1u) ++rx_awdl_group;
                        if (addresses->receiver == own_mac) {
                            ++rx_awdl_to_us;
                            if (desc.addr1_match) ++rx_awdl_a1_match;
                        }
                    }
                    if (addresses->receiver == own_mac) {
                        ++rx_to_us;
                        if (desc.addr1_match) ++rx_a1_match;
                    }
                }
                if (filter_active && addresses->bssid != bssid_filter) return;
                const bool awdl_action = awdl::is_awdl_action(f.data(), f.size());
                if (aggregate) {
                    const auto heard = now_us();
                    const bool tracked = ba_schedule_peer == addresses->source;
                    const bool want = ba ? ba->peer() == addresses->source :
                                           tracked || !ba_schedule.fresh(heard);
                    if (want && awdl_action) {
                        awdl_sched::PeerSyncInfo sync{};
                        bool bad_sequence = false;
                        if (awdl_sched::peerSyncFromAction(f.data(), f.size(), &sync, &bad_sequence)) {
                            if (!tracked) {
                                ba_schedule.reset();
                                ba_schedule_peer = addresses->source;
                            }
                            ba_schedule.notePeerFrame(heard);
                            ba_schedule.note(sync, heard, active_ch);
                        } else if (tracked) {
                            if (bad_sequence) ba_schedule.invalidate();
                            else ba_schedule.notePeerFrame(heard);
                        }
                    } else if (tracked) {
                        ba_schedule.notePeerFrame(heard);
                    }
                }
                if (awdl_action) {
                    ++rx_awdl;
                    const auto vht = rtw89::awdl_vht_rx_capabilities(f);
                    const auto ht = rtw89::awdl_ht_rx_capabilities(f);
                    const uint8_t vht_streams = vht ? vht->rx_spatial_streams : 0;
                    const bool ht_rates = ht && (ht->rx_mcs & 0xb0u) == 0xb0u;
                    if ((vht_streams || ht_rates) &&
                        device.note_awdl_peer_rates(addresses->source, ht_rates, vht,
                                                   ht ? ht->ampdu_density : 0)) {
                        log_line("AWDL peer RX capabilities: HT MCS 4/5/7 " + std::to_string(ht_rates) +
                                 ", VHT streams " + std::to_string(vht_streams));
                    }
                    PeerSequenceObservation observed{addresses->source, {}};
                    if (awdl::peer_sequence(f.data(), f.size(), observed.slots.data())) {
                        if (observed.slots != peer_seq) {
                            peer_seq = observed.slots;
                            const unsigned ch = awdl::peer_channel(peer_seq.data());
                            if (ch && ch != peer_5g) {
                                peer_5g = ch;
                                log_line("event: peer-channel " + std::to_string(ch));
                            }
                        }
                        const auto logged = std::span(peer_observations).first(peer_observations_logged);
                        if (peer_observations_logged < peer_observations.size() &&
                            std::ranges::find(logged, observed) == logged.end()) {
                            peer_observations[peer_observations_logged++] = observed;
                            std::string slots;
                            slots.reserve(47);
                            for (size_t i = 0; i < observed.slots.size(); ++i) {
                                if (i) slots += ',';
                                slots += std::to_string(observed.slots[i]);
                            }
                            const bool rssi_valid = desc.rssi > 1 && (desc.rssi >> 2) <= 110;
                            const std::string rssi = rssi_valid
                                ? std::to_string(static_cast<int>(desc.rssi >> 2) - 110)
                                : "unknown";
                            log_line("awdl-peer source=" + mac_string(observed.source) +
                                     " rx-channel=" + std::to_string(active_ch) +
                                     " slots=" + slots + " rssi=" + rssi +
                                     " hw-a1=" + std::to_string(desc.addr1_match ? 1 : 0) +
                                     " rate=" + rtw89::format_rx_rate(desc.data_rate));
                        }
                    }
                    char cc[3]{};
                    if (awdl::peer_country(f.data(), f.size(), cc) && peer_country.note(cc)) {
                        log_line("event: peer-country " + std::string(peer_country.confirmed));
                        country_confirmed = true;
                    }
                }
                if (!client_address_set) return;
                int dbm = -60;
                if (desc.rssi > 1 && (desc.rssi >> 2) <= 110) {
                    dbm = static_cast<int>(desc.rssi >> 2) - 110;
                }
                const bool qos_data = rx_block_ack && data &&
                    addresses->receiver == own_mac && (f[1] & 3u) == 0 &&
                    (f[0] & 0x8cu) == 0x88u && (f[0] & 0xfcu) != 0xc8u;
                if (qos_data && rx_reorder.process(
                        f.data(), f.size(), active_ch,
                        static_cast<int8_t>(std::clamp(dbm, -110, 0)), now_us(),
                        [&](const uint8_t* d, size_t n, uint8_t ch, int8_t rssi) {
                            rtw89::radiotap::append_rx_wire(std::span<const uint8_t>(d, n), rssi, ch, rx_batch);
                        })) {
                    ++rx_ba_frames;
                    rx_ba_last_rate = desc.data_rate;
#ifdef RTW89_EXPERIMENTAL_STA
                    rx_ba_bytes += f.size();
                    if (f[1] & 0x08u) ++rx_ba_retries;
                    if (rtw89::received_he80(desc)) {
                        ++rx_he80;
                        if (f[1] & 0x08u) ++rx_he80_retry;
                    }
#endif
                    if (desc.ampdu && !rx_ba_aggregate_logged) {
                        log_line("RX Block Ack aggregate: rate=" + rtw89::format_rx_rate(desc.data_rate));
                        rx_ba_aggregate_logged = true;
                    }
                    return;
                }
                // Owl decodes A-MSDUs and uses each subframe's source and destination.
                rtw89::radiotap::append_rx_wire(f, static_cast<int8_t>(std::clamp(dbm, -110, 0)),
                                               active_ch, rx_batch);
            };
#ifdef RTW89_EXPERIMENTAL_STA
        if (sta && client_address_set) deferred.replay(receive);
#endif
        const bool ok = device.poll_raw(receive, err);
        if (!ok) {
            log_line("poll_raw failed: " + err);
            failed = true;
            break;
        }
#ifdef RTW89_EXPERIMENTAL_STA
        // A ready radio and a successful awdld launch are not proof that
        // the peer actually used HE. Signal once per attached client.
        if (sta && client_address_set && !he_notified && rx_he80 > he_baseline) {
            he_notified = true;
            log_line("rtw8922-he80: rx-observed");
        }
#endif
        if (rx_block_ack) {
            const auto emit_reordered = [&](const uint8_t* d, size_t n, uint8_t ch, int8_t dbm) {
                if (client_address_set)
                    rtw89::radiotap::append_rx_wire(std::span<const uint8_t>(d, n), dbm, ch, rx_batch);
            };
            constexpr bool kRxBaAmsduSupported = true; // OWL splits A-MSDU on this raw path.
            while (!rx_ba_actions.empty()) {
                PendingRxBaAction action = std::move(rx_ba_actions.front());
                rx_ba_actions.pop_front();
                if (action.kind == PendingRxBaAction::Kind::Delba) {
                    if (action.tid >= rx_ba_sessions.size()) continue;
                    auto& rx_session = rx_ba_sessions[action.tid];
                    if (!rx_session.active || rx_session.peer != action.peer) continue;
                    const auto peer = rx_session.peer;
                    if (!device.end_rx_ba(action.tid, err)) {
                        log_line("RX Block Ack DELBA failed TID " + std::to_string(action.tid) + ": " + err);
                        continue;
                    }
                    rx_reorder.on_delba(peer.data(), action.tid, emit_reordered);
                    rx_session = {};
                    continue;
                }

                const auto& request = action.addba;
                auto& rx_session = request.tid < rx_ba_sessions.size()
                    ? rx_ba_sessions[request.tid] : rx_ba_sessions[0];
                const bool duplicate = request.tid < rx_ba_sessions.size() && rx_session.active &&
                    rx_session.peer == action.peer && rx_session.token == request.token &&
                    rx_session.ssn == request.ssn && rx_session.window == request.window &&
                    rx_session.amsdu == request.amsdu;
                uint16_t status = 0;
                std::string reason;
                if (request.tid >= rx_ba_sessions.size()) {
                    status = awdl::kAddbaDeclined;
                    reason = "unsupported TID";
                } else if (!request.immediate) {
                    status = awdl::kAddbaDeclined;
                    reason = "non-immediate policy";
                } else if (!duplicate) {
                    if (rx_session.active && rx_session.peer != action.peer) {
                        status = awdl::kAddbaDeclined;
                        reason = "TID reserved by another peer";
                    } else if (rx_session.active) {
                        const auto old_peer = rx_session.peer;
                        if (!device.end_rx_ba(request.tid, err)) {
                            status = awdl::kAddbaDeclined;
                            reason = "old session teardown: " + err;
                        } else {
                            rx_reorder.on_delba(old_peer.data(), request.tid, emit_reordered);
                            rx_session = {};
                        }
                    }
                    if (!status && !device.begin_rx_ba(action.peer, request.tid, request.ssn,
                                                       request.window, err)) {
                        status = awdl::kAddbaDeclined;
                        reason = "hardware setup: " + err;
                        rx_session = {};
                    }
                    if (!status) {
                        rx_session.active = true;
                        rx_session.peer = action.peer;
                        rx_session.token = request.token;
                        rx_session.ssn = request.ssn;
                        rx_session.window = request.window;
                        rx_session.amsdu = request.amsdu;
                        rx_reorder.on_addba(request.peer, request.tid, request.ssn, request.window,
                                            now_us(), emit_reordered);
                    }
                }
                std::array<uint8_t, awdl::kAddbaResponseLength> response{};
                awdl::build_addba_response(response.data(), request, own_mac.data(),
                                            rx_ba_mgmt_seq++ & 0x0fffu,
                                            kRxBaAmsduSupported && status == 0, status);
                const auto sent = device.transmit(response, rtw89::HwRateV1::Ofdm12, 0, false, err);
                if (sent == Rtw8922a::TxResult::Failed) {
                    log_line("RX Block Ack response failed: " + err);
                    failed = true;
                    break;
                }
                if (sent != Rtw8922a::TxResult::Submitted) {
                    log_line(std::string("RX Block Ack response not submitted (") +
                             (sent == Rtw8922a::TxResult::Busy ? "busy" : "invalid") + ")");
                }
                if (!duplicate || status != 0) {
                    if (status == 0) {
                        log_line("RX Block Ack accepted peer=" + mac_string(action.peer) +
                                 " TID=" + std::to_string(request.tid) +
                                 " window=" + std::to_string(request.window) +
                                 " A-MSDU=" + std::to_string(request.amsdu ? 1 : 0));
                    } else {
                        log_line("RX Block Ack declined peer=" + mac_string(action.peer) +
                                 " TID=" + std::to_string(request.tid) + " (" + reason + ")");
                    }
                }
            }
            if (failed) break;
            rx_reorder.flush_expired(now_us(), emit_reordered);
        }
        // Wait until poll_raw releases the RX ring before a power refresh drains pending TX.
        if (country.empty() && country_confirmed &&
            !device.set_regulatory_domain(
                rtw89::mac::regulatory_domain_for_country(peer_country.confirmed), err)) {
            log_line("TX power refresh failed: " + err);
            failed = true;
            break;
        }
        if (!rx_batch.empty()) {
            std::lock_guard lk(pipe_mu);
            if (hello_sent && session == pipe_session) pipe.send_raw(rx_batch);
        }
        // Publish AWDL RX and ADDBA responses before doing TAP or station work.
#ifdef RTW89_EXPERIMENTAL_STA
        if (sta) {
            if (g_rejoin.exchange(false)) sta->rejoin("gateway not responding");
            const uint64_t t = now_us();
            sta->tick(t);
            adapter.drain([&](const RxFrame& rx) { if (sta->owns(rx)) sta->on_frame(rx); });
            if (published != sta->state()) {
                published = sta->state();
                if (!sta->unsupported().empty()) log_line("event: wifi-unsupported " + sta->unsupported());
                log_line(std::string("event: wifi ") + sta->state_name());
            }
            if (published == WifiStation::State::Running) join_since = t;
            if (adapter.fatal() || !sta->unsupported().empty() || t - join_since > 15000000) {
                log_line("station: aborting failed or timed-out session");
                failed = true;
                break;
            }
            while (sta->take_addba(tap_frame)) {
                if (tap_frame.size() >= 2)
                    adapter.sta_transmit(tap_frame.data(), tap_frame.size(), {}, (tap_frame[1] & 0x40) != 0);
            }
            // As in iwxradio: one doorbell per drain. Leave unread packets in
            // TAP when ACH0 is busy; do not number and discard frames in a loop.
            sta->begin_tx_batch();
            for (unsigned i = 0; i < rtw89::StationFlow::kMaxPending &&
                    published == WifiStation::State::Running && adapter.sta_tx_has_room(); ++i) {
                if (!sta->tap().read(tap_frame, 0)) {
                    log_line("station: TAP read failed");
                    failed = true;
                    break;
                }
                if (tap_frame.empty()) break;
                sta->on_ethernet(tap_frame.data(), tap_frame.size());
            }
            sta->flush_tx();
            if (failed || adapter.fatal()) { failed = true; break; }
        }
#endif

        const auto tp = std::chrono::steady_clock::now();
        const auto& st = device.tx_stats();
        const bool periodic = tp - last_report >= std::chrono::seconds(5);
        if (periodic) {
            std::printf("radio: rx: %llu frames (%llu self, %llu AWDL action, %llu data, "
                        "%llu AWDL data [%llu group, %llu to us, %llu AWDL hardware A1 matches]), "
                        "%llu addressed to us (%llu hardware A1 matches) "
                        "(tx %llu [%llu CH0 data], ok %llu [%llu ACK requested, %llu no ACK], retry_fail %llu, "
                        "drop %llu, invalid %llu, unexpected RPQ %llu, firmware halts %llu) "
                        "RX discarded [CRC %llu, ICV %llu, header conversion %llu] "
                        "producer-index writes %llu\n",
                        static_cast<unsigned long long>(rx_total),
                        static_cast<unsigned long long>(rx_self),
                        static_cast<unsigned long long>(rx_awdl),
                        static_cast<unsigned long long>(rx_data),
                        static_cast<unsigned long long>(rx_awdl_data),
                        static_cast<unsigned long long>(rx_awdl_group),
                        static_cast<unsigned long long>(rx_awdl_to_us),
                        static_cast<unsigned long long>(rx_awdl_a1_match),
                        static_cast<unsigned long long>(rx_to_us),
                        static_cast<unsigned long long>(rx_a1_match),
                        static_cast<unsigned long long>(tx_sent),
                        static_cast<unsigned long long>(tx_data_sent),
                        static_cast<unsigned long long>(st.ok),
                        static_cast<unsigned long long>(st.ack_requested_ok),
                        static_cast<unsigned long long>(st.no_ack_ok),
                        static_cast<unsigned long long>(st.retry_fail),
                        static_cast<unsigned long long>(st.lifetime_drop + st.macid_drop + st.other_fail + tx_stale),
                        static_cast<unsigned long long>(tx_invalid),
                        static_cast<unsigned long long>(st.unexpected_rpp),
                        static_cast<unsigned long long>(device.firmware_halt_reports()),
                        static_cast<unsigned long long>(rx_crc),
                        static_cast<unsigned long long>(rx_icv),
                        static_cast<unsigned long long>(rx_converted),
                        static_cast<unsigned long long>(st.producer_index_writes));
            if (st.bulk_submitted != last_bulk_report) {
                std::printf("radio: bulk TX rate %s (frames %llu, above 12 Mb/s %llu, "
                            "retry failures %llu, upshifts %llu, fallbacks %llu, VHT80 %llu/%llu acked, "
                            "A-MPDU %llu/%llu acked, Block Ack frames %llu, A-MSDU %llu/%llu acked)\n",
                            rtw89::format_rx_rate(st.bulk_current_rate).c_str(),
                            static_cast<unsigned long long>(st.bulk_submitted),
                            static_cast<unsigned long long>(st.bulk_elevated_submitted),
                            static_cast<unsigned long long>(st.bulk_retry_fail),
                            static_cast<unsigned long long>(st.bulk_rate_upshifts),
                            static_cast<unsigned long long>(st.bulk_rate_fallbacks),
                            static_cast<unsigned long long>(st.bulk_vht_acked),
                            static_cast<unsigned long long>(st.bulk_vht_submitted),
                            static_cast<unsigned long long>(st.ampdu_acked),
                            static_cast<unsigned long long>(st.ampdu_submitted),
                            static_cast<unsigned long long>(ba_received),
                            static_cast<unsigned long long>(st.amsdu_acked),
                            static_cast<unsigned long long>(st.amsdu_submitted));
                last_bulk_report = st.bulk_submitted;
            }
            if (rx_ba_frames != last_rx_ba_report) {
                std::printf("radio: RX Block Ack frames %llu, rate %s\n",
                            static_cast<unsigned long long>(rx_ba_frames),
                            rtw89::format_rx_rate(rx_ba_last_rate).c_str());
                last_rx_ba_report = rx_ba_frames;
            }
            std::fflush(stdout);
            last_report = tp;
        }
#ifdef RTW89_EXPERIMENTAL_STA
        if (samples.due(now, rx_ba_frames, tx_ba_bytes, st.ampdu_acked, periodic)) {
            const auto tap = sta ? sta->tap().write_stats() : TapAdapter::WriteStats{};
            // Report both policies; a later mode switch must not relabel
            // an earlier slow transfer. The four existing schemas stay stable.
            const auto& r = device.awdl_probe().stats;
            std::printf("rtw8922-link: station=%u channel=%u width=%u tail_holds=%llu tail_us=%llu "
                        "return_m8=%llu return_ack=%llu\n",
                        sta ? 1u : 0u, static_cast<unsigned>(active_ch), static_cast<unsigned>(active_width),
                        tail_holds, wait.tail_us, r.return_sent, r.return_acked);
            // Numeric counters only. Do not copy frame contents or AP/peer identifiers.
            std::printf("rtw8922-flow: rx_data=%llu rx_ba=%llu reordered=%llu gaps=%llu "
                        "late=%llu duplicates=%llu deferred_drop=%llu tx_data=%llu ampdu=%llu "
                        "acked=%llu amsdu=%llu retry_fail=%llu rate_down=%llu tx_busy=%llu "
                        "tx_peak=%llu tx_drop=%llu sta_rx_drop=%llu sta_tx_drop=%llu "
                        "tap_peak=%llu tap_drop=%llu tap_fail=%llu sta_rate=%u sta_fail=%llu\n",
                        rx_awdl_to_us, rx_ba_frames, rx_reorder.reordered(), rx_reorder.timeouts(),
                        rx_reorder.late(), rx_reorder.duplicates(), deferred.drops(), tx_data_sent,
                        st.ampdu_submitted, st.ampdu_acked, st.amsdu_submitted, st.bulk_retry_fail,
                        st.bulk_rate_fallbacks, tx_busy, tx_peak, tx_overflow, adapter.rx_drops(),
                        sta ? sta->tx_wait_dropped() : 0ULL, tap.queued_max, tap.drops, tap.failed,
                        sta ? static_cast<unsigned>(device.station_flow().rate()) : 0u,
                        sta ? device.station_flow().failures() : 0ULL);
            // Separate, numeric-only line: the original 23-field flow
            // record remains readable by older diagnostics.
            const bool fresh = ba_schedule.known() && ba_schedule.fresh(now_us());
            std::printf("rtw8922-perf: slide_ready=%llu resync=%llu shm_rx_drop=%u "
                        "crc=%llu icv=%llu rx_rate=%u tx_rate=%u vht=%llu "
                        "rx_ba_bytes=%llu tx_ba_bytes=%llu rx_retry=%llu ba_limit=%u "
                        "preflight=%llu peer_us=%llu full_us=%llu slots_valid=%u slots_here=%u\n",
                        rx_reorder.slide_released(), rx_reorder.resyncs(), pipe.shm_rx_drops(),
                        rx_crc, rx_icv, static_cast<unsigned>(rx_ba_last_rate),
                        static_cast<unsigned>(st.bulk_current_rate), st.bulk_vht_submitted,
                        rx_ba_bytes, tx_ba_bytes, rx_ba_retries, static_cast<unsigned>(device.awdl_ba_limit()),
                        preflight, wait.peer_us, wait.full_us, static_cast<unsigned>(fresh),
                        fresh ? ba_schedule.presentEntries() : 0u);
            const auto& d = device.awdl_drain().stats;
            std::printf("rtw8922-tune: rx_mcs_peak=%u m7_bytes=%llu m8_bytes=%llu "
                        "m8_tx=%llu m8_ack=%llu m8_fail=%llu probes=%llu promoted=%llu "
                        "backoff=%llu slower=%llu leave_fail=%llu return_fail=%llu "
                        "middle_fail=%llu unknown_fail=%llu fail_run=%u depth=%u "
                        "drains=%llu lead_us=%llu he80_rx=%llu he80_retry=%llu\n",
                        r.cap_peak, r.base_bytes, r.fast_bytes, r.fast_sent, r.fast_acked, r.fast_failed,
                        r.probes, r.promoted, r.backed_off, r.slower, d.leaving, d.returning, d.interior,
                        d.unknown, d.max_run, d.peak, d.drains, device.awdl_drain().extra_us(now_us()),
                        rx_he80, rx_he80_retry);
            std::printf("rtw8922-queue: early_ba=%llu defer_polls=%llu return_polls=%llu "
                        "recoveries=%llu recovered=%llu holds=%llu recovery_us=%llu\n",
                        early_ba, deferred_ba, return_polls, d.recoveries, d.recovered,
                        recovery_holds, wait.recovery_us);
            std::fflush(stdout);
        }

        {
            const auto at = now_us();
            const bool active = burst.active(at, rx_awdl_to_us, tx_data_sent);
            if (!got && !active && wait.reason == rtw89::AwdlWait::Reason::PeerAway &&
                ba && ba_schedule_peer == ba->peer() && rtw89::AwdlDrain::opening_soon(&ba_schedule, at)) {
                ++return_polls;
                SwitchToThread();
                continue;
            }
            if (active) {
                if (!got) SwitchToThread();
                continue;
            }
        }
#endif
        if (got == 0) {
            std::this_thread::sleep_for(std::chrono::milliseconds(1));
        }
    }

    g_stop.store(true);
    if (reader.joinable()) reader.join();
    return shutdown(failed);
}
