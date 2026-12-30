cmake_minimum_required(VERSION 3.28)
project(seaglass-trial LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
if(NOT CMAKE_BUILD_TYPE)
  set(CMAKE_BUILD_TYPE Release)
endif()

find_package(Qt6 6.10 REQUIRED COMPONENTS Quick)
qt_standard_project_setup(REQUIRES 6.10)

find_program(CARGO cargo HINTS "$ENV{HOME}/.cargo/bin" "$ENV{USERPROFILE}/.cargo/bin" REQUIRED)
get_filename_component(seaglass "${CMAKE_CURRENT_SOURCE_DIR}/../.." ABSOLUTE)
set(cargo_target "${CMAKE_BINARY_DIR}/target")
set(headers "${CMAKE_BINARY_DIR}/headers")
set(core "${cargo_target}/release/${CMAKE_STATIC_LIBRARY_PREFIX}trial${CMAKE_STATIC_LIBRARY_SUFFIX}")
add_custom_target(core-build
  COMMAND "${CMAKE_COMMAND}" -E env "TRIAL_HEADERS=${headers}" "${CARGO}" build --locked --release --package trial --target-dir "${cargo_target}"
  WORKING_DIRECTORY "${seaglass}"
  BYPRODUCTS "${core}" "${headers}/bridge/src/lib.rs.h"
  USES_TERMINAL
  VERBATIM)

# The Arabic rows are laid out and painted by the files of Seaglass, unchanged.
set(shared borders colours contrast interface pictures row_layout row_painter underlines)
list(TRANSFORM shared PREPEND "${seaglass}/app/src/")
list(TRANSFORM shared APPEND ".cpp")
qt_add_executable(seaglass-trial src/main.cpp ${shared})
add_dependencies(seaglass-trial core-build)
target_include_directories(seaglass-trial PRIVATE "${seaglass}/app/src")
target_include_directories(seaglass-trial SYSTEM PRIVATE "${headers}")
target_link_libraries(seaglass-trial PRIVATE Qt6::Quick "${core}")
if(WIN32)
  # Without this, Windows opens a black console beside the window.
  set_target_properties(seaglass-trial PROPERTIES WIN32_EXECUTABLE ON)
  target_compile_definitions(seaglass-trial PRIVATE NOMINMAX)
  target_link_libraries(seaglass-trial PRIVATE advapi32 bcrypt dbghelp kernel32 ntdll ole32 shell32 user32 userenv ws2_32)
endif()

# What the program looks for beside itself.
set(PLEX "/usr/share/fonts/truetype/ibm-plex" CACHE PATH "Where the IBM Plex fonts are")
file(GLOB letters "${PLEX}/IBMPlexMono-Regular.*" "${PLEX}/IBMPlexMono-Bold.*" "${PLEX}/IBMPlexMono-Italic.*"
  "${PLEX}/IBMPlexSansArabic-Regular.*" "${PLEX}/IBMPlexSansArabic-Bold.*" "${PLEX}/LICENSE.txt")
if(NOT letters)
  message(FATAL_ERROR "There are no IBM Plex fonts in ${PLEX}.")
endif()
add_custom_command(TARGET seaglass-trial POST_BUILD
  COMMAND "${CMAKE_COMMAND}" -E make_directory "$<TARGET_FILE_DIR:seaglass-trial>/fonts"
  COMMAND "${CMAKE_COMMAND}" -E copy_if_different ${letters} "$<TARGET_FILE_DIR:seaglass-trial>/fonts"
  COMMAND "${CMAKE_COMMAND}" -E copy_if_different "${CMAKE_CURRENT_SOURCE_DIR}/arabic-sample.txt" "$<TARGET_FILE_DIR:seaglass-trial>"
  VERBATIM)
