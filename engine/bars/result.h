// Profiles and bar results for the engine-side bars (sharded agreement
// and kernel correctness). The Rust `gm` command runs `gm-engine` and
// reads the RESULT lines it prints.
#pragma once

#include <cstdint>
#include <string>
#include <vector>

namespace gm::bars {

constexpr uint64_t kSeed = 0x677265656b65726dULL;  // shared with the Rust bars

struct Profile {
  std::string name;
  bool eligible = false;
  uint64_t agreement_requests = 0;
  uint64_t kernel_cases = 0;
  uint64_t selftest_requests = 0;
  std::string repo;  // repository root
  std::string root;  // data/<profile>
  std::string networks_dir() const { return repo + "/data/networks"; }
  std::string dir(const std::string& bar) const { return root + "/" + bar; }
};

// Only "full" counts; "small" is for development and prints NOT ELIGIBLE.
bool profile_by_name(const std::string& name, const std::string& repo, Profile* out);

struct BarResult {
  std::string bar;
  uint64_t pass = 0;
  uint64_t total = 0;
  bool eligible = false;
  bool self_test = false;
  bool ok = true;  // self-tests only: did the check behave as intended
  std::string blocking;
  std::vector<std::string> notes;

  std::string line() const;
  std::string json() const;
  void save(const Profile& p) const;
};

void mkdirs(const std::string& path);
std::string json_escape(const std::string& s);

}  // namespace gm::bars
