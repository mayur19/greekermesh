#include "kernels_bar.h"

#include <cmath>
#include <cstring>

#include "gm/common.h"
#include "gm/kernels.h"
#include "gm/quant.h"

namespace gm::bars {

KernelCase make_case(uint64_t seed, uint64_t i) {
  Rng r = Rng(seed ^ 0x6b65726e656cULL).fork(i);  // "kernel"
  KernelCase c;
  c.dtype = r.below(2) ? DType::Q8 : DType::Q4;
  c.rows = uint32_t(r.range(1, 64));
  c.cols = kBlock * uint32_t(r.range(1, 32));
  std::vector<float> w(size_t(c.rows) * c.cols);
  // Per-block magnitudes vary so a kernel that mixes up block scales shows.
  for (size_t b = 0; b < w.size() / kBlock; b++) {
    double mag = 0.01 + r.unit();
    for (uint32_t k = 0; k < kBlock; k++) w[b * kBlock + k] = float(mag * r.approx_normal());
  }
  c.blocks = quantise(c.dtype, w.data(), c.rows, c.cols);
  c.x.resize(c.cols);
  for (auto& v : c.x) v = float(r.approx_normal());
  return c;
}

bool case_passes(const KernelCase& c, const Kernel& k) {
  std::vector<double> ref(c.rows), mag(c.rows);
  std::vector<float> y(c.rows, std::nanf(""));
  k(c.dtype, c.blocks.data(), c.rows, c.cols, c.x.data(), y.data());
  qmatvec_reference(c.dtype, c.blocks.data(), c.rows, c.cols, c.x.data(), ref.data(), mag.data());
  for (uint32_t r = 0; r < c.rows; r++) {
    double err = std::fabs(double(y[r]) - ref[r]);
    if (!(err <= kRelTol * mag[r] + kAbsTol)) return false;
  }
  return true;
}

BarResult check_kernels(const Profile& p) {
  BarResult res;
  res.bar = "kernels";
  res.total = p.kernel_cases;
  res.eligible = p.eligible;
  Kernel product = [](DType t, const uint8_t* b, uint32_t r, uint32_t c, const float* x, float* y) {
    qmatvec(t, b, r, c, x, y);
  };
  for (uint64_t i = 0; i < p.kernel_cases; i++) {
    try {
      if (case_passes(make_case(kSeed, i), product)) res.pass++;
    } catch (const NotImplemented& ni) {
      res.blocking = std::string(ni.task()) + " (" + ni.feature() + ")";
      break;
    }
  }
  return res;
}

void reference_as_kernel(DType t, const uint8_t* b, uint32_t rows, uint32_t cols, const float* x, float* y) {
  std::vector<double> ref(rows);
  qmatvec_reference(t, b, rows, cols, x, ref.data(), nullptr);
  for (uint32_t r = 0; r < rows; r++) y[r] = float(ref[r]);
}

// Planted bug: every block after the first uses the previous block's scale.
void planted_shifted_scale_kernel(DType t, const uint8_t* b, uint32_t rows, uint32_t cols, const float* x,
                                  float* y) {
  uint32_t nb = cols / kBlock;
  size_t bb = t == DType::Q8 ? kQ8BlockBytes : kQ4BlockBytes;
  for (uint32_t r = 0; r < rows; r++) {
    double acc = 0;
    float prev = 0;
    for (uint32_t k = 0; k < nb; k++) {
      const uint8_t* s = b + (size_t(r) * nb + k) * bb;
      float scale;
      std::memcpy(&scale, s, 4);
      float use = k == 0 ? scale : prev;
      prev = scale;
      for (uint32_t i = 0; i < kBlock; i++) {
        int q = t == DType::Q8 ? int(int8_t(s[4 + i])) : int((i % 2 == 0) ? (s[4 + i / 2] & 15) : (s[4 + i / 2] >> 4)) - 8;
        acc += double(q) * use * x[k * kBlock + i];
      }
    }
    y[r] = float(acc);
  }
}

}  // namespace gm::bars
