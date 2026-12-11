// gm-engine: the engine-side command line. The Rust `gm` command calls it
// for the two engine bars; you can also run it directly.
//
//   gm-engine gen      networks|agreement|kernels [--profile full|small]
//   gm-engine check    agreement|kernels          [--profile full|small]
//   gm-engine selftest                            [--profile full|small]
//   gm-engine bench    weights_load_s|ref_rate|decode_tok_s|qmatvec_q8_gmacs|qmatvec_q4_gmacs
//   gm-engine info     FILE.gmw
//   gm-engine ref      --net N --tokens 1,2,3 --max-new K [--stages 0,2,4]
//   gm-engine version
//
// Lines starting with "RESULT " or "BENCH " carry JSON for the Rust side.

#include <atomic>
#include <chrono>
#include <cstdio>
#include <cstring>
#include <filesystem>
#include <iostream>
#include <sstream>
#include <string>
#include <thread>
#include <vector>

#include "agreement.h"
#include "gm/cluster.h"
#include "gm/common.h"
#include "gm/kernels.h"
#include "gm/quant.h"
#include "gm/reference.h"
#include "gm/sha256.h"
#include "gm/weights.h"
#include "kernels_bar.h"
#include "result.h"
#include "selftest.h"

using namespace gm;
using namespace gm::bars;

namespace {

constexpr int kExitNotImplemented = 3;
const char* kVersion = "0.1.0";

struct Args {
  std::vector<std::string> pos;
  std::vector<std::pair<std::string, std::string>> opts;
  std::string opt(const std::string& k, const std::string& def = "") const {
    for (auto it = opts.rbegin(); it != opts.rend(); ++it)
      if (it->first == k) return it->second;
    return def;
  }
};

Args parse_args(int argc, char** argv) {
  Args a;
  for (int i = 1; i < argc; i++) {
    std::string s = argv[i];
    if (s.rfind("--", 0) == 0) {
      a.opts.push_back({s, i + 1 < argc ? argv[++i] : ""});
    } else {
      a.pos.push_back(s);
    }
  }
  return a;
}

std::string find_repo(const Args& a) {
  std::string r = a.opt("--repo");
  if (!r.empty()) return r;
  if (const char* e = std::getenv("GM_REPO")) return e;
  auto d = std::filesystem::current_path();
  for (;;) {
    if (std::filesystem::exists(d / "benchmarks" / "budgets.json")) return d.string();
    if (!d.has_parent_path() || d.parent_path() == d) return std::filesystem::current_path().string();
    d = d.parent_path();
  }
}

std::vector<uint32_t> parse_list(const std::string& s) {
  std::vector<uint32_t> v;
  std::stringstream ss(s);
  std::string item;
  while (std::getline(ss, item, ','))
    if (!item.empty()) v.push_back(uint32_t(std::stoul(item)));
  return v;
}

void emit(const BarResult& r, const Profile& p) {
  std::cout << r.line() << "\n" << "RESULT " << r.json() << "\n";
  r.save(p);
}

int usage() {
  std::cerr << "usage: gm-engine <gen|check|selftest|bench|info|ref|version> [options]\n";
  return 2;
}

int cmd_info(const std::string& path) {
  Weights w = load(path);
  std::printf("vocab %u  d_model %u  layers %u  heads %u  d_ff %u  max_seq %u  seed %llx  tensors %zu\n",
              w.cfg.vocab, w.cfg.d_model, w.cfg.n_layers, w.cfg.n_heads, w.cfg.d_ff, w.cfg.max_seq,
              (unsigned long long)w.cfg.seed, w.tensors.size());
  return 0;
}

int cmd_ref(const Args& a, const Profile& p) {
  int net = std::stoi(a.opt("--net", "0"));
  auto nets = load_networks(p);
  if (net < 0 || net >= kReferenceNets) throw std::invalid_argument("--net must be 0, 1 or 2");
  const Weights& w = nets[net];
  auto toks = parse_list(a.opt("--tokens"));
  uint32_t max_new = uint32_t(std::stoul(a.opt("--max-new", "8")));
  std::string stages = a.opt("--stages");
  Generation g = stages.empty() ? reference_generate(w, toks, max_new)
                                : staged_generate(w, parse_list(stages), toks, max_new);
  for (size_t i = 0; i < g.tokens.size(); i++) std::printf("%s%u", i ? "," : "", g.tokens[i]);
  std::printf("\nmin_margin %.6g\n", g.min_margin);
  return 0;
}

double seconds_since(std::chrono::steady_clock::time_point t) {
  return std::chrono::duration<double>(std::chrono::steady_clock::now() - t).count();
}

int cmd_bench(const std::string& metric, const Profile& p) {
  double value = 0;
  if (metric == "weights_load_s") {
    ensure_networks(p);
    std::string path = network_path(p, 2);
    const int reps = 20;
    auto t = std::chrono::steady_clock::now();
    for (int i = 0; i < reps; i++) {
      Weights w = load(path);
      if (w.tensors.empty()) return 1;
    }
    value = seconds_since(t) / reps;
  } else if (metric == "ref_rate") {
    auto nets = load_networks(p);
    const uint64_t n = 3000;
    unsigned threads = std::max(1u, std::thread::hardware_concurrency());
    std::atomic<uint64_t> next{0};
    auto t = std::chrono::steady_clock::now();
    std::vector<std::thread> pool;
    for (unsigned k = 0; k < threads; k++)
      pool.emplace_back([&] {
        for (uint64_t i; (i = next.fetch_add(1)) < n;) {
          auto rec = make_request(kSeed, i);
          reference_generate(nets[rec.net], rec.input_vec(), rec.max_new);
        }
      });
    for (auto& th : pool) th.join();
    value = double(n) / seconds_since(t);
  } else if (metric == "decode_tok_s") {
    ensure_networks(p);
    const uint32_t n = 128;
    auto t = std::chrono::steady_clock::now();
    auto toks = single_node_generate(network_path(p, 2), {1, 2, 3, 4}, n, 1);
    value = double(toks.size()) / seconds_since(t);
  } else if (metric == "qmatvec_q8_gmacs" || metric == "qmatvec_q4_gmacs") {
    DType dt = metric == "qmatvec_q8_gmacs" ? DType::Q8 : DType::Q4;
    const uint32_t rows = 4096, cols = 4096, reps = 50;
    Rng r(kSeed);
    std::vector<float> w(size_t(rows) * cols), x(cols), y(rows);
    for (auto& v : w) v = float(r.approx_normal());
    for (auto& v : x) v = float(r.approx_normal());
    auto q = quantise(dt, w.data(), rows, cols);
    auto t = std::chrono::steady_clock::now();
    for (uint32_t i = 0; i < reps; i++) qmatvec(dt, q.data(), rows, cols, x.data(), y.data());
    value = double(rows) * cols * reps / seconds_since(t) / 1e9;
  } else {
    std::cerr << "unknown metric " << metric << "\n";
    return 2;
  }
  std::printf("BENCH {\"metric\":\"%s\",\"value\":%.6f}\n", metric.c_str(), value);
  return 0;
}

}  // namespace

