cmake_minimum_required(VERSION 3.16)
project(greekermesh_engine CXX)

# Standard library only. No downloads, no third-party packages.
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
if(NOT CMAKE_BUILD_TYPE)
  set(CMAKE_BUILD_TYPE Release)
endif()
set(CMAKE_CXX_FLAGS_RELEASE "-O2 -g1")
add_compile_options(-Wall -Wextra -Wpedantic)

find_package(Threads REQUIRED)

add_library(gmengine STATIC
  src/sha256.cpp
  src/weights.cpp
  src/quant.cpp
  src/reference.cpp
  src/kernels.cpp
  src/cluster.cpp
)
target_include_directories(gmengine PUBLIC include)
target_link_libraries(gmengine PUBLIC Threads::Threads)

add_library(gmbars STATIC
  bars/agreement.cpp
  bars/kernels_bar.cpp
  bars/selftest.cpp
  bars/result.cpp
)
target_include_directories(gmbars PUBLIC include bars)
target_link_libraries(gmbars PUBLIC gmengine)

add_executable(gm-engine tools/gm_engine.cpp)
target_link_libraries(gm-engine PRIVATE gmbars)

enable_testing()
add_executable(engine_tests tests/engine_tests.cpp)
target_link_libraries(engine_tests PRIVATE gmbars)
add_test(NAME engine_tests COMMAND engine_tests)
