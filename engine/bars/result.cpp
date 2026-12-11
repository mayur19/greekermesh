#include "result.h"

#include <cstdio>
#include <filesystem>
#include <fstream>
#include <sstream>

namespace gm::bars {

bool profile_by_name(const std::string& name, const std::string& repo, Profile* p) {
  p->name = name;
  p->repo = repo;
  p->root = repo + "/data/" + name;
  if (name == "full") {
    p->eligible = true;
    p->agreement_requests = 100000;
    p->kernel_cases = 1000000;
    p->selftest_requests = 300;
    return true;
  }
  if (name == "small") {
    p->eligible = false;
    p->agreement_requests = 2000;
    p->kernel_cases = 20000;
    p->selftest_requests = 60;
    return true;
  }
  return false;
}

std::string json_escape(const std::string& s) {
  std::string o;
  for (char c : s) {
    switch (c) {
      case '"': o += "\\\""; break;
      case '\\': o += "\\\\"; break;
      case '\n': o += "\\n"; break;
      default:
        if (static_cast<unsigned char>(c) < 0x20) {
          char buf[8];
          std::snprintf(buf, sizeof buf, "\\u%04x", c);
          o += buf;
        } else {
          o += c;
        }
    }
  }
  return o;
}

std::string BarResult::line() const {
  char buf[128];
  std::snprintf(buf, sizeof buf, "%-28s %10llu / %-10llu", bar.c_str(), (unsigned long long)pass,
                (unsigned long long)total);
  std::string s = buf;
  if (self_test) s += ok ? " (self-test, not a bar)" : " (self-test FAILED)";
  else if (!eligible) s += " NOT ELIGIBLE (below full scale)";
  if (!blocking.empty()) s += "  blocked by " + blocking;
  return s;
}

std::string BarResult::json() const {
  std::ostringstream o;
  o << "{\"bar\":\"" << json_escape(bar) << "\",\"pass\":" << pass << ",\"total\":" << total
    << ",\"eligible\":" << (eligible ? "true" : "false") << ",\"self_test\":" << (self_test ? "true" : "false")
    << ",\"ok\":" << (ok ? "true" : "false") << ",\"blocking\":";
  if (blocking.empty()) o << "null";
  else o << "\"" << json_escape(blocking) << "\"";
  o << ",\"notes\":[";
  for (size_t i = 0; i < notes.size(); i++) o << (i ? "," : "") << "\"" << json_escape(notes[i]) << "\"";
  o << "]}";
  return o.str();
}

void BarResult::save(const Profile& p) const {
  std::string dir = p.root + "/results";
  mkdirs(dir);
  std::ofstream f(dir + "/" + bar + ".json");
  f << json();
}

void mkdirs(const std::string& path) {
  std::error_code ec;
  std::filesystem::create_directories(path, ec);
}

}  // namespace gm::bars
