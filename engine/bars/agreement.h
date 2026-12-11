// Bar 1: sharded output agreement.
//
// Each request names a reference network, an input sequence, a number of
// tokens to generate and a split of the layers into 2 to 4 stages. The
// answer key is the single-process double-precision reference. A product
// answer passes when its tokens equal the reference tokens, or when they
// differ and the reference's smallest best-vs-runner-up logit gap for that
// request is below kTieMargin (an honest near-tie). Inputs and answers are
// stored in a fixed-size binary file so the Rust bars can read them too.
#pragma once

#include <cstdint>
#include <string>
#include <vector>

#include "gm/weights.h"
#include "result.h"

namespace gm::bars {

constexpr uint32_t kMaxIn = 40;
constexpr uint32_t kMaxNew = 16;
constexpr size_t kRecordBytes = 128;
constexpr size_t kAgreementHeader = 32;
constexpr double kTieMargin = 1e-3;

struct AgreementRecord {
  uint8_t net = 0;
  uint8_t n_in = 0;
  uint8_t max_new = 0;
  uint8_t n_stages = 0;
  uint8_t cuts[3] = {0, 0, 0};  // inner stage boundaries, increasing
  uint8_t n_out = 0;
  float min_margin = 0;
  uint16_t input[kMaxIn] = {};
  uint16_t out[kMaxNew] = {};

  std::vector<uint32_t> input_vec() const;
  std::vector<uint32_t> boundaries(uint32_t n_layers) const;
  void encode(uint8_t* dst) const;
  static AgreementRecord decode(const uint8_t* src);
};

AgreementRecord make_request(uint64_t seed, uint64_t i);
bool agrees(const AgreementRecord& expected, const std::vector<uint32_t>& got);

std::string network_path(const Profile& p, int net);
// Generates the reference networks if they are missing.
void ensure_networks(const Profile& p);
std::vector<Weights> load_networks(const Profile& p);

void gen_agreement(const Profile& p);
std::vector<AgreementRecord> read_expected(const Profile& p);
BarResult check_agreement(const Profile& p);

}  // namespace gm::bars
