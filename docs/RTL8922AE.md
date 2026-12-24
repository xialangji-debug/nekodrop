# Realtek RTL8922AE (`10EC:8922`) — User-Mode Radio & Integration

The **Realtek RTL8922AE** (`PCI\VEN_10EC&DEV_8922`, Wi-Fi 7) supports experimental AirDrop through `rtw89radio` in **On-Demand mode by default**. NekoDrop uses `nekodrop-radio-rtw89.exe` during an AirDrop session and returns the card to the native Realtek driver when the session goes idle. Windows can then reconnect to Wi-Fi.

Two-way AirDrop was tested with an iPhone on channel 149 at 80 MHz. The Block Ack builds measured **22.0–26.8 MB/s** from Windows to iPhone and **33.1 MB/s** from iPhone to Windows. See [Bulk transfer benchmarks](#bulk-transfer-benchmarks) for the test setup and timing.

---

## Experimental concurrent build

For PCI `10EC:8922` only. The standard build and `10EC:892B` (RTL8922AE-VS) remain
On-Demand. Build with `scripts/build-installer.ps1 -Rtw8922Sta` after the usual dependency
setup, or manually dispatch **build** with `rtw8922_sta` checked. Use the matched
experimental engine and radio together. This is not a signed release.

1. Keep the vendor driver and [recovery instructions](SUPPORT.md) nearby. Connect Windows
   to a visible WPA2-Personal network on 5 GHz channel 44. A free dedicated station TAP
   is required. Switching the driver briefly interrupts connectivity.
2. In the native tray menu or Settings → Wi-Fi and AirDrop, select **Wi-Fi + AirDrop
   (experimental)**. No external launcher is needed with the paired installer. The
   label comes from the running service, not a card-name guess. If preflight rejects
   the connection, correct it in Windows and explicitly select the mode again.
   On automatic channel selection, the service follows the
   current Windows AP on 44 for this session. A manual pin must match the AP. Channel 149
   requires an explicit matching pin and has **only been tested offline**. No off-channel
   scans, roaming, 2.4/6 GHz station, WPA3 or HE station mode.
3. Windows sees the TAP as Ethernet. The physical uplink is the same wireless adapter as
   AWDL. Select Off to return it to Windows before switching networks. The normal
   service startup still does **not** opt in, even with a legacy Concurrent setting.

### Sleep and mode changes

While the opt-in RTL8922AE desktop is handling an AirDrop offer, upload
or download, a mode change from Settings, the quick menu or the tray is
queued in that client. The selected mode is marked as pending, not saved by
the service yet. The last selection wins; reselect the active mode to cancel.
After all AirDrop work is quiet for one second, send it once. Closing the
client, losing the service or changing the radio profile invalidates the
queue. This does not block recovery, explicit exit or direct service commands.
Save other settings that can relaunch the adapter separately when idle.

When switching out of an active On-Demand session, wait for Windows to restore Wi-Fi
before reading the native link. On wake, **always** return the card first. A healthy
channel 44 session (working gateway and attached AWDL, no pending repair) can resume
once, within 60 seconds. Only the same PCI instance, SSID, BSSID, channel, security
and dedicated TAP qualify. Windows can assign a different interface GUID. The service
requires a usable native IPv4 address and gateway on that interface, checks the live
profile again and rechecks the AP after backup. No key is kept in the resume plan.
Off, client quit, a different network, a busy TAP or a timeout cancels recovery.
BLE cannot start a takeover during the wait. The resumed session needs a **new**
station path confirmation and AWDL attachment within 60 seconds or it gives the card back.
Channel 149, an unconfirmed session and an interrupted repair stay with Windows.

The first probe is 20 seconds after joining; normal probes are 15 seconds apart.
Some routers stop answering ICMP while Windows still has Internet on the station.
On a silent gateway, the fixed station also checks **that TAP only**: the saved
GUID must resolve to its current index, the up adapter must still have a usable
address and the same IPv4 gateway, Windows must report Internet for this interface,
and that gateway's neighbour entry must be Reachable (not Stale or Permanent).
This read-only check makes no external request. A positive result logs
`gateway-alternate` on transition. It does not count as a ping response or trigger
a DNS settings check. Another adapter's Internet connection does not qualify.

Four consecutive unverified misses from a previously responsive gateway with a
route trigger one same-AP rejoin. This can briefly interrupt Wi-Fi. During that
repair, check every 5 seconds starting 5 seconds after association, with the
original **50 second total limit**, not four accelerated misses. An old TAP hint
cannot confirm a lost command: recovery needs a gateway reply or the checks above
on a new join. `stationRejoining` tells the desktop not to report Ready.
On timeout, `gateway-no-join`, `gateway-no-route` or `gateway-no-reply` helps
distinguish missing association, missing routing and unconfirmed liveness.
The desktop retains the failure, with instructions for an explicit retry.

If only the AWDL process exits while the station is healthy, the service can
restart that child once, requiring a new radio pipe attachment within 15 seconds.
Neither path retries the whole radio. A repeated failure, timeout or radio exit
returns the card to Windows. A link check is not a file-transfer or sustained
Internet test.

### Data path and verification

With a station active, publish AWDL RX and handle Block Ack before doing TAP work.
Use the shared single FIFO TAP writer. Both modes in the experimental build use
MediaTek's once-only late delivery for skipped RX sequence numbers, and a 5 ms
yield window after AWDL data progress. Ambient
traffic cannot renew it. AWDL keeps the negotiated Block Ack window (up to 60
in flight), peer capability checks, A-MSDU pairing and report-driven rate ladder.
In both modes, sliding the RX window immediately drains the
newly contiguous prefix, just like a BAR. Each buffered MPDU keeps its own
arrival time. The shared RX policy waits 40 ms, or 20 ms when a window
of at least eight is 75% full. The bounded scan uses the same pressure
sample, releases through the last expired frame and leaves younger frames
beyond another hole queued. Multiple expired holes do not need successive
timers.
The TX path checks the existing ACH0 limit before constructing an aggregate
and still publishes pending descriptors and polls both completion sources.
It neither changes the negotiated window nor consumes a sequence on a wait.
The separate infrastructure station uses the shared Intel-style TX batch and
backpressure hooks, with at most eight station data reports outstanding. Only large
protected unicast station data can step from 6 to 12 to 24 Mb/s on clean reports.
The station does not negotiate its own Block Ack or enable HE.

Use **Export diagnostics** in the native client. No administrator access
or service log file is needed. The RTL8922AE section retains at most 384
observations in memory while that client is running. It reconstructs only
known lifecycle labels, link state and full numeric groups from the existing
service pipe. Times are client observations (unix_ms), not packet timestamps.
The other sections of the report are unchanged: review it before sharing.

The `rtw8922-link` header identifies station=0 (no infrastructure station)
or station=1, channel and width. Count tail_holds and tail_us separately from
pressure recovery and peer-away waits. return_m8 and return_ack are the
promoted MCS 8 subset sent and ACKed in returning slots. A new block resets
the reader's sample set so a previous mode's counters cannot fill missing
groups. A short transfer can emit one extra sample after 350 ms without BA
progress; extra reports are rate limited and do not add radio heartbeats.

Use `dev.ps1 status` locally on the export or a single-run service log.
The `rtw8922_sta` field
lists only known event tags; `handback` means that return was requested, not that
Windows has reconnected. `resume-confirmed` means gateway + AWDL attachment, not
Internet access or a file transfer. `rtw8922_flow` is the last complete numeric
sample from the current block (cumulative by launch, normally every 5 s). Compare deltas for RX BA,
reordering timeouts (`gaps`), late frames, A-MPDU submission/ACK, retries, queue
pressure and drops. Peaks are high-water marks; `sta_rate` is an OFDM hardware
rate code. These are **not** MB/s. Verify ordinary routing and time a large file
twice each way with the same phone, AP, channel, width and mode. Check hashes,
then sleep/wake and repeat. Do not publish raw logs.

The optional companion sample `rtw8922_perf` uses the same cadence.
Take differences of cumulative counters only within one launch:

- `slide_ready` counts frames immediately released from a new head, `resync`
  counts restarts of the reorder window. `gaps` in the original record counts
  timeout releases, not lost packets or the number of holes in each release.
- `rx_ba_bytes` (including retries) and `tx_ba_bytes` count BA MPDU bytes, not
  file bytes. `rx_retry` counts retry flags. `crc` and `icv` include unrelated
  traffic. `shm_rx_drop` is overflow at the radio-to-awdld shared-memory ring.
- `preflight` is the subset of `tx_busy` polls that avoided rebuilding frames.
  `peer_us` and `full_us` sum intervals to the next iteration after waiting for
  the peer schedule or TX capacity. They include RX and station work, not
  necessarily idle time. `vht` counts bulk VHT submissions.
- Gauges: `rx_rate` (last BA frame) and `tx_rate` (bulk ladder) are hardware
  codes, not averages. `ba_limit` is the current in-flight limit, not the
  peer's advertised window. `slots_here` counts advertised entries out of 16
  only when `slots_valid=1`; it is not measured dwell time.

### Experimental throughput controls

The first-batch detector, preflight and wake hint apply to both modes.
The MCS 8 overlay, tail depth limit, pressure recovery and HE80 session
switch below apply only to the fixed 80 MHz station on 44 or 149:

- **Windows → peer.** The normal Intel-style ladder still stops at VHT MCS 7.
  Only aggregate AWDL data can try the shared MCS 8 step. A fresh VHT RX map
  must allow it on both streams. After 256 clean interior MCS 7 reports,
  try four MPDUs and require all their ACKs before trying another twelve.
  Keep sending at 7 while waiting. A failed probe immediately backs off.
  After promotion use the shared Intel window, returning to 7 on two
  consecutive failures, four in sixteen, or two slow busy windows.
  Repeated failed trials extend cooldown from 2048 to at most 32768 MCS 7
  ACKs. Performance feedback compares queue service, not file
  throughput. No new rate for station data, single frames or short replies.
  After a return, a previously promoted stream can resume 8 within the
  opening only after four confirmed MCS 7 frames in that same opening.
  A failure closes this shortcut for that opening. No initial probing at
  an edge; late reports cannot qualify a different opening.
- **First batch.** Seed the existing bulk detector before sending the first
  payload. After six submitted payloads, stop draining the batch, publish
  descriptors and poll for RX before requesting Block Ack. A known-away
  schedule can defer the first request and further bulk payloads for up to
  450 ms. As before, the request timer starts when the request is built.
  Never advance a sequence or dequeue a payload that has not been submitted.
- **Peer schedule.** Keep the usual pause 6 ms before departure and 2.5 ms
  after return. At a known departure use the shared Intel/MediaTek airtime
  budget for refills. With a 60-frame window the host stops refilling
  above depths 6, 2 and 1 at 12, below 11 and below 7 ms remaining,
  respectively. The station and adjacent home slots are not capped.
  Only a cluster of at least three retry-limit failures on
  frames submitted within one departure band can add 1–3 ms of early drain.
  It expires after two seconds without further evidence. Do not infer the
  submission phase from when the card reports a failure. With bulk data
  waiting, yield instead of taking a 1 ms sleep just before an expected
  opening. No change to the peer's calendar or transmit guards.
- **Interior loss bursts.** Four or eight consecutive retry-limit reports
  from a 3 ms submission band use the shared depth budget at half or
  quarter depth, for at most 9 ms. Sixteen clean interior reports on new
  submissions can end it earlier. A different schedule invalidates the cap.
  The negotiated BA window, station traffic, rate limits, data order and
  healthy-window depth do not change.
- **Peer → Windows.** Start in VHT. After the station and gateway are ready,
  select **HE80 reception (RTL8922AE)** in the native hardware settings and
  save between transfers. This uses the existing raw RX BA/A-MSDU path and
  offers HE80 via awdld -H (TLV 12); it does not force a peer to use HE,
  change MTU 1450, enable HE TX or change the infrastructure association.
  Only awdld restarts; the station stays up. The service checks the running
  radio's readiness and awdld support first. A failed HE start or attachment
  falls back to VHT; the usual one-shot repair/handback policy still applies.
  Turn the same option off if a transfer stalls. A new radio session,
  including a wake/resume, starts with this option off. A request made
  just after a transfer waits for five seconds without data (ten-second
  deadline). A new offer, transfer, loss of readiness or cancellation
  invalidates it. The hardware page distinguishes pending, child startup,
  advertisement, actual HE80 BA reception in this attachment and fallback.
  An advertised capability is not evidence of HE80 frames. The service
  logs he-request or vht-request
  separately from phy-not-ready, phy-unchanged, phy-busy, he-start,
  phy-attached or he-fallback. A request is not an activation.

The separate numeric rtw8922-tune sample preserves the original flow/perf
schemas. rx_mcs_peak is the highest advertised two-stream RX ceiling seen
for a TX BA peer, not the rate in use. m7_bytes and m8_bytes are ACKed
MPDU bytes, m8_tx/ack/fail count submitted/reported frames, and slower is
the subset of backoff events caused by lower queue service. The original
tx_rate gauge is still the underlying ladder. leave_fail, return_fail,
middle_fail and unknown_fail are retry-limit reports by submission phase;
fail_run and depth are peaks. drains counts extra holds, lead_us the
current additional margin. he80_rx counts actual HE80 RX BA descriptors,
including he80_retry; enabling the option alone is not proof of HE80 RX.

The separate rtw8922-queue record counts early bulk transitions (early_ba),
polls deferring a first request (defer_polls) and short pre-wake yields
(return_polls). The latter are poll counts, not distinct slots. recoveries
and recovered count depth reductions and early exits; holds and recovery_us
count the corresponding waits separately from peer_us and full_us.

These policies have offline tests. Measure both directions and Wi-Fi on
hardware before attributing any change in application throughput to them.

The manual CI build also exposes an `rtw8922-staged-*` inspection artifact: compare
its hashes with the installer job. It is not an installer or a drop-in update.

An earlier 44/80 MHz prototype completed AirDrop transfers in both directions with an
iPhone and kept Internet access during reception, without a second uplink. An earlier
attempt stopped before a file offer. This is not a benchmark or hardware validation of
the packaged build. The throughput numbers below refer to On-Demand only.

## Hardware & Firmware Baseline

- **PCI ID:** `10EC:8922` (1 MiB `BAR0` mapped by `driver/regproxy/winawdl_regproxy.inf`)
- **Firmware (fetched by `scripts/fetch-deps.ps1` from `linux-firmware` commit `a1ebb5ad7eae3caca60b8b3db5792cf43339ba58`):**
  - `rtw89/rtw8922a_fw.bin` — SHA-256 `84458F2FA7C9A730FAE242D858A82814141421D66A1F672A10121982513DAF6D`
  - `rtw89/rtw8922a_fw-1.bin` — SHA-256 `4340BC322912F30F1793BB57A1747C23B15E40DB2DF628D6687D1DDF722F2828`
  - `rtw89/rtw8922a_fw-2.bin` — SHA-256 `9CA08CD3098B954CC0D44EDD5C0B079877E5DD9B98D55CFEC1C302B41475D88C`
  - `rtw89/rtw8922a_fw-3.bin` — SHA-256 `484F496BC149706B92C7352925FEF4155FECB60BC61EC0F5C55A3B651ED915F4`
  - `rtw89/rtw8922a_fw-4.bin` — SHA-256 `D11927F593C82879BD0437435475D7915A60932374747984B3DC906A23009DEA` (selected runtime firmware for CV 1, `0.35.80.3`)
  - `LICENCE.rtlwifi_firmware.txt` — SHA-256 `A61351665B4F264F6C631364F85B907D8F8F41F8B369533EF4021765F9F3B62E`

---

## Architecture (`rtw89radio/`)

- `src/rtw89_proxy.{h,cpp}` — `winawdl_regproxy` MMIO + `< 4 GiB` DMA pool client with HAXI shutdown `close_ops`.
- `src/rtw89_fw.{h,cpp}`, `src/rtw89_elm.{h,cpp}` — multi-firmware parser (`rtw8922a_fw-4.bin`), chunked FWDL + BBMCU0 download, H2C/C2H transport, and PHY ELM table selection (`rfe`, `cv`, `aid`).
- `src/rtw89_mac_phy.{h,cpp}`, `src/rtw89_phy_stage.{h,cpp}`, `src/rtw89_rfk.{h,cpp}` — `QTA_SCC` DMAC/CMAC0/HAXI init, PHY0 BB/RF/NCTL setup, late RFK (`PRE_NOTIFY_V2`, `MCC`, `DACK`, `RXDCK`), channel switching (6 / 44 / 149 at 20 / 40 / 80 MHz), regulatory TX power limits (`--country`), and 5 GHz Bluetooth coexistence grants (`R_BE_GNT_SW_CTRL = 0x017fffff`, `R_BTC_ZB_COEX_TBL_* = 0xffffffff` so shared combo BLE stays active alongside 5 GHz Wi-Fi).
- `src/rtw89_txrx.h`, `src/rtw89_rx.{h,cpp}`, `src/rtw8922a.{h,cpp}` — BE `TXWD`/`TXD`/`WP` descriptor encoding (`NAVUSEHDR` for `no_ack` frames, RTS disabled on injected AWDL frames), `ACH0` + `CH8` TX rings, `RPQ` release tracking, `ADDR_CAM_V0` spoofed-MAC setup, and `RXQ` reassembly.
- `src/radio_rtw89_main.cpp`, `src/probe_main.cpp` — `nekodrop-radio-rtw89.exe` daemon (`\\.\pipe\winawdl-radio`, `peer-channel` / `peer-country` events) and `rtw89probe.exe` hardware diagnostic CLI (`id`, `efuse`, `dma`, `fw`, `rx`, `tx`, `loopback`).
- `src/rtw89_awdl_ba.h` manages transmit Block Ack negotiation and QoS sequence numbers. The radio batches TX DMA notifications and chooses transmit rates using NekoDrop’s shared Intel rate policy and the peer’s advertised HT/VHT capabilities. For receive Block Ack, the daemon configures the firmware through the Linux `rtw89` BA CAM v1 command and reuses the MediaTek backend’s host reorder buffer.

---

## Hardware Verification (`PCI\VEN_10EC&DEV_8922&SUBSYS_892210EC&REV_01`, CV 1, RFE 0x01)

- **Offline selftest & build:** `scripts\build-radio-rtw89.ps1` builds the radio and runs `rtw89_selftest.exe`. The test covers firmware parsing, ELM/RFK, TX power, coexistence, descriptors, Block Ack command packing and receive sequence reordering.
- **MAC loopback & OTA probe:**
  - `rtw89probe.exe loopback --ch 149 --width 80 --rate 12 --country CA`: **5/5 EXACT MATCH** (CH8 Action, CH0 multicast, CH0 unicast peer & self `addr1_match=1`), `unexpected_rts=0`.
  - `rtw89probe.exe tx --qos-null --ch 149 --width 80 --spoof-mac 02:11:22:33:44:55 --country CA`: **10/10** AP ACKs (`retry_fail=0`, `R_BE_GNT_SW_CTRL=0x17fffff`, `PTA_GNT_VAL=0x7ff`, `WCPU halt reports 0`).
  - `rtw89probe.exe tx --broadcast --ch 149 --width 80 --pad-len 302 --country CA`: `10` TX OK, `7` probe responses received.
- **Early prototype two-way iPhone AirDrop (`ch 149`, 80 MHz, `--country CA`):** these initial runs used a BLE v3 beacon and discovery keepalive.
  - **Receive (iPhone -> Windows):** `IMG_5575.HEIC` (`2,161,460` bytes) received via `awdld` + `engine.py` in ~1.14 s (~1.9 MB/s), `1719` AWDL HW A1 matches, `retry_fail=0`, `firmware halts=0`. Re-verified after the final 5 GHz BT coex fix.
  - **Send (Windows -> iPhone):** `nekodrop_rtl8922ae_test.txt` (`512` bytes) discovered over BLE + mDNS (`_airdrop._tcp.local`), accepted by iPhone, and delivered (`retry_fail=0`, `firmware halts=0`).

## Bulk transfer benchmarks

Measured on the card above with one iPhone in On-Demand mode, using channel 149 at 80 MHz. Rates use decimal MB/s. The transmit runs used the transmit Block Ack build. The receive run used the follow-up build with receive Block Ack enabled. [Throughput changes and test results in PR #256](https://github.com/zheznanohana/nekodrop/pull/256)

| Direction | Bytes measured | Elapsed | Throughput |
|---|---:|---:|---:|
| Windows → iPhone | 23,020,032 | 1.047 s | **22.0 MB/s** |
| Windows → iPhone | 176,356,864 | 6.586 s | **26.8 MB/s** |
| iPhone → Windows | 176,252,614 | 5.326 s | **33.1 MB/s** |

- **Transmit:** Timed from upload acceptance to the iPhone confirming receipt. Both runs used two-stream VHT80 and a 64-frame Block Ack window. The radio reported 137,140 acknowledged A-MPDU submissions and zero retry-limit failures across both runs.
- **Receive:** Timed from the first upload progress event to the file being stored, using wire bytes. The same file averaged **4.49 MB/s** before receive Block Ack. The iPhone negotiated a 64-frame window with A-MSDU, and the radio reported two-stream HE at MCS 10 during the upload.

Transmit uses individual frames when it cannot establish or maintain a Block Ack agreement. To compare receive behavior, pass `--no-rx-block-ack` to the radio daemon.

When a peer accepts A-MSDU in the transmit Block Ack agreement, the radio can pack two
consecutive queued bulk data frames into one MPDU. The radio never waits for a second frame.
The bulk TX log includes the number of A-MSDU MPDUs acknowledged and submitted. Pass
`--no-tx-amsdu` to compare transmit throughput with the same Block Ack path and one MSDU per MPDU.
