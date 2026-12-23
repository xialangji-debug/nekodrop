// SPDX-License-Identifier: GPL-2.0-only
// Intel 9000-series (Wireless-AC 9560 / 8086:A370) user-mode radio bring-up engine.
#pragma once

#include <array>
#include <cstdint>
#include <functional>
#include <string>
#include <vector>

#include "dma.h"
#include "iwm_fw.h"
#include "iwmreg.h"
#include "proxy.h"

struct IwmRxFrame {
  const uint8_t *data = nullptr;
  size_t len = 0;
  uint8_t channel = 0;
  int8_t rssi_dbm = -100;
  uint32_t rate_n_flags = 0;
  uint64_t tsf = 0;
};

struct IwmOptions {
  std::string fw_path;
  uint32_t bt_coex = IWM_BT_COEX_WIFI; /* Wi-Fi first (matches iwx default; avoids 9560 LMAC 0x3706 on BLE bursts) */
  uint16_t edca_txop_us = 0;           /* Optional EDCA BE TXOP burst limit in us (0 = single MPDU per backoff) */
  bool verbose = true;
};

class IwmDevice {
public:
  using LogFn = std::function<void(const std::string &)>;
  using RxFn = std::function<void(const IwmRxFrame &)>;

  IwmDevice(LogFn log_fn, IwmOptions opt = {});
  ~IwmDevice();

  IwmDevice(const IwmDevice &) = delete;
  IwmDevice &operator=(const IwmDevice &) = delete;

  /* Stage 1-3: open RegProxy, allocate 36-bit DMA rings, arm close ops,
   * run INIT uCode (NVM + PHY_DB calibration), then boot REGULAR uCode + paging + init_hw. */
  bool start(std::string &error);

  /* Stage 4: configure monitor/listener on given channel (e.g. 44/149) and width (20/40/80 MHz). */
  bool start_monitor(uint8_t channel, unsigned width_mhz, const uint8_t mac[6]);
  bool set_channel(uint8_t channel, unsigned width_mhz);
  bool set_mac_address(const uint8_t mac[6]);
  bool set_country(const std::string &alpha2);

  uint32_t tx_resp_count() const { return _tx_resp_count; }
  uint32_t tx_acked_count() const { return _tx_acked_count; }
  uint32_t tx_failed_count() const { return _tx_failed_count; }
  uint16_t last_tx_status() const { return _last_tx_status; }
  uint32_t last_tx_rate() const { return _last_tx_rate; }
  uint32_t last_data_tx_rate() const { return _last_data_tx_rate; }
  uint16_t tx_queued() const { return _monq.queued; }
  uint8_t current_channel() const { return _channel; }
  unsigned current_width() const { return _width_mhz; }
  uint8_t valid_tx_ant() const;
  uint8_t valid_rx_ant() const;
  uint16_t rx_closed_rb() const;
  void dump_tx_debug();

  /* Stage 5: poll RX ring / interrupts and dispatch received 802.11 frames to cb.
   * Returns number of RX descriptors processed, or -1 on fatal FW/HW error. */
  int poll(const RxFn &on_rx);

  /* Transmit a raw 802.11 frame on the monitor inject queue (qid 2). */
  bool transmit_frame(const uint8_t *frame, size_t len, bool expect_ack, uint32_t rate_n_flags = 0);

  /* Clean hardware shutdown (stops DMA, resets card, clears close ops). */
  void stop();

  /* Fast in-process firmware recovery (reuses DMA pool & PHY_DB; ~150 ms). */
  bool recover(std::string &error);

  bool healthy() const { return !_fw_error && !_proxy.failed(); }
  const std::array<uint8_t, 6> &hw_mac() const { return _hw_mac; }
  uint32_t hw_rev() const { return _hw_rev; }
  uint32_t hw_rf_id() const { return _hw_rf_id; }

private:
  struct TxRing {
    uint8_t qid = 0;
    DmaBuf desc;
    std::array<DmaBuf, IWM_TX_RING_COUNT> cmd_buf{};
    std::array<DmaBuf, IWM_TX_RING_COUNT> tx_payload{};
    uint16_t cur = 0;
    uint16_t tail = 0;
    uint16_t queued = 0;
  };

