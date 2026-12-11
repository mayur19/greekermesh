#include "agreement.h"

#include <algorithm>
#include <atomic>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <map>
#include <memory>
#include <thread>

#include "gm/cluster.h"
#include "gm/common.h"
#include "gm/reference.h"

namespace gm::bars {

std::vector<uint32_t> AgreementRecord::input_vec() const {
  return std::vector<uint32_t>(input, input + n_in);
}

std::vector<uint32_t> AgreementRecord::boundaries(uint32_t n_layers) const {
  std::vector<uint32_t> b{0};
  for (int i = 0; i + 1 < n_stages; i++) b.push_back(cuts[i]);
  b.push_back(n_layers);
  return b;
}

void AgreementRecord::encode(uint8_t* d) const {
  std::memset(d, 0, kRecordBytes);
  d[0] = net;
  d[1] = n_in;
  d[2] = max_new;
  d[3] = n_stages;
  d[4] = cuts[0];
  d[5] = cuts[1];
  d[6] = cuts[2];
  d[8] = n_out;
  std::memcpy(d + 12, &min_margin, 4);
  for (uint32_t i = 0; i < kMaxIn; i++) {
    d[16 + 2 * i] = uint8_t(input[i]);
    d[17 + 2 * i] = uint8_t(input[i] >> 8);
  }
  for (uint32_t i = 0; i < kMaxNew; i++) {
    d[96 + 2 * i] = uint8_t(out[i]);
    d[97 + 2 * i] = uint8_t(out[i] >> 8);
  }
}

AgreementRecord AgreementRecord::decode(const uint8_t* s) {
  AgreementRecord r;
  r.net = s[0];
  r.n_in = s[1];
  r.max_new = s[2];
  r.n_stages = s[3];
  r.cuts[0] = s[4];
  r.cuts[1] = s[5];
  r.cuts[2] = s[6];
  r.n_out = s[8];
  std::memcpy(&r.min_margin, s + 12, 4);
  for (uint32_t i = 0; i < kMaxIn; i++) r.input[i] = uint16_t(s[16 + 2 * i] | (s[17 + 2 * i] << 8));
  for (uint32_t i = 0; i < kMaxNew; i++) r.out[i] = uint16_t(s[96 + 2 * i] | (s[97 + 2 * i] << 8));
  return r;
}

AgreementRecord make_request(uint64_t seed, uint64_t i) {
  Rng r = Rng(seed).fork(i);
  AgreementRecord rec;
  uint64_t pick = r.below(100);
  rec.net = pick < 50 ? 0 : pick < 85 ? 1 : 2;
  NetConfig c = reference_net(rec.net);
  rec.n_in = uint8_t(r.range(4, kMaxIn));
  rec.max_new = uint8_t(r.range(4, kMaxNew));
  uint64_t max_stages = std::min<uint64_t>(4, c.n_layers);
  rec.n_stages = uint8_t(r.range(2, max_stages));
  // Choose n_stages-1 distinct cut points in 1..n_layers-1, increasing.
  std::vector<uint8_t> pool;
  for (uint32_t l = 1; l < c.n_layers; l++) pool.push_back(uint8_t(l));
  for (int k = 0; k + 1 < rec.n_stages; k++) {
    size_t j = k + r.below(pool.size() - k);
    std::swap(pool[k], pool[j]);
  }
  std::sort(pool.begin(), pool.begin() + (rec.n_stages - 1));
  for (int k = 0; k + 1 < rec.n_stages; k++) rec.cuts[k] = pool[k];
  for (uint32_t k = 0; k < rec.n_in; k++) rec.input[k] = uint16_t(r.below(c.vocab));
  return rec;
}

bool agrees(const AgreementRecord& e, const std::vector<uint32_t>& got) {
  bool same = got.size() == e.n_out;
  for (size_t i = 0; same && i < got.size(); i++) same = got[i] == e.out[i];
  if (same) return true;
  return got.size() == e.n_out && double(e.min_margin) < kTieMargin;
}

std::string network_path(const Profile& p, int net) {
  return p.networks_dir() + "/n" + std::to_string(net) + ".gmw";
}

void ensure_networks(const Profile& p) {
  mkdirs(p.networks_dir());
  for (int n = 0; n < kReferenceNets; n++) {
    std::string path = network_path(p, n);
    if (!std::filesystem::exists(path)) save(generate(reference_net(n)), path);
  }
}

std::vector<Weights> load_networks(const Profile& p) {
  ensure_networks(p);
  std::vector<Weights> ws;
  for (int n = 0; n < kReferenceNets; n++) ws.push_back(load(network_path(p, n)));
  return ws;
}

void gen_agreement(const Profile& p) {
  auto nets = load_networks(p);
  uint64_t n = p.agreement_requests;
  std::vector<uint8_t> body(n * kRecordBytes);
  unsigned threads = std::max(1u, std::thread::hardware_concurrency());
  std::atomic<uint64_t> next{0};
  std::vector<std::thread> pool;
  for (unsigned t = 0; t < threads; t++) {
    pool.emplace_back([&] {
      for (;;) {
        uint64_t i = next.fetch_add(1);
        if (i >= n) return;
        AgreementRecord rec = make_request(kSeed, i);
        Generation g = reference_generate(nets[rec.net], rec.input_vec(), rec.max_new);
        rec.n_out = uint8_t(g.tokens.size());
        for (size_t k = 0; k < g.tokens.size(); k++) rec.out[k] = uint16_t(g.tokens[k]);
        rec.min_margin = float(g.min_margin);
        rec.encode(&body[i * kRecordBytes]);
      }
    });
  }
  for (auto& th : pool) th.join();
  mkdirs(p.dir("agreement"));
  std::string path = p.dir("agreement") + "/expected.bin";
  std::ofstream f(path, std::ios::binary | std::ios::trunc);
  uint8_t head[kAgreementHeader] = {'G', 'M', 'A', 'G', 'R', 'E', 'E', '1'};
  for (int i = 0; i < 8; i++) head[8 + i] = uint8_t(n >> (8 * i));
  for (int i = 0; i < 8; i++) head[16 + i] = uint8_t(kSeed >> (8 * i));
  head[24] = uint8_t(kRecordBytes);
  f.write(reinterpret_cast<char*>(head), kAgreementHeader);
  f.write(reinterpret_cast<char*>(body.data()), std::streamsize(body.size()));
  if (!f) throw std::runtime_error("short write to " + path);
}

std::vector<AgreementRecord> read_expected(const Profile& p) {
  std::string path = p.dir("agreement") + "/expected.bin";
  std::ifstream f(path, std::ios::binary);
  if (!f) throw std::runtime_error(path + " missing; run `gm gen agreement` first");
  std::vector<uint8_t> b((std::istreambuf_iterator<char>(f)), std::istreambuf_iterator<char>());
  if (b.size() < kAgreementHeader || std::memcmp(b.data(), "GMAGREE1", 8) != 0)
    throw std::runtime_error(path + ": bad header");
  uint64_t n = 0;
  for (int i = 0; i < 8; i++) n |= uint64_t(b[8 + i]) << (8 * i);
  if (b.size() != kAgreementHeader + n * kRecordBytes) throw std::runtime_error(path + ": wrong size");
  std::vector<AgreementRecord> out;
  out.reserve(n);
  for (uint64_t i = 0; i < n; i++) out.push_back(AgreementRecord::decode(&b[kAgreementHeader + i * kRecordBytes]));
  return out;
}

BarResult check_agreement(const Profile& p) {
  auto expected = read_expected(p);
  BarResult res;
  res.bar = "agreement";
  res.total = expected.size();
  res.eligible = p.eligible;
  res.notes.push_back("local worker processes, not a physical multi-machine result (ENV-012)");
  std::map<std::pair<int, std::vector<uint32_t>>, std::unique_ptr<LocalCluster>> clusters;
  for (const auto& e : expected) {
    NetConfig c = reference_net(e.net);
    auto key = std::make_pair(int(e.net), e.boundaries(c.n_layers));
    try {
      auto& cl = clusters[key];
      if (!cl) cl = LocalCluster::launch({network_path(p, e.net), key.second});
      if (agrees(e, cl->generate(e.input_vec(), e.max_new))) res.pass++;
    } catch (const NotImplemented& ni) {
      res.blocking = std::string(ni.task()) + " (" + ni.feature() + ")";
      break;  // every remaining request fails the same way
    }
  }
  for (auto& [k, cl] : clusters)
    if (cl) cl->shutdown();
  return res;
}

}  // namespace gm::bars
