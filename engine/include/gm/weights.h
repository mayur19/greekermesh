// GMW1: the project's own weight-file format, and the seeded generator
// that produces the three reference networks.
//
// Layout (all integers little-endian):
//
//   header     64 bytes   magic "GMW1\0\0\0\0", version, flags, vocab, d_model,
//                         n_layers, n_heads, d_ff, max_seq, n_tensors, seed
//   directory  96 bytes per tensor: name[32], dtype, rows, cols, pad,
//                         offset, nbytes, sha256[32]
//   data       each tensor at a 64-byte aligned offset
//   trailer    32 bytes   SHA-256 of every byte before it
//
// The reader trusts nothing: every offset, size, name and hash is checked
// before a tensor is handed out. See docs/SPEC.md section 6.
#pragma once

#include <cstdint>
#include <stdexcept>
#include <string>
#include <vector>

namespace gm {

enum class DType : uint32_t { F32 = 0, Q8 = 1, Q4 = 2 };

constexpr uint32_t kBlock = 32;           // values per quantisation block
constexpr uint32_t kQ8BlockBytes = 4 + 32;  // f32 scale + 32 x int8
constexpr uint32_t kQ4BlockBytes = 4 + 16;  // f32 scale + 32 x 4-bit
constexpr size_t kHeaderBytes = 64;
constexpr size_t kDirEntryBytes = 96;
constexpr size_t kTrailerBytes = 32;
constexpr uint32_t kMaxTensors = 4096;

struct NetConfig {
  uint32_t vocab = 0;
  uint32_t d_model = 0;
  uint32_t n_layers = 0;
  uint32_t n_heads = 0;
  uint32_t d_ff = 0;
  uint32_t max_seq = 0;
  uint64_t seed = 0;
};

struct Tensor {
  std::string name;
  DType dtype = DType::F32;
  uint32_t rows = 0;
  uint32_t cols = 0;
  std::vector<uint8_t> data;

  const float* f32() const { return reinterpret_cast<const float*>(data.data()); }
  float* f32_mut() { return reinterpret_cast<float*>(data.data()); }
};

struct Weights {
  NetConfig cfg;
  std::vector<Tensor> tensors;

  const Tensor& get(const std::string& name) const;
};

class FormatError : public std::runtime_error {
 public:
  using std::runtime_error::runtime_error;
};

// Bytes a tensor of this type and shape occupies. Throws FormatError when
// `cols` is not a whole number of blocks for a quantised type.
uint64_t tensor_bytes(DType t, uint32_t rows, uint32_t cols);

// The three reference networks: 0 (small), 1 (medium), 2 (large).
NetConfig reference_net(int id);
constexpr int kReferenceNets = 3;

// Names and shapes every network must carry, in file order.
struct TensorSpec {
  std::string name;
  uint32_t rows;
  uint32_t cols;
};
std::vector<TensorSpec> required_tensors(const NetConfig& cfg);

// Deterministic synthetic weights (f32). Same config, same bytes, on any
// IEEE-754 machine.
Weights generate(const NetConfig& cfg);

// Copy with every 2-D matrix quantised to `t` (norm gains stay f32).
Weights quantised_copy(const Weights& w, DType t);

std::vector<uint8_t> serialize(const Weights& w);
Weights parse(const std::vector<uint8_t>& bytes);

void save(const Weights& w, const std::string& path);
Weights load(const std::string& path);

}  // namespace gm
