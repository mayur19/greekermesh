#include "gm/cluster.h"

#include "gm/common.h"

namespace gm {

std::unique_ptr<LocalCluster> LocalCluster::launch(const ClusterSpec&) {
  throw NotImplemented("GM-165", "local cluster launcher (workers plus coordinator)");
}

std::vector<uint32_t> single_node_generate(const std::string&, const std::vector<uint32_t>&, uint32_t, unsigned) {
  throw NotImplemented("GM-111", "product forward pass on one node with KV cache and threads");
}

void run_layer_range(const std::string&, uint32_t, uint32_t, uint32_t, float*) {
  throw NotImplemented("GM-151", "layer-range execution on a worker");
}

}  // namespace gm
