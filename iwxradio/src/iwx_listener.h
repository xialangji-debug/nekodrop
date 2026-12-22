// SPDX-License-Identifier: GPL-2.0-only
#pragma once

#include <atomic>
#include <cstddef>
#include <cstdint>

namespace iwx_listener {

/* Armed once before the radio accepts clients. The pipe thread admits the
 * first SET_ADDRESS even under load. Only the device thread owns the timer. */
struct InitialAddress {
  std::atomic<bool> pending{false};
  uint64_t deadline_ms = 0;

  bool admit(bool valid_address, std::size_t queued) {
    if (valid_address && pending.exchange(false)) return true;
    return queued <= 4096;
  }

  bool timed_out(bool associated, bool connected, uint64_t now_ms) {
    if (!pending || !associated || !connected) deadline_ms = 0;
    else if (!deadline_ms) deadline_ms = now_ms + 15000;
    return deadline_ms && now_ms >= deadline_ms;
  }
};

enum class State { Absent, PhyOnly, Up };
enum class SuspendAction { Proceed, Teardown, RequestRestart };

/* Any remaining listener object, even after a partial teardown, blocks a
 * client activation. Only PHY 0 may coexist with that transition. */
constexpr State state(bool phy, bool listener_objects) {
  return listener_objects ? State::Up : phy ? State::PhyOnly : State::Absent;
}

constexpr bool may_activate_client(State listener) { return listener != State::Up; }

constexpr bool may_create(bool late, bool station_beside, bool spent) {
  return !(late && station_beside && spent);
}

constexpr SuspendAction suspend_action(bool late, bool station_beside, bool spent, State listener) {
  if (!may_create(late, station_beside, spent)) return SuspendAction::RequestRestart;
  if (late && !may_activate_client(listener)) return SuspendAction::Teardown;
  return SuspendAction::Proceed;
}

} // namespace iwx_listener
