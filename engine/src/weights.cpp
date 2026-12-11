#include "gm/weights.h"

#include <algorithm>
#include <cmath>
#include <cstring>
#include <fstream>
#include <set>

#include "gm/common.h"
#include "gm/quant.h"
#include "gm/sha256.h"

namespace gm {
namespace {

const char kMagic[8] = {'G', 'M', 'W', '1', 0, 0, 0, 0};
constexpr uint32_t kVersion = 1;

void put32(std::vector<uint8_t>& b, size_t at, uint32_t v) {
  for (int i = 0; i < 4; i++) b[at + i] = uint8_t(v >> (8 * i));
}
void put64(std::vector<uint8_t>& b, size_t at, uint64_t v) {
  for (int i = 0; i < 8; i++) b[at + i] = uint8_t(v >> (8 * i));
}
uint32_t get32(const std::vector<uint8_t>& b, size_t at) {
  uint32_t v = 0;
  for (int i = 0; i < 4; i++) v |= uint32_t(b[at + i]) << (8 * i);
  return v;
}
uint64_t get64(const std::vector<uint8_t>& b, size_t at) {
  uint64_t v = 0;
  for (int i = 0; i < 8; i++) v |= uint64_t(b[at + i]) << (8 * i);
  return v;
}
size_t align64(size_t v) { return (v + 63) & ~size_t(63); }

bool is_matrix(const std::string& name) {
  return name.find("norm") == std::string::npos;
}

}  // namespace

const Tensor& Weights::get(const std::string& name) const {
  for (auto& t : tensors)
    if (t.name == name) return t;
  throw FormatError("missing tensor " + name);
}

uint64_t tensor_bytes(DType t, uint32_t rows, uint32_t cols) {
  switch (t) {
    case DType::F32:
      return uint64_t(rows) * cols * 4;
    case DType::Q8:
    case DType::Q4:
      if (cols % kBlock != 0) throw FormatError("quantised tensor width is not a multiple of 32");
      return uint64_t(rows) * (cols / kBlock) * (t == DType::Q8 ? kQ8BlockBytes : kQ4BlockBytes);
  }
  throw FormatError("unknown dtype");
}

NetConfig reference_net(int id) {
  NetConfig c;
  switch (id) {
    case 0: c = {256, 64, 2, 4, 192, 64, 0}; break;
    case 1: c = {512, 96, 4, 4, 288, 96, 0}; break;
    case 2: c = {1024, 128, 6, 8, 384, 128, 0}; break;
    default: throw FormatError("unknown reference network");
  }
  c.seed = 0x6e6574776f726b30ULL + uint64_t(id);  // "network0" + id
  return c;
}

std::vector<TensorSpec> required_tensors(const NetConfig& c) {
  std::vector<TensorSpec> v;
  v.push_back({"tok_emb", c.vocab, c.d_model});
  v.push_back({"pos_emb", c.max_seq, c.d_model});
  for (uint32_t l = 0; l < c.n_layers; l++) {
    std::string p = "l" + std::to_string(l) + ".";
    v.push_back({p + "attn_norm", 1, c.d_model});
    v.push_back({p + "wq", c.d_model, c.d_model});
    v.push_back({p + "wk", c.d_model, c.d_model});
    v.push_back({p + "wv", c.d_model, c.d_model});
    v.push_back({p + "wo", c.d_model, c.d_model});
    v.push_back({p + "ffn_norm", 1, c.d_model});
    v.push_back({p + "w_gate", c.d_ff, c.d_model});
    v.push_back({p + "w_up", c.d_ff, c.d_model});
    v.push_back({p + "w_down", c.d_model, c.d_ff});
  }
  v.push_back({"out_norm", 1, c.d_model});
  v.push_back({"out_proj", c.vocab, c.d_model});
  return v;
}

Weights generate(const NetConfig& cfg) {
  Weights w;
  w.cfg = cfg;
  Rng base(cfg.seed);
  auto specs = required_tensors(cfg);
  for (size_t i = 0; i < specs.size(); i++) {
    const auto& s = specs[i];
    Tensor t;
    t.name = s.name;
    t.dtype = DType::F32;
    t.rows = s.rows;
    t.cols = s.cols;
    t.data.resize(tensor_bytes(DType::F32, s.rows, s.cols));
    float* f = t.f32_mut();
    Rng r = base.fork(i + 1);
    size_t n = size_t(s.rows) * s.cols;
    bool norm = !is_matrix(s.name);
    double scale;
    if (s.name == "tok_emb") scale = 1.0;
    else if (s.name == "pos_emb") scale = 0.1;
    else if (s.name == "out_proj") scale = 2.0 / std::sqrt(double(cfg.d_model));
    else if (s.name.find("w_down") != std::string::npos) scale = 1.0 / std::sqrt(double(cfg.d_ff));
    else scale = 1.0 / std::sqrt(double(cfg.d_model));
    for (size_t k = 0; k < n; k++) {
      double v = norm ? 1.0 + 0.1 * r.approx_normal() : scale * r.approx_normal();
      f[k] = float(v);
    }
    w.tensors.push_back(std::move(t));
  }
  return w;
}

Weights quantised_copy(const Weights& w, DType t) {
  Weights q;
  q.cfg = w.cfg;
  for (auto& src : w.tensors) {
    if (!is_matrix(src.name) || t == DType::F32) {
      q.tensors.push_back(src);
      continue;
    }
    Tensor d;
    d.name = src.name;
    d.dtype = t;
    d.rows = src.rows;
    d.cols = src.cols;
    d.data = quantise(t, src.f32(), src.rows, src.cols);
    q.tensors.push_back(std::move(d));
  }
  return q;
}

std::vector<uint8_t> serialize(const Weights& w) {
  size_t n = w.tensors.size();
  size_t dir_end = kHeaderBytes + n * kDirEntryBytes;
  std::vector<size_t> offsets(n);
  size_t at = align64(dir_end);
  for (size_t i = 0; i < n; i++) {
    offsets[i] = at;
    at = align64(at + w.tensors[i].data.size());
  }
  std::vector<uint8_t> b(at + kTrailerBytes, 0);
  std::memcpy(b.data(), kMagic, 8);
  put32(b, 8, kVersion);
  put32(b, 12, 0);
  put32(b, 16, w.cfg.vocab);
  put32(b, 20, w.cfg.d_model);
  put32(b, 24, w.cfg.n_layers);
  put32(b, 28, w.cfg.n_heads);
  put32(b, 32, w.cfg.d_ff);
  put32(b, 36, w.cfg.max_seq);
  put32(b, 40, uint32_t(n));
  put64(b, 44, w.cfg.seed);
  for (size_t i = 0; i < n; i++) {
    const Tensor& t = w.tensors[i];
    size_t e = kHeaderBytes + i * kDirEntryBytes;
    if (t.name.size() >= 32) throw FormatError("tensor name too long: " + t.name);
    std::memcpy(&b[e], t.name.data(), t.name.size());
    put32(b, e + 32, uint32_t(t.dtype));
    put32(b, e + 36, t.rows);
    put32(b, e + 40, t.cols);
    put64(b, e + 48, offsets[i]);
    put64(b, e + 56, t.data.size());
    auto h = sha256(t.data.data(), t.data.size());
    std::memcpy(&b[e + 64], h.data(), 32);
    std::memcpy(&b[offsets[i]], t.data.data(), t.data.size());
  }
  auto h = sha256(b.data(), at);
  std::memcpy(&b[at], h.data(), 32);
  return b;
}

Weights parse(const std::vector<uint8_t>& b) {
  if (b.size() < kHeaderBytes + kTrailerBytes) throw FormatError("file too short");
  if (std::memcmp(b.data(), kMagic, 8) != 0) throw FormatError("bad magic");
  if (get32(b, 8) != kVersion) throw FormatError("unsupported version");
  size_t body = b.size() - kTrailerBytes;
  auto h = sha256(b.data(), body);
  if (std::memcmp(h.data(), &b[body], 32) != 0) throw FormatError("trailer hash mismatch");
  Weights w;
  w.cfg.vocab = get32(b, 16);
  w.cfg.d_model = get32(b, 20);
  w.cfg.n_layers = get32(b, 24);
  w.cfg.n_heads = get32(b, 28);
  w.cfg.d_ff = get32(b, 32);
  w.cfg.max_seq = get32(b, 36);
  uint32_t n = get32(b, 40);
  w.cfg.seed = get64(b, 44);
  const NetConfig& c = w.cfg;
  if (c.vocab == 0 || c.vocab > 65536 || c.d_model == 0 || c.d_model > 16384 || c.n_layers == 0 ||
      c.n_layers > 512 || c.n_heads == 0 || c.d_model % c.n_heads != 0 || c.d_ff == 0 || c.d_ff > 65536 ||
      c.max_seq == 0 || c.max_seq > 65536)
    throw FormatError("implausible network shape");
  if (n > kMaxTensors) throw FormatError("too many tensors");
  size_t dir_end = kHeaderBytes + size_t(n) * kDirEntryBytes;
  if (dir_end > body) throw FormatError("directory runs past the end");
  std::vector<std::pair<uint64_t, uint64_t>> spans;
  std::set<std::string> names;
  for (uint32_t i = 0; i < n; i++) {
    size_t e = kHeaderBytes + size_t(i) * kDirEntryBytes;
    const char* np = reinterpret_cast<const char*>(&b[e]);
    size_t nl = strnlen(np, 32);
    if (nl == 0 || nl == 32) throw FormatError("bad tensor name");
    Tensor t;
    t.name.assign(np, nl);
    if (!names.insert(t.name).second) throw FormatError("duplicate tensor " + t.name);
    uint32_t dt = get32(b, e + 32);
    if (dt > 2) throw FormatError("unknown dtype in " + t.name);
    t.dtype = DType(dt);
    t.rows = get32(b, e + 36);
    t.cols = get32(b, e + 40);
    uint64_t off = get64(b, e + 48);
    uint64_t nb = get64(b, e + 56);
    if (nb != tensor_bytes(t.dtype, t.rows, t.cols)) throw FormatError("size mismatch in " + t.name);
    if (off % 64 != 0 || off < dir_end || off > body || nb > body - off)
      throw FormatError("bad offset in " + t.name);
    spans.push_back({off, off + nb});
    t.data.assign(b.begin() + off, b.begin() + off + nb);
    auto th = sha256(t.data.data(), t.data.size());
    if (std::memcmp(th.data(), &b[e + 64], 32) != 0) throw FormatError("hash mismatch in " + t.name);
    w.tensors.push_back(std::move(t));
  }
  std::sort(spans.begin(), spans.end());
  for (size_t i = 1; i < spans.size(); i++)
    if (spans[i].first < spans[i - 1].second) throw FormatError("overlapping tensors");
  for (auto& s : required_tensors(c)) {
    const Tensor& t = w.get(s.name);
    if (t.rows != s.rows || t.cols != s.cols) throw FormatError("wrong shape for " + s.name);
  }
  return w;
}

void save(const Weights& w, const std::string& path) {
  auto bytes = serialize(w);
  std::string tmp = path + ".tmp";
  {
    std::ofstream f(tmp, std::ios::binary | std::ios::trunc);
    if (!f) throw FormatError("cannot write " + tmp);
    f.write(reinterpret_cast<const char*>(bytes.data()), std::streamsize(bytes.size()));
    if (!f) throw FormatError("short write to " + tmp);
  }
  if (std::rename(tmp.c_str(), path.c_str()) != 0) throw FormatError("cannot rename to " + path);
}

Weights load(const std::string& path) {
  std::ifstream f(path, std::ios::binary);
  if (!f) throw FormatError("cannot open " + path);
  std::vector<uint8_t> bytes((std::istreambuf_iterator<char>(f)), std::istreambuf_iterator<char>());
  return parse(bytes);
}

}  // namespace gm
