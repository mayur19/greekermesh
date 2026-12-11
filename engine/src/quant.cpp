#include "gm/quant.h"

#include <cmath>
#include <cstring>

namespace gm {
namespace {

int round_half_away(double r) { return r >= 0 ? int(r + 0.5) : -int(-r + 0.5); }

}  // namespace

std::vector<uint8_t> quantise(DType t, const float* src, uint32_t rows, uint32_t cols) {
  std::vector<uint8_t> out(tensor_bytes(t, rows, cols));
  uint32_t nb = cols / kBlock;
  size_t bb = t == DType::Q8 ? kQ8BlockBytes : kQ4BlockBytes;
  int qmax = t == DType::Q8 ? 127 : 7;
  for (uint32_t r = 0; r < rows; r++) {
    for (uint32_t b = 0; b < nb; b++) {
      const float* v = src + size_t(r) * cols + size_t(b) * kBlock;
      float amax = 0;
      for (uint32_t i = 0; i < kBlock; i++) amax = std::max(amax, std::fabs(v[i]));
      float scale = amax / float(qmax);
      uint8_t* dst = &out[(size_t(r) * nb + b) * bb];
      std::memcpy(dst, &scale, 4);
      for (uint32_t i = 0; i < kBlock; i++) {
        int q = scale == 0 ? 0 : round_half_away(double(v[i]) / double(scale));
        q = std::max(-qmax, std::min(qmax, q));
        if (t == DType::Q8) {
          dst[4 + i] = uint8_t(int8_t(q));
        } else {
          uint8_t nib = uint8_t(q + 8);
          if (i % 2 == 0) dst[4 + i / 2] = nib;
          else dst[4 + i / 2] |= uint8_t(nib << 4);
        }
      }
    }
  }
  return out;
}

std::vector<float> dequantise(DType t, const uint8_t* blocks, uint32_t rows, uint32_t cols) {
  std::vector<float> out(size_t(rows) * cols);
  if (t == DType::F32) {
    std::memcpy(out.data(), blocks, out.size() * 4);
    return out;
  }
  uint32_t nb = cols / kBlock;
  size_t bb = t == DType::Q8 ? kQ8BlockBytes : kQ4BlockBytes;
  for (uint32_t r = 0; r < rows; r++) {
    for (uint32_t b = 0; b < nb; b++) {
      const uint8_t* s = blocks + (size_t(r) * nb + b) * bb;
      float scale;
      std::memcpy(&scale, s, 4);
      float* d = &out[size_t(r) * cols + size_t(b) * kBlock];
      for (uint32_t i = 0; i < kBlock; i++) {
        int q;
        if (t == DType::Q8) q = int8_t(s[4 + i]);
        else q = int((i % 2 == 0) ? (s[4 + i / 2] & 15) : (s[4 + i / 2] >> 4)) - 8;
        d[i] = float(q) * scale;
      }
    }
  }
  return out;
}

void qmatvec_reference(DType t, const uint8_t* blocks, uint32_t rows, uint32_t cols, const float* x,
                       double* y, double* abs_sum) {
  std::vector<float> w = dequantise(t, blocks, rows, cols);
  for (uint32_t r = 0; r < rows; r++) {
    double acc = 0, mag = 0;
    const float* row = &w[size_t(r) * cols];
    for (uint32_t c = 0; c < cols; c++) {
      double p = double(row[c]) * double(x[c]);
      acc += p;
      mag += std::fabs(p);
    }
    y[r] = acc;
    if (abs_sum) abs_sum[r] = mag;
  }
}

}  // namespace gm
