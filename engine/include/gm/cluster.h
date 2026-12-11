// The product side of sharded execution: worker processes that each hold
// a contiguous range of layers, chained over localhost TCP with the binary
// frame protocol (docs/SPEC.md sections 7 and 8).
//
// Results from local worker processes are never presented as physical
// multi-machine numbers (ENV-012); see GM-166.
#pragma once

#include <cstdint>
#include <memory>
#include <string>
#include <vector>

namespace gm {

struct ClusterSpec {
  std::string weights_path;
  std::vector<uint32_t> boundaries;  // {0, a, b, ..., n_layers}
  std::string bind_host = "127.0.0.1";
};

class LocalCluster {
 public:
  // Starts one worker process per stage plus a coordinator (GM-165).
  static std::unique_ptr<LocalCluster> launch(const ClusterSpec& spec);
  virtual ~LocalCluster() = default;

  // Greedy generation through the pipeline (GM-154).
  virtual std::vector<uint32_t> generate(const std::vector<uint32_t>& input, uint32_t max_new) = 0;
  virtual void shutdown() = 0;
};

// Whole network on one node, f32 or quantised, with a KV cache and the
// provider's thread limit (GM-111).
std::vector<uint32_t> single_node_generate(const std::string& weights_path, const std::vector<uint32_t>& input,
                                           uint32_t max_new, unsigned threads);

// Run layers [begin, end) on one hidden state (GM-151).
void run_layer_range(const std::string& weights_path, uint32_t begin, uint32_t end, uint32_t pos, float* hidden);

}  // namespace gm
