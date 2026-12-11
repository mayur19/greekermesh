#include "gm/kernels.h"

#include "gm/common.h"

namespace gm {

void qmatvec(DType, const uint8_t*, uint32_t, uint32_t, const float*, float*) {
  throw NotImplemented("GM-105", "scalar quantised matrix-vector kernels");
}

void qmatmul(DType, const uint8_t*, uint32_t, uint32_t, const float*, uint32_t, float*) {
  throw NotImplemented("GM-110", "quantised matrix-matrix kernel for input sequences");
}

}  // namespace gm
