// Shared pieces for the engine: the error type and the seeded generator.
//
// The generator is the same xoshiro256** core with splitmix64 seeding that
// the Rust side uses, so a seed gives the same stream in both languages.
#pragma once

#include <cstdint>
#include <stdexcept>
#include <string>

namespace gm {

// Thrown by code paths that are planned but not built. `task` is an ID
// from docs/TASKS.md; a test checks every ID used in the code exists there.
class NotImplemented : public std::runtime_error {
 public:
  NotImplemented(const char* task, const char* what)
      : std::runtime_error(std::string("not implemented: ") + what + " (see " + task +
                           " in docs/TASKS.md)"),
        task_(task),
        what_(what) {}
  const char* task() const { return task_; }
  const char* feature() const { return what_; }

 private:
  const char* task_;
  const char* what_;
};

class Rng {
 public:
  explicit Rng(uint64_t seed) {
    uint64_t st = seed;
    for (auto& v : s_) v = splitmix(st);
  }

  // An independent stream, e.g. one per generated item. Matches Rust Rng::fork.
  Rng fork(uint64_t salt) const {
    uint64_t st = s_[0] ^ (salt * 0x9e3779b97f4a7c15ULL) ^ s_[3];
    Rng r(0);
    for (auto& v : r.s_) v = splitmix(st);
    return r;
  }

  uint64_t next_u64() {
    uint64_t result = rotl(s_[1] * 5, 7) * 9;
    uint64_t t = s_[1] << 17;
    s_[2] ^= s_[0];
    s_[3] ^= s_[1];
    s_[1] ^= s_[2];
    s_[0] ^= s_[3];
    s_[2] ^= t;
    s_[3] = rotl(s_[3], 45);
    return result;
  }

  // Uniform in [0, n). n must be non-zero.
  uint64_t below(uint64_t n) {
    return static_cast<uint64_t>((static_cast<unsigned __int128>(next_u64()) * n) >> 64);
  }

  uint64_t range(uint64_t lo, uint64_t hi_inclusive) { return lo + below(hi_inclusive - lo + 1); }

  // Uniform in [0, 1) with 53 bits.
  double unit() { return static_cast<double>(next_u64() >> 11) * (1.0 / 9007199254740992.0); }

  // Approximately normal(0, 1): sum of 4 uniforms, rescaled. Cheap and
  // deterministic across platforms (no library transcendental functions).
  double approx_normal() {
    double s = unit() + unit() + unit() + unit();
    return (s - 2.0) * 1.7320508075688772;  // variance of the sum is 1/3
  }

 private:
  static uint64_t splitmix(uint64_t& state) {
    state += 0x9e3779b97f4a7c15ULL;
    uint64_t z = state;
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ULL;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebULL;
    return z ^ (z >> 31);
  }
  static uint64_t rotl(uint64_t x, int k) { return (x << k) | (x >> (64 - k)); }
  uint64_t s_[4];
};

}  // namespace gm