int main(int argc, char** argv) {
  Args a = parse_args(argc, argv);
  if (a.pos.empty()) return usage();
  std::string cmd = a.pos[0];
  std::string sub = a.pos.size() > 1 ? a.pos[1] : "";
  Profile p;
  std::string pname = a.opt("--profile", "full");
  if (!profile_by_name(pname, find_repo(a), &p)) {
    std::cerr << "unknown profile " << pname << " (use full or small)\n";
    return 2;
  }
  try {
    if (cmd == "version") {
      std::printf("gm-engine %s\n", kVersion);
      return 0;
    }
    if (cmd == "info") return sub.empty() ? usage() : cmd_info(sub);
    if (cmd == "ref") return cmd_ref(a, p);
    if (cmd == "bench") return cmd_bench(sub, p);
    if (cmd == "gen") {
      auto t = std::chrono::steady_clock::now();
      if (sub == "networks") ensure_networks(p);
      else if (sub == "agreement") gen_agreement(p);
      else if (sub == "kernels") mkdirs(p.dir("kernels"));  // regenerated from the seed on every run
      else return usage();
      std::printf("gen %s (%s): %.1f s\n", sub.c_str(), p.name.c_str(), seconds_since(t));
      return 0;
    }
    if (cmd == "check") {
      if (sub == "agreement") emit(check_agreement(p), p);
      else if (sub == "kernels") emit(check_kernels(p), p);
      else return usage();
      return 0;
    }
    if (cmd == "selftest") {
      bool all = true;
      for (auto& r : run_selftests(p)) {
        emit(r, p);
        all = all && r.ok;
      }
      return all ? 0 : 1;
    }
  } catch (const NotImplemented& e) {
    std::cerr << "error: " << e.what() << "\n";
    return kExitNotImplemented;
  } catch (const std::exception& e) {
    std::cerr << "error: " << e.what() << "\n";
    return 1;
  }
  return usage();
}
