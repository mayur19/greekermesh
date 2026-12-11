#include "selftest.h"

#include <fstream>
#include <map>
#include <sstream>

#include "agreement.h"
#include "gm/common.h"
#include "gm/reference.h"
#include "gm/sha256.h"
#include "kernels_bar.h"

namespace gm::bars {
namespace {

BarResult st(const std::string& name, uint64_t pass, uint64_t total, bool ok) {
  BarResult r;
  r.bar = name;
  r.pass = pass;
  r.total = total;
  r.eligible = true;
  r.self_test = true;
  r.ok = ok;
  return r;
}

std::map<std::string, std::string> pinned_hashes(const Profile& p) {
  std::map<std::string, std::string> m;
  std::ifstream f(p.repo + "/fixtures/networks.txt");
  std::string line;
  while (std::getline(f, line)) {
    if (line.empty() || line[0] == '#') continue;
    std::istringstream is(line);
    std::string name, hex;
    is >> name >> hex;
    m[name] = hex;
  }
  return m;
}

BarResult networks_pinned(const Profile& p) {
  auto pins = pinned_hashes(p);
  uint64_t ok = 0;
  for (int n = 0; n < kReferenceNets; n++) {
    auto bytes = serialize(generate(reference_net(n)));
    auto h = sha256(bytes.data(), bytes.size());
    if (pins["n" + std::to_string(n)] == to_hex(h.data(), 32)) ok++;
  }
  return st("networks-deterministic", ok, kReferenceNets, ok == kReferenceNets);
}

BarResult reader_rejects_corruption() {
  auto good = serialize(generate(reference_net(0)));
  uint64_t total = 0, rejected = 0;
  bool round_trip = true;
  try {
    parse(good);
  } catch (...) {
    round_trip = false;
  }
  Rng r(kSeed ^ 0xc0ffee);
  for (int i = 0; i < 300; i++) {
    auto bad = good;
    switch (i % 3) {
      case 0: bad[r.below(bad.size())] ^= uint8_t(1 + r.below(255)); break;
      case 1: bad.resize(r.below(bad.size())); break;
      case 2: {
        // Point a tensor past the end, then fix the trailer so only the
        // directory check can catch it.
        size_t e = kHeaderBytes + r.below(10) * kDirEntryBytes;
        for (int k = 0; k < 8; k++) bad[e + 48 + k] = 0xff;
        auto h = sha256(bad.data(), bad.size() - kTrailerBytes);
        std::copy(h.begin(), h.end(), bad.end() - kTrailerBytes);
        break;
      }
    }
    total++;
    try {
      parse(bad);
    } catch (const FormatError&) {
      rejected++;
    }
  }
  return st("weights-reader-rejects-corruption", rejected, total, round_trip && rejected == total);
}

BarResult staged_reference_agrees(const Profile& p, const std::vector<Weights>& nets) {
  uint64_t ok = 0, n = p.selftest_requests;
  for (uint64_t i = 0; i < n; i++) {
    AgreementRecord rec = make_request(kSeed ^ 0x5157, i);
    const Weights& w = nets[rec.net];
    Generation ref = reference_generate(w, rec.input_vec(), rec.max_new);
    rec.n_out = uint8_t(ref.tokens.size());
    for (size_t k = 0; k < ref.tokens.size(); k++) rec.out[k] = uint16_t(ref.tokens[k]);
    rec.min_margin = float(ref.min_margin);
    Generation got = staged_generate(w, rec.boundaries(w.cfg.n_layers), rec.input_vec(), rec.max_new);
    if (agrees(rec, got.tokens)) ok++;
  }
  return st("agreement-oracle-accepts-staged-reference", ok, n, ok == n);
}

BarResult staged_planted_caught(const Profile& p, const std::vector<Weights>& nets) {
  uint64_t caught = 0, n = p.selftest_requests;
  for (uint64_t i = 0; i < n; i++) {
    AgreementRecord rec = make_request(kSeed ^ 0x5158, i);
    const Weights& w = nets[rec.net];
    Generation ref = reference_generate(w, rec.input_vec(), rec.max_new);
    rec.n_out = uint8_t(ref.tokens.size());
    for (size_t k = 0; k < ref.tokens.size(); k++) rec.out[k] = uint16_t(ref.tokens[k]);
    rec.min_margin = float(ref.min_margin);
    Generation bad = staged_generate(w, rec.boundaries(w.cfg.n_layers), rec.input_vec(), rec.max_new, true);
    if (!agrees(rec, bad.tokens)) caught++;
  }
  // A skipped layer can leave a short greedy output unchanged by chance, so
  // the check asks for at least 95% caught rather than all.
  return st("agreement-oracle-catches-skipped-layer", caught, n, caught * 100 >= n * 95);
}

BarResult kernel_oracle(uint64_t n) {
  uint64_t ok = 0;
  for (uint64_t i = 0; i < n; i++)
    if (case_passes(make_case(kSeed ^ 0x51, i), reference_as_kernel)) ok++;
  return st("kernel-oracle-accepts-reference", ok, n, ok == n);
}

BarResult kernel_planted(uint64_t n) {
  uint64_t multi = 0, caught = 0;
  for (uint64_t i = 0; i < n; i++) {
    KernelCase c = make_case(kSeed ^ 0x52, i);
    if (c.cols == kBlock) continue;  // one block: the planted bug cannot show
    multi++;
    if (!case_passes(c, planted_shifted_scale_kernel)) caught++;
  }
  return st("kernel-oracle-catches-shifted-scale", caught, multi, caught == multi);
}

}  // namespace

std::vector<BarResult> run_selftests(const Profile& p) {
  std::vector<BarResult> out;
  auto [sp, stot] = sha256_self_test();
  out.push_back(st("engine-sha256-vectors", sp, stot, sp == stot));
  out.push_back(networks_pinned(p));
  out.push_back(reader_rejects_corruption());
  auto nets = load_networks(p);
  out.push_back(staged_reference_agrees(p, nets));
  out.push_back(staged_planted_caught(p, nets));
  out.push_back(kernel_oracle(2000));
  out.push_back(kernel_planted(2000));
  return out;
}

}  // namespace gm::bars