  struct PhyDbEntry {
    uint16_t type = 0;
    uint16_t chg_id = 0;
    std::vector<uint8_t> data;
  };

  /* MMIO / PRPH / SRAM helpers */
  uint32_t rd(uint32_t off);
  void wr(uint32_t off, uint32_t val);
  void wr8(uint32_t off, uint8_t val);
  void setb(uint32_t off, uint32_t bits);
  void clrb(uint32_t off, uint32_t bits);
  bool poll_bit(uint32_t off, uint32_t bits, uint32_t mask, unsigned timeout_us);

  bool nic_lock();
  void nic_unlock();
  uint32_t read_prph(uint32_t addr);
  void write_prph(uint32_t addr, uint32_t val);
  void write_prph64(uint32_t addr, uint64_t val);
  uint32_t read_prph_unlocked(uint32_t addr);
  void write_prph_unlocked(uint32_t addr, uint32_t val);
  void set_bits_prph(uint32_t addr, uint32_t bits);
  void clear_bits_prph(uint32_t addr, uint32_t bits);
  bool write_mem(uint32_t addr, const uint32_t *vals, unsigned dwords);
  bool read_mem(uint32_t addr, void *out, unsigned dwords);

  /* HW lifecycle */
  bool set_hw_ready();
  bool prepare_card_hw();
  bool clear_persistence_bit();
  void sw_reset();
  bool apm_init();
  void apm_stop();
  bool start_hw(std::string &error);
  void stop_device();
  void disable_interrupts();
  void enable_interrupts();
  void enable_fwload_interrupt();
  void arm_close_ops();
  void nic_config();
  bool nic_rx_mq_init();
  bool nic_tx_init();
  bool nic_init();

  /* DMA & Rings */
  bool alloc_rings(std::string &error);
  bool alloc_tx_ring(TxRing &ring, uint8_t qid, bool with_payload_bufs);
  void reset_tx_ring(TxRing &ring);
  void reset_rx_ring();
  void update_sched(uint8_t qid, uint16_t cur, uint8_t sta_id, uint16_t len);
  void reset_sched(uint8_t qid, uint16_t idx, uint8_t sta_id);

  /* Firmware loading & paging */
  bool load_chunk(uint32_t dst_addr, const uint8_t *data, uint32_t len);
  bool load_sect(uint32_t dst_addr, const uint8_t *data, uint32_t len);
  bool load_cpu_sections(const std::vector<IwmFwSect> &sects, int cpu, size_t &idx);
  bool load_ucode_wait_alive(IwmUcodeType type, std::string &error);
  bool post_alive();
  bool enable_ac_txq(uint8_t qid, uint8_t fifo);
  bool enable_txq(uint8_t sta_id, uint8_t qid, uint8_t fifo, uint16_t ssn, uint8_t tid, uint8_t agg);
  bool setup_and_send_paging();

  /* Host commands & RX polling */
  int send_cmd(uint32_t cmd_id, const void *data, size_t len, bool want_resp,
               std::vector<uint8_t> *resp_out = nullptr, bool async = false);
  int send_cmd_status(uint32_t cmd_id, const void *data, size_t len, uint32_t *status_out);
  int poll_once(const RxFn *on_rx);
  void handle_rx_slot(unsigned slot, const RxFn *on_rx);
  void handle_rx_mpdu(const uint8_t *payload, size_t payload_len, const RxFn *on_rx);
  bool wait_for(const std::function<bool()> &pred, unsigned timeout_ms);

  /* INIT calibration, NVM, PHY_DB, MVM setup */
  bool read_nvm();
  bool nvm_read_section(uint16_t section, std::vector<uint8_t> &out);
  void store_phy_db(const iwm_calib_res_notif_phy_db *notif, size_t payload_len);
  bool send_phy_db_data();
  bool send_sf_config(uint32_t state);
  bool send_phy_cfg(IwmUcodeType type);
  bool send_tx_ant_cfg();
  bool send_bt_coex();
  bool send_soc_conf();
  bool send_dqa_enable();
  bool add_aux_sta();
  bool send_phy_ctxt(unsigned phy_id, uint8_t channel, unsigned width_mhz, uint32_t action);
  bool send_mac_ctxt(uint32_t action, const uint8_t mac[6]);
  bool send_binding(uint32_t action);
  bool add_monitor_sta();
  bool send_mcc_update(const char alpha2[2]);
  bool send_mcast_filter_pass_all();
  bool send_mac_power();
  bool send_time_quota();
  bool disable_beacon_filter();

