// Block quantisation (32 values per block, one f32 scale each) and the
// slow reference matrix-vector product the kernel bar checks against.
//
//   Q8 block: f32 scale, then 32 signed bytes.        value = q * scale
//   Q4 block: f32 scale, then 16 bytes of 4-bit pairs. value = (nibble - 8) * scale
//             (low nibble is the even element)
#pragma once

#include <cstdint>
#include <vector>

#include "gm/weights.h"

namespace gm {

std::vector<uint8_t> quantise(DType t, const float* src, uint32_t rows, uint32_t cols);
std::vector<float> dequantise(DType t, const uint8_t* blocks, uint32_t rows, uint32_t cols);

// y = W x, computed by dequantising W and accumulating in double. Slow on
// purpose: this is the answer key.
void qmatvec_reference(DType t, const uint8_t* blocks, uint32_t rows, uint32_t cols, const float* x,
                       double* y, double* abs_sum);

}  // namespace gm
