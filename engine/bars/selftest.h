// Engine self-tests. They are not bars: they show that the answer keys and
// checkers behave as intended (they accept a correct implementation and
// catch planted bugs).
#pragma once

#include <vector>

#include "result.h"

namespace gm::bars {

std::vector<BarResult> run_selftests(const Profile& p);

}  // namespace gm::bars
