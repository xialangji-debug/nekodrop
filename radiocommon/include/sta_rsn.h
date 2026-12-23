// SPDX-License-Identifier: GPL-2.0-only
#pragma once

#include <cstdint>

namespace sta_rsn {
/* Pairwise suite selectors from an RSN IE. GCMP-256 is recognized only
 * for diagnostics. Prefer CCMP-128 anywhere in the list. */
enum class Pairwise { Other, Ccmp128, Gcmp256 };

inline Pairwise pairwise(const uint8_t *suites, unsigned count) {
  auto result = Pairwise::Other;
  for (unsigned i = 0; i < count; ++i, suites += 4) {
    if (suites[0] != 0 || suites[1] != 0x0f || suites[2] != 0xac) continue;
    if (suites[3] == 4) return Pairwise::Ccmp128;
    if (suites[3] == 9) result = Pairwise::Gcmp256;
  }
  return result;
}
} // namespace sta_rsn
