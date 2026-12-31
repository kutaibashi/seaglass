cmake_minimum_required(VERSION 3.28)
project(seaglass VERSION 0.4.0 LANGUAGES CXX)
if(WIN32)
  enable_language(RC)
endif()

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
if(NOT CMAKE_BUILD_TYPE)
  set(CMAKE_BUILD_TYPE Release)
endif()

include(GNUInstallDirs)
find_package(Qt6 6.10 REQUIRED COMPONENTS Network Quick Test)
if(NOT WIN32)
  find_package(Qt6 6.10 REQUIRED COMPONENTS DBus)
  find_package(KF6WindowSystem 6.24 REQUIRED)
endif()
qt_standard_project_setup(REQUIRES 6.10)
set(QT_QML_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/qml")

# What understands speech.
include(tools/get-voices.cmake)

# The Rust core. Cargo knows best whether anything changed, so it always runs.
find_program(CARGO cargo HINTS "$ENV{HOME}/.cargo/bin" "$ENV{USERPROFILE}/.cargo/bin" REQUIRED)
if(CMAKE_BUILD_TYPE STREQUAL "Debug")
  set(cargo_folder debug)
  set(cargo_options)
else()
  set(cargo_folder release)
  set(cargo_options --release)
endif()
set(cargo_target "${CMAKE_SOURCE_DIR}/target")
# What the program says of itself must not name the folders of this computer.
if(WIN32)
  file(TO_CMAKE_PATH "$ENV{USERPROFILE}" home)
  set(cargo_surroundings "SEAGLASS_HEADERS=${cargo_target}/headers")
  set(headers "${cargo_target}/headers")
else()
  set(home "$ENV{HOME}")
  set(cargo_surroundings "CXXFLAGS=-ffile-prefix-map=${home}=~")
  set(headers "${cargo_target}/cxxbridge")
  add_compile_options("-ffile-prefix-map=${CMAKE_SOURCE_DIR}=." "-ffile-prefix-map=${home}=~")
endif()
set(cargo_paths "build.rustflags=[\"--remap-path-prefix=${home}=~\"]")
set(core_library "${cargo_target}/${cargo_folder}/${CMAKE_STATIC_LIBRARY_PREFIX}bridge${CMAKE_STATIC_LIBRARY_SUFFIX}")
# The program that keeps a session. It stands beside the terminal, as it does
# where that is installed.
set(keeper_name "seaglass-keeper${CMAKE_EXECUTABLE_SUFFIX}")
set(keeper "${CMAKE_BINARY_DIR}/app/${keeper_name}")
if(WIN32)
  # Qt puts programs at the top there, beside the libraries they need.
  set(keeper "${CMAKE_BINARY_DIR}/${keeper_name}")
endif()
add_custom_target(core-build
  COMMAND ${CMAKE_COMMAND} -E env "RUSTUP_AUTO_INSTALL=0" "${cargo_surroundings}"
    "${CARGO}" build --quiet --locked --package bridge --package term ${cargo_options} --config "${cargo_paths}"
  COMMAND ${CMAKE_COMMAND} -E copy_if_different "${cargo_target}/${cargo_folder}/${keeper_name}" "${keeper}"
  WORKING_DIRECTORY "${CMAKE_SOURCE_DIR}"
  # With its header, what is compiled against it follows in the same build.
  BYPRODUCTS "${core_library}" "${keeper}" "${headers}/bridge/src/lib.rs.h"
  COMMENT "Building the Rust core"
  USES_TERMINAL
  VERBATIM)
add_library(core INTERFACE)
add_dependencies(core core-build)
target_include_directories(core SYSTEM INTERFACE "${headers}")
target_link_libraries(core INTERFACE "${core_library}")
if(WIN32)
  # What the core asks of Windows.
  target_link_libraries(core INTERFACE advapi32 bcrypt dbghelp kernel32 ntdll ole32 oleaut32 pdh powrprof psapi shell32 user32 userenv ws2_32)
endif()

enable_testing()
add_subdirectory(app)
if(NOT WIN32)
  include(packaging/package.cmake)
endif()
