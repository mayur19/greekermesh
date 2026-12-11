// SHA-256 (FIPS 180-4), used for weight-file manifests and tensor hashes.
#pragma once

#include <array>
#include <cstddef>
#include <cstdint>
#include <string>

namespace gm {

class Sha256 {
 public:
  Sha256();
  void update(const void* data, size_t len);
  std::array<uint8_t, 32> finish();

 private:
  void block(const uint8_t* p);
  uint32_t h_[8];
  uint8_t buf_[64];
  size_t buf_len_ = 0;
  uint64_t total_ = 0;
};

std::array<uint8_t, 32> sha256(const void* data, size_t len);
std::string to_hex(const uint8_t* p, size_t n);

// Runs the published test vectors. Returns {passed, total}.
std::pair<int, int> sha256_self_test();

}  // namespace gm
