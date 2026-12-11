// Product compute kernels. These are what providers actually run; the
// reference versions live in quant.h and reference.h.
#pragma once

#include <cstdint>

#include "gm/weights.h"

namespace gm {

// y = W x for a quantised W. Scalar baseline is GM-105; vector versions
// chosen by CPU feature flags are GM-106 to GM-109.
void qmatvec(DType t, const uint8_t* blocks, uint32_t rows, uint32_t cols, const float* x, float* y);

// Batched form used for input-sequence processing (GM-110).
void qmatmul(DType t, const uint8_t* blocks, uint32_t rows, uint32_t cols, const float* x, uint32_t n, float* y);

}  // namespace gm