  void dump_fw_error();

  LogFn _log;
  IwmOptions _opt;
  RegProxy _proxy;
  DmaPool _dma;
  IwmFwImage _fw;

  uint32_t _hw_rev_raw = 0;
  uint32_t _hw_rev = 0;
  uint32_t _hw_rf_id = 0;
  int _nic_locks = 0;
  bool _started = false;
  bool _fw_error = false;
  bool _rfkill = false;

  /* NVM / hardware identity */
  std::array<uint8_t, 6> _hw_mac{0x02, 0x95, 0x60, 0x00, 0x00, 0x01};
  uint8_t _nvm_tx_ant = 0;
  uint8_t _nvm_rx_ant = 0;
  bool _nvm_lar_enabled = true;

  /* Queues & DMA buffers */
  uint8_t _cmdqid = IWM_DQA_CMD_QUEUE;
  uint8_t _auxqid = IWM_DQA_AUX_QUEUE;
  uint8_t _monqid = IWM_DQA_INJECT_MONITOR_QUEUE;
  TxRing _cmdq;
  TxRing _auxq;
  TxRing _monq;

  DmaBuf _kw_dma;
  DmaBuf _sched_dma;
  DmaBuf _fw_dma;
  DmaBuf _large_cmd_dma;

  /* FW paging */
  std::vector<DmaBuf> _paging_blocks;
  uint32_t _num_paging_blk = 0;
  uint32_t _num_pages_last_blk = 0;

  /* MQ-RX ring */
  DmaBuf _rx_free;
  DmaBuf _rx_used;
  DmaBuf _rx_stat;
  std::array<DmaBuf, IWM_RX_MQ_RING_COUNT> _rx_bufs{};
  unsigned _rx_cur = 0;
  unsigned _last_rx_doorbell = 0;

  /* Firmware runtime addresses (from ALIVE) */
  uint32_t _sched_base = 0;
  uint32_t _lmac_err_ptr = 0;
  uint32_t _umac_err_ptr = 0;

  /* Synchronization flags for polling state machine */
  bool _fw_chunk_done = false;
  bool _alive_seen = false;
  bool _alive_ok = false;
  bool _init_complete = false;
  bool _cmd_waiting = false;
  uint8_t _cmd_wait_idx = 0;
  bool _cmd_done = false;
  bool _cmd_failed = false;
  std::vector<uint8_t> _cmd_resp;
  std::vector<PhyDbEntry> _phy_db;

  /* Active monitor state */
  uint8_t _channel = 149;
  unsigned _width_mhz = 80;
  std::array<uint8_t, 6> _mon_mac{};
  std::string _country;
  uint32_t _tx_resp_count = 0;
  uint32_t _tx_acked_count = 0;
  uint32_t _tx_failed_count = 0;
  uint16_t _last_tx_status = 0;
  uint32_t _last_tx_rate = 0;
  uint32_t _last_data_tx_rate = 0;

  struct TxTrace {
    uint16_t idx = 0;
    uint16_t len = 0;
    uint8_t hdrlen = 0;
    uint8_t fc0 = 0;
    uint8_t fc1 = 0;
    uint8_t tb1_len = 0;
    uint32_t rate_n_flags = 0;
    uint32_t tx_flags = 0;
    uint8_t da[6]{};
    bool valid = false;
  };
  std::array<TxTrace, 8> _tx_trace{};
  unsigned _tx_trace_pos = 0;

  struct RxTrace {
    uint16_t len = 0;
    uint8_t fc0 = 0;
    uint8_t fc1 = 0;
    uint8_t ch = 0;
    uint32_t rate_n_flags = 0;
    uint8_t da[6]{};
    uint8_t sa[6]{};
    bool valid = false;
  };
  std::array<RxTrace, 4> _rx_trace{};
  unsigned _rx_trace_pos = 0;
  uint32_t _other_notif_logged = 0;
};
