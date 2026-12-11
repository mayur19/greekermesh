// Bar 7: quantised kernel correctness.
//
// Each case is a random quantised matrix (Q8 or Q4, 1-64 rows, 32-1024
// columns) and a random input vector, regenerated from the seed so nothing
// is stored. The answer key dequantises and accumulates in double. A row
// passes when |y - ref| <= kRelTol * sum|w*x| + kAbsTol.
#pragma once

#include <cstdint>
#include <functional>
#include <vector>

#include "gm/weights.h"
#include "result.h"

namespace gm::bars {

constexpr double kRelTol = 1e-5;
constexpr double kAbsTol = 1e-6;

struct KernelCase {
  DType dtype = DType::Q8;
  uint32_t rows = 0;
  uint32_t cols = 0;
  std::vector<uint8_t> blocks;
  std::vector<float> x;
};

using Kernel = std::function<void(DType, const uint8_t*, uint32_t, uint32_t, const float*, float*)>;

KernelCase make_case(uint64_t seed, uint64_t i);
bool case_passes(const KernelCase& c, const Kernel& k);
BarResult check_kernels(const Profile& p);

// For self-tests.
void reference_as_kernel(DType, const uint8_t*, uint32_t, uint32_t, const float*, float*);
void planted_shifted_scale_kernel(DType, const uint8_t*, uint32_t, uint32_t, const float*, float*);

}  // namespace gm::bars
