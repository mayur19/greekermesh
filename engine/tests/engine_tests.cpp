// Engine unit tests. Plain asserts, no test framework.

#include <cmath>
#include <cstdio>
#include <cstring>
#include <stdexcept>
#include <string>

#include "agreement.h"
#include "gm/common.h"
#include "gm/kernels.h"
#include "gm/quant.h"
#include "gm/reference.h"
#include "gm/sha256.h"
#include "gm/weights.h"
#include "kernels_bar.h"

using namespace gm;

static int failures = 0;
#define CHECK(cond)                                                    \
  do {                                                                 \
    if (!(cond)) {                                                     \
      std::fprintf(stderr, "%s:%d: CHECK failed: %s\n", __FILE__, __LINE__, #cond); \
      failures++;                                                      \
    }                                                                  \
  } while (0)

template <class F>
static bool throws(F f) {
  try {
    f();
  } catch (...) {
    return true;
  }
  return false;
}

static void test_sha256() {
  auto [ok, total] = sha256_self_test();
  CHECK(ok == total);
}

static void test_rng_matches_rust() {
  // The same values are asserted in crates/common/src/rng.rs.
  Rng r(42);
  CHECK(r.next_u64() == 0x15780b2e0c2ec716ULL);
  Rng f = Rng(42).fork(7);
  CHECK(f.next_u64() == 0xdd7e467f82dd80abULL);
}

static void test_weights_round_trip() {
  Weights w = generate(reference_net(0));
  auto bytes = serialize(w);
  Weights back = parse(bytes);
  CHECK(back.tensors.size() == w.tensors.size());
  CHECK(back.get("l1.w_down").data == w.get("l1.w_down").data);
  CHECK(serialize(generate(reference_net(0))) == bytes);  // deterministic
  auto bad = bytes;
  bad[100] ^= 1;
  CHECK(throws([&] { parse(bad); }));
  CHECK(throws([&] { parse(std::vector<uint8_t>(bytes.begin(), bytes.begin() + 50)); }));
}

static void test_quant_round_trip() {
  Rng r(3);
  std::vector<float> w(4 * 64);
  for (auto& v : w) v = float(r.approx_normal());
  for (DType t : {DType::Q8, DType::Q4}) {
    auto q = quantise(t, w.data(), 4, 64);
    CHECK(q.size() == tensor_bytes(t, 4, 64));
    auto d = dequantise(t, q.data(), 4, 64);
    double max_err = 0, amax = 0;
    for (size_t i = 0; i < w.size(); i++) {
      max_err = std::max(max_err, double(std::fabs(d[i] - w[i])));
      amax = std::max(amax, double(std::fabs(w[i])));
    }
    double step = amax / (t == DType::Q8 ? 127.0 : 7.0);
    CHECK(max_err <= step * 0.5 + 1e-6);
  }
  CHECK(throws([] { tensor_bytes(DType::Q8, 1, 33); }));
}

static void test_reference() {
  Weights w = generate(reference_net(0));
  std::vector<uint32_t> in = {1, 2, 3, 4, 5};
  Generation a = reference_generate(w, in, 6);
  Generation b = reference_generate(w, in, 6);
  CHECK(a.tokens.size() == 6);
  CHECK(a.tokens == b.tokens);
  CHECK(a.min_margin >= 0);
  Generation s = staged_generate(w, {0, 1, 2}, in, 6);
  CHECK(s.tokens.size() == 6);
  CHECK(throws([&] { reference_generate(w, {}, 4); }));
  CHECK(throws([&] { reference_generate(w, {9999}, 4); }));
  CHECK(throws([&] { staged_generate(w, {0, 2, 1}, in, 4); }));
  CHECK(throws([&] { reference_generate(w, std::vector<uint32_t>(60, 1), 10); }));
}

static void test_agreement_record() {
  auto r = bars::make_request(1, 2);
  r.n_out = 3;
  r.out[0] = 7;
  r.out[1] = 900;
  r.out[2] = 65535;
  r.min_margin = 0.25f;
  uint8_t buf[bars::kRecordBytes];
  r.encode(buf);
  auto d = bars::AgreementRecord::decode(buf);
  CHECK(d.net == r.net && d.n_in == r.n_in && d.n_stages == r.n_stages && d.out[1] == 900 && d.out[2] == 65535);
  CHECK(d.min_margin == 0.25f);
  CHECK(bars::agrees(d, {7, 900, 65535}));
  CHECK(!bars::agrees(d, {7, 900, 1}));
  CHECK(!bars::agrees(d, {7, 900}));
  d.min_margin = 1e-5f;
  CHECK(bars::agrees(d, {7, 900, 1}));  // near-tie tolerance
  for (uint64_t i = 0; i < 500; i++) {
    auto q = bars::make_request(9, i);
    auto c = reference_net(q.net);
    auto b = q.boundaries(c.n_layers);
    CHECK(b.size() == size_t(q.n_stages) + 1);
    CHECK(q.n_in + q.max_new <= c.max_seq);
    CHECK(!throws([&] { validate_request(c, b, q.input_vec(), q.max_new); }));
  }
}

static void test_stubs_name_tasks() {
  float y = 0, x = 0;
  uint8_t b[64] = {};
  try {
    qmatvec(DType::Q8, b, 1, 32, &x, &y);
    CHECK(false);
  } catch (const NotImplemented& e) {
    CHECK(std::string(e.task()) == "GM-105");
  }
}

static void test_kernel_oracle() {
  for (uint64_t i = 0; i < 50; i++) CHECK(bars::case_passes(bars::make_case(5, i), bars::reference_as_kernel));
}

int main() {
  test_sha256();
  test_rng_matches_rust();
  test_weights_round_trip();
  test_quant_round_trip();
  test_reference();
  test_agreement_record();
  test_stubs_name_tasks();
  test_kernel_oracle();
  if (failures) {
    std::fprintf(stderr, "%d check(s) failed\n", failures);
    return 1;
  }
  std::printf("engine tests: all passed\n");
  return 0;
}
