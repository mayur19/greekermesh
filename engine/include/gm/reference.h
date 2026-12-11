// The slow float reference forward pass. It defines what a correct answer
// is for the sharded-agreement bar.
//
// Network: token + position embeddings, then per layer a normalised causal
// multi-head attention block and a normalised gated feed-forward block
// (sigmoid-linear gate), both residual; then a final norm and output
// projection. Decoding is greedy; ties go to the lowest token ID.
//
// Everything accumulates in double. Speed is not a goal here.
#pragma once

#include <cstdint>
#include <vector>

#include "gm/weights.h"

namespace gm {

struct Generation {
  std::vector<uint32_t> tokens;
  // Smallest gap between the best and second-best logit over all steps.
  // A product that disagrees only where this gap is tiny is within tolerance.
  double min_margin = 0;
};

Generation reference_generate(const Weights& w, const std::vector<uint32_t>& input, uint32_t max_new);

// The same computation split into stages at `boundaries` (for example
// {0, 2, 4} splits a 4-layer network into two stages). The hidden state is
// handed between stages as float32, the way a wire would carry it.
// `planted_skip` makes the last stage forget its last layer; it exists only
// so a self-test can show the bar catches that bug.
Generation staged_generate(const Weights& w, const std::vector<uint32_t>& boundaries,
                           const std::vector<uint32_t>& input, uint32_t max_new, bool planted_skip = false);

// Throws std::invalid_argument when tokens, lengths or boundaries do not
// fit the network.
void validate_request(const NetConfig& c, const std::vector<uint32_t>& boundaries,
                      const std::vector<uint32_t>& input, uint32_t max_new);

}  // namespace gm
