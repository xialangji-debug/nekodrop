// SPDX-License-Identifier: GPL-2.0-only
#pragma once

#include "iwxreg.h"
#include "plat.h"

/* Keep the listener, its peers and the associated station on the same ABI.
 * Each command has its own version. Unknown versions retain the legacy layout. */
namespace mld_cmd {
/* Sc/WH c102 also advertises TLC v6, but only its listener uses it.
 * Keep the associated station on its existing fixed rates there. */
constexpr bool station_tlc_v6(uint8_t version, bool wh) {
  return version == 6 && !wh;
}

template <class Send>
int mac(uint8_t version, Send send) {
  if (version == 4) return send(iwx_mac_config_cmd_v4{});
  return send(iwx_mac_config_cmd{});
}

template <class Send>
auto station(uint8_t version, unsigned link, Send send) {
  if (version == 3) {
    iwx_sta_cfg_cmd_v3 cmd{};
    cmd.link_mask = htole32(1u << link);
    return send(cmd, sizeof(cmd));
  }
  iwx_sta_cfg_cmd_v2 cmd{};
  cmd.link_id = htole32(link);
  return send(cmd, version > 1 && version != IWX_FW_CMD_VER_UNKNOWN ? sizeof(cmd) : sizeof(iwx_sta_cfg_cmd_v1));
}
} // namespace mld_cmd
