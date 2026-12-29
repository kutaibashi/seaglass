cmake_minimum_required(VERSION 3.28)
project(seaglass VERSION 0.1.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
if(NOT CMAKE_BUILD_TYPE)
  set(CMAKE_BUILD_TYPE Release)
endif()

include(GNUInstallDirs)
find_package(Qt6 6.10 REQUIRED COMPONENTS DBus Network Quick Test)
find_package(KF6WindowSystem 6.24 REQUIRED)
qt_standard_project_setup(REQUIRES 6.10)
set(QT_QML_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/qml")

# The Rust core. Cargo knows best whether anything changed, so it always runs.
find_program(CARGO cargo HINTS "$ENV{HOME}/.cargo/bin" REQUIRED)
if(CMAKE_BUILD_TYPE STREQUAL "Debug")
  set(cargo_folder debug)
  set(cargo_options)
else()
  set(cargo_folder release)
  set(cargo_options --release)
endif()
set(cargo_target "${CMAKE_SOURCE_DIR}/target")
# What the program says of itself must not name the folders of this computer.
set(cargo_paths "build.rustflags=[\"--remap-path-prefix=$ENV{HOME}=~\"]")
add_compile_options("-ffile-prefix-map=${CMAKE_SOURCE_DIR}=." "-ffile-prefix-map=$ENV{HOME}=~")
set(core_library "${cargo_target}/${cargo_folder}/libbridge.a")
# The program that keeps a session. It stands beside the terminal, as it does
# where that is installed.
set(keeper "${CMAKE_BINARY_DIR}/app/seaglass-keeper")
add_custom_target(core-build
  COMMAND ${CMAKE_COMMAND} -E env "RUSTUP_AUTO_INSTALL=0" "CXXFLAGS=-ffile-prefix-map=$ENV{HOME}=~"
    "${CARGO}" build --quiet --locked --package bridge --package term ${cargo_options} --config "${cargo_paths}"
  COMMAND ${CMAKE_COMMAND} -E copy_if_different "${cargo_target}/${cargo_folder}/seaglass-keeper" "${keeper}"
  WORKING_DIRECTORY "${CMAKE_SOURCE_DIR}"
  # With its header, what is compiled against it follows in the same build.
  BYPRODUCTS "${core_library}" "${keeper}" "${cargo_target}/cxxbridge/bridge/src/lib.rs.h"
  COMMENT "Building the Rust core"
  USES_TERMINAL
  VERBATIM)
add_library(core INTERFACE)
add_dependencies(core core-build)
target_include_directories(core SYSTEM INTERFACE "${cargo_target}/cxxbridge")
target_link_libraries(core INTERFACE "${core_library}")

enable_testing()
add_subdirectory(app)
include(packaging/package.cmake)
