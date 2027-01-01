set_source_files_properties(qml/Look.qml qml/Speaking.qml PROPERTIES QT_QML_SINGLETON_TYPE TRUE)

# What each system does its own way. The files of both have the same names.
if(WIN32)
  set(system windows)
  set(system_sources src/windows/pipe.h src/windows/pipe.cpp)
else()
  set(system linux)
endif()
foreach(name folder_chooser global_key inside one_window tray wallet)
  list(APPEND system_sources src/${system}/${name}.h src/${system}/${name}.cpp)
endforeach()
foreach(name alerts awake desktop_glass starting)
  list(APPEND system_sources src/${system}/${name}.cpp)
endforeach()
set_source_files_properties(qml/${system}/DropWindow.qml PROPERTIES QT_RESOURCE_ALIAS qml/DropWindow.qml)

# Everything but main(), so the tests use the same window.
qt_add_library(terminal STATIC)
qt_add_qml_module(terminal
  URI Seaglass
  SOURCES
    src/alerts.h src/alerts.cpp
    src/arguments.h src/arguments.cpp
    src/awake.h src/awake.cpp
    src/call_count.h src/call_count.cpp
    src/call_lines.h src/call_lines.cpp
    src/calls.h src/calls.cpp
    src/changes_model.h src/changes_model.cpp
    src/account_limits.h src/account_limits.cpp
    src/earlier.h
    src/talk.h
    src/borders.h src/borders.cpp
    src/colours.h src/colours.cpp
    src/contrast.h src/contrast.cpp
    src/desktop_glass.h
    src/glass_window.h src/glass_window.cpp
    src/starting.h
    src/interface.h src/interface.cpp
    src/keyboard.h src/keyboard.cpp
    src/library.h src/library.cpp
    src/helper.h src/helper.cpp
    src/spoken.h src/spoken.cpp
    src/opening.h src/opening.cpp
    src/outline.h src/outline.cpp
    src/page.h src/page.cpp
    src/passage.h src/passage.cpp
    src/pictures.h src/pictures.cpp
    src/reading.h src/reading.cpp
    src/reasons.h src/reasons.cpp
    src/rows_model.h src/rows_model.cpp
    src/row_layout.h src/row_layout.cpp
    src/row_painter.h src/row_painter.cpp
    src/schemes.h src/schemes.cpp
    src/terminal_view.h src/terminal_view.cpp
    src/underlines.h src/underlines.cpp
    src/tally.h src/tally.cpp
    src/updates.h src/updates.cpp
    src/recent.h src/recent.cpp
    src/microphone.h src/microphone.cpp
    src/voice.h src/voice.cpp
    src/window_keys.h src/window_keys.cpp
    src/command_line.h src/command_line.cpp
    src/words.h
    src/workspace.h src/workspace.cpp
    src/given_pictures.h src/given_pictures.cpp
    src/writing.h src/writing.cpp
    ${system_sources}
  QML_FILES
    qml/AssistantIcon.qml
    qml/Away.qml
    qml/Peek.qml
    qml/PictureTip.qml
    qml/CalledButton.qml
    qml/CallMarks.qml
    qml/CallRow.qml
    qml/CallsPanel.qml
    qml/LinkQuestion.qml
    qml/PassageView.qml
    qml/ChangesPanel.qml
    qml/Cards.qml
    qml/Choice.qml
    qml/Chooser.qml
    qml/ColourStrip.qml
    qml/Counts.qml
    qml/IconButton.qml
    qml/Hand.qml
    qml/Fade.qml
    qml/Ground.qml
    qml/KeyCap.qml
    qml/LineBetween.qml
    qml/LinkTip.qml
    qml/FoundPreview.qml
    qml/FoldSign.qml
    qml/FoldedOutput.qml
    qml/Look.qml
    qml/MessagesPanel.qml
    qml/Main.qml
    qml/NewsCard.qml
    qml/Notice.qml
    qml/Offer.qml
    qml/OwnWindow.qml
    qml/SavedCommand.qml
    qml/SavedMessages.qml
    qml/${system}/DropWindow.qml
    qml/FailedMarks.qml
    qml/FindBar.qml
    qml/Fix.qml
    qml/Guide.qml
    qml/ClaudeStart.qml
    qml/FirstQuestion.qml
    qml/CommandBox.qml
    qml/HelperBox.qml
    qml/PageMarks.qml
    qml/FirstPage.qml
    qml/Palette.qml
    qml/PlaceBar.qml
    qml/Picker.qml
    qml/Limits.qml
    qml/PopItem.qml
    qml/PopMenu.qml
    qml/Question.qml
    qml/ReadingPanel.qml
    qml/SessionPanel.qml
    qml/SettingPicture.qml
    qml/SettingsFiles.qml
    qml/SettingsPanel.qml
    qml/ShortcutsPage.qml
    qml/Sidebar.qml
    qml/SpeakBox.qml
    qml/SpeakButton.qml
    qml/Speaking.qml
    qml/Stage.qml
    qml/StateSign.qml
    qml/Stepper.qml
    qml/Switch_.qml
    qml/Toast.qml
    qml/Tip.qml
    qml/TopBar.qml
    qml/Veil.qml
    qml/WindowPicture.qml
    qml/WritingBox.qml)
target_include_directories(terminal PUBLIC src src/${system})
target_include_directories(terminal SYSTEM PRIVATE "${CMAKE_SOURCE_DIR}/third-party/miniaudio")
if(MSVC)
  set(strict /W4 /permissive- /utf-8)
else()
  set(strict -Wall -Wextra -Wpedantic -Wshadow -Wconversion)
endif()
target_compile_options(terminal PRIVATE ${strict})
target_compile_definitions(terminal PRIVATE QT_NO_CAST_FROM_ASCII QT_NO_CAST_TO_ASCII APP_VERSION="${PROJECT_VERSION}")
find_package(Threads REQUIRED)
target_link_libraries(terminal PUBLIC Qt6::Quick Qt6::Network core Threads::Threads ${CMAKE_DL_LIBS})
if(WIN32)
  target_compile_definitions(terminal PUBLIC NOMINMAX WIN32_LEAN_AND_MEAN UNICODE _WIN32_WINNT=0x0A00)
  target_link_libraries(terminal PUBLIC advapi32 dwmapi ole32 runtimeobject shell32 user32)
  file(GLOB logo CONFIGURE_DEPENDS "${CMAKE_SOURCE_DIR}/packaging/logo/*.png")
  qt_add_resources(terminal logo PREFIX /logo BASE "${CMAKE_SOURCE_DIR}/packaging/logo" FILES ${logo})
else()
  target_link_libraries(terminal PUBLIC Qt6::DBus KF6::WindowSystem)
endif()

# The words of the window in other languages.
set(tools_of_qt "${QT6_INSTALL_PREFIX}/bin" /usr/lib/qt6/bin /usr/lib64/qt6/bin)
find_program(LRELEASE lrelease HINTS ${tools_of_qt} REQUIRED)
find_program(LUPDATE lupdate HINTS ${tools_of_qt} REQUIRED)
set(arabic_words "${CMAKE_CURRENT_BINARY_DIR}/terminal_ar.qm")
add_custom_command(OUTPUT "${arabic_words}"
  COMMAND "${LRELEASE}" -silent "${CMAKE_CURRENT_SOURCE_DIR}/i18n/terminal_ar.ts" -qm "${arabic_words}"
  DEPENDS i18n/terminal_ar.ts
  VERBATIM)
qt_add_resources(terminal words PREFIX /words BASE "${CMAKE_CURRENT_BINARY_DIR}" FILES "${arabic_words}")

# The marks of the AIs, made by packaging/assistants/build.py.
file(GLOB assistants CONFIGURE_DEPENDS "${CMAKE_CURRENT_SOURCE_DIR}/assistants/*.png")
qt_add_resources(terminal assistants PREFIX /assistants BASE "${CMAKE_CURRENT_SOURCE_DIR}/assistants" FILES ${assistants})

# What the program tells of itself.
set(about "${CMAKE_SOURCE_DIR}/CHANGELOG.md" "${CMAKE_SOURCE_DIR}/docs/guide.md" "${CMAKE_SOURCE_DIR}/packaging/logo/seaglass-256.png")
foreach(file ${about})
  get_filename_component(alias "${file}" NAME)
  set_source_files_properties("${file}" PROPERTIES QT_RESOURCE_ALIAS "${alias}")
endforeach()
qt_add_resources(terminal about PREFIX /about FILES ${about})

# The plugin of our own module is named here, so Qt need not search for others.
function(add_window_program name)
  qt_add_executable(${name} ${ARGN})
  set_target_properties(${name} PROPERTIES QT_QML_MODULE_NO_IMPORT_SCAN TRUE)
  target_compile_options(${name} PRIVATE ${strict})
  target_link_libraries(${name} PRIVATE terminal terminalplugin terminalplugin_init)
endfunction()

add_window_program(seaglass src/main.cpp)
if(WIN32)
  # Its picture, and no black console beside the window.
  set(resource "${CMAKE_SOURCE_DIR}/packaging/windows/seaglass.rc")
  target_sources(seaglass PRIVATE "${resource}")
  set_source_files_properties("${resource}" PROPERTIES COMPILE_DEFINITIONS
    "SEAGLASS_VERSION=\"${PROJECT_VERSION}\";SEAGLASS_NUMBERS=${PROJECT_VERSION_MAJOR},${PROJECT_VERSION_MINOR},${PROJECT_VERSION_PATCH},0")
  set_target_properties(seaglass PROPERTIES WIN32_EXECUTABLE ON)
  # The tests of the window speak to the desktop of Linux. This one is its own.
  add_window_program(seaglass-check tests/windows/check.cpp tests/desk.h)
  target_include_directories(seaglass-check PRIVATE tests)
  target_compile_definitions(seaglass-check PRIVATE APP_VERSION="${PROJECT_VERSION}")
  target_link_libraries(seaglass-check PRIVATE Qt6::Test)
  add_executable(claude tests/windows/claude.cpp)
  target_compile_options(claude PRIVATE ${strict})
  target_link_options(claude PRIVATE $<$<BOOL:${MINGW}>:-municode>)
  return()
endif()
set_target_properties(seaglass PROPERTIES INSTALL_RPATH "")
install(TARGETS seaglass RUNTIME DESTINATION "${CMAKE_INSTALL_BINDIR}")
install(PROGRAMS "${keeper}" DESTINATION "${CMAKE_INSTALL_LIBEXECDIR}")
# CMake strips only what it built itself.
install(CODE "
  if(CMAKE_INSTALL_DO_STRIP)
    execute_process(COMMAND \"${CMAKE_STRIP}\" \"\$ENV{DESTDIR}\${CMAKE_INSTALL_PREFIX}/${CMAKE_INSTALL_LIBEXECDIR}/seaglass-keeper\"
      COMMAND_ERROR_IS_FATAL ANY)
  endif()")
install(FILES ${voice_files} DESTINATION "${CMAKE_INSTALL_DATADIR}/seaglass/voice")
install(FILES "${CMAKE_SOURCE_DIR}/packaging/seaglass.desktop" DESTINATION "${CMAKE_INSTALL_DATADIR}/applications")
install(FILES "${CMAKE_SOURCE_DIR}/packaging/logo/seaglass.svg"
  DESTINATION "${CMAKE_INSTALL_DATADIR}/icons/hicolor/scalable/apps")
# Up to 24 a plainer drawing, for want of room. The larger ones are needed as well:
# KDE stretches the nearest picture before it takes the drawing.
foreach(size 16 22 24 32 48 64 72 96 128 192 256 512)
  install(FILES "${CMAKE_SOURCE_DIR}/packaging/logo/seaglass-${size}.png" RENAME seaglass.png
    DESTINATION "${CMAKE_INSTALL_DATADIR}/icons/hicolor/${size}x${size}/apps")
endforeach()
install(FILES "${CMAKE_SOURCE_DIR}/packaging/io.github.kutaibashi.Seaglass.metainfo.xml"
  DESTINATION "${CMAKE_INSTALL_DATADIR}/metainfo")

add_window_program(figures tests/figures.cpp tests/desk.h tests/measure.h)
target_link_libraries(figures PRIVATE Qt6::Test)

# Eight hours with six sessions, for tools/long-test.sh. With LONG_TEST_LEAK it
# must fail.
add_window_program(long tests/long.cpp tests/desk.h tests/measure.h)
target_link_libraries(long PRIVATE Qt6::Test)
option(LONG_TEST_LEAK "Let the long test lose memory, to see that it notices" OFF)
if(LONG_TEST_LEAK)
  target_compile_definitions(long PRIVATE LONG_TEST_LEAK)
endif()

# The app in the middle of a day, for tools/hidden-screen.sh -p.
add_window_program(scene tests/scene.cpp tests/desk.h)
target_link_libraries(scene PRIVATE Qt6::Test)
target_compile_definitions(scene PRIVATE APP_VERSION="${PROJECT_VERSION}" SPEECH="${CMAKE_SOURCE_DIR}/tests/speech")
# The same on the first day of somebody new.
add_window_program(beginner tests/beginner.cpp tests/desk.h)
target_link_libraries(beginner PRIVATE Qt6::Test)
target_compile_definitions(beginner PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")

# Behind the app when tools/hidden-screen.sh photographs it.
qt_add_executable(backdrop tests/backdrop.cpp)
target_link_libraries(backdrop PRIVATE Qt6::Gui)

# The folder that is the home of the tests.
file(MAKE_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}/home")

function(add_window_test name)
  add_window_program(${name} tests/${name}.cpp tests/desk.h)
  target_link_libraries(${name} PRIVATE Qt6::Test)
  # On a bus of their own, so that nothing reaches the real desktop.
  add_test(NAME ${name} COMMAND dbus-run-session --config-file=${CMAKE_CURRENT_SOURCE_DIR}/tests/bus.conf
           -- $<TARGET_FILE:${name}>)
  set_tests_properties(${name} PROPERTIES ENVIRONMENT 
    "QT_QPA_PLATFORM=offscreen;SEAGLASS_TEST_BUS=1;SEAGLASS_TEST_UPDATES=;HOME=${CMAKE_CURRENT_BINARY_DIR}/home;XDG_DATA_HOME=${CMAKE_CURRENT_BINARY_DIR}/home/data;XDG_CONFIG_HOME=${CMAKE_CURRENT_BINARY_DIR}/home/config"
    TIMEOUT 60)
endfunction()

add_window_test(tst_session)
add_window_test(tst_contrast)
add_window_test(tst_row_layout)
add_window_test(tst_keyboard)
add_window_test(tst_mouse)
add_window_test(tst_pictures)
add_window_test(tst_notice)
add_window_test(tst_window)
add_window_test(tst_workspace)
add_window_test(tst_stage)
add_window_test(tst_alerts)
add_window_test(tst_answers)
add_window_test(tst_tray)
add_window_test(tst_own_window)
add_window_test(tst_drop_down)
add_window_test(tst_awake)
target_compile_definitions(tst_awake PRIVATE STAND_IN_CHAT="${CMAKE_SOURCE_DIR}/crates/bridge/tests/chat.sh")
add_window_test(tst_limits)
target_compile_definitions(tst_limits PRIVATE STAND_IN_CHAT="${CMAKE_SOURCE_DIR}/crates/bridge/tests/chat.sh")
add_window_test(tst_changes)
add_window_test(tst_calls)
add_window_test(tst_chats)
target_compile_definitions(tst_chats PRIVATE STAND_IN_CHAT="${CMAKE_SOURCE_DIR}/crates/bridge/tests/chat.sh"
                                             STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
add_window_test(tst_restore)
add_window_test(tst_rows)
target_compile_definitions(tst_rows PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
add_window_test(tst_palette)
add_window_test(tst_find)
add_window_test(tst_extras)
add_window_test(tst_command_box)
add_window_test(tst_helper)
add_window_test(tst_spoken)
add_window_test(tst_voice)
target_compile_definitions(tst_voice PRIVATE SPEECH="${CMAKE_SOURCE_DIR}/tests/speech"
                                             STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
add_window_test(tst_writing)
add_window_test(tst_reading)
add_window_test(tst_language)
add_window_test(tst_settings)
add_window_test(tst_beginners)
target_compile_definitions(tst_beginners PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
add_window_test(tst_many)
target_compile_definitions(tst_many PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
add_window_test(tst_everyday)
add_window_test(tst_updates)
target_compile_definitions(tst_updates PRIVATE APP_VERSION="${PROJECT_VERSION}" STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
add_window_test(tst_lasting)
add_dependencies(tst_lasting seaglass)
target_compile_definitions(tst_lasting PRIVATE APP="$<TARGET_FILE:seaglass>" KEEPER="${keeper}"
  STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
add_window_test(tst_inside)
add_dependencies(tst_inside seaglass)
target_compile_definitions(tst_inside PRIVATE APP="$<TARGET_FILE:seaglass>"
  STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
add_window_test(tst_arguments)
add_dependencies(tst_arguments seaglass)
target_compile_definitions(tst_arguments PRIVATE APP="$<TARGET_FILE:seaglass>" APP_VERSION="${PROJECT_VERSION}")
target_compile_definitions(tst_awake PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
target_compile_definitions(tst_answers PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
target_compile_definitions(tst_changes PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
target_compile_definitions(tst_calls PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh"
  STAND_IN_CODEX="${CMAKE_SOURCE_DIR}/crates/bridge/tests/codex.sh")
target_compile_definitions(tst_limits PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
target_compile_definitions(tst_everyday PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
target_compile_definitions(tst_settings PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
target_compile_definitions(tst_language PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude-box.sh")
target_compile_definitions(tst_reading PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
target_compile_definitions(tst_writing PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude-box.sh")
target_compile_definitions(tst_restore PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
target_compile_definitions(tst_find PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
target_compile_definitions(tst_command_box PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
target_sources(tst_helper PRIVATE tests/model.h)
target_sources(tst_alerts PRIVATE tests/portal.h)
target_sources(tst_updates PRIVATE tests/portal.h)
target_compile_definitions(tst_spoken PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
target_compile_definitions(tst_helper PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
target_compile_definitions(tst_extras PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
target_compile_definitions(tst_drop_down PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
target_compile_definitions(tst_own_window PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
target_compile_definitions(tst_alerts PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
target_compile_definitions(tst_palette PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
target_compile_definitions(tst_notice PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")

# A day in the window, for tools/tour.sh.
add_window_program(tour tests/tour.cpp tests/desk.h tests/bash.h tests/lasting.h tests/model.h)
target_link_libraries(tour PRIVATE Qt6::Test)
target_compile_definitions(tour PRIVATE KEEPER="${keeper}" STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude-box.sh")

# The window with the real Claude Code. tools/check-claude.sh runs it.
add_window_program(real_claude tests/real_claude.cpp tests/desk.h)
target_link_libraries(real_claude PRIVATE Qt6::Test)
add_window_program(real_chats tests/real_chats.cpp tests/desk.h)
target_link_libraries(real_chats PRIVATE Qt6::Test)
add_window_program(real_pictures tests/real_pictures.cpp tests/desk.h)
target_link_libraries(real_pictures PRIVATE Qt6::Test)

# Every word the window says has its Arabic.
add_test(NAME words COMMAND sh "${CMAKE_CURRENT_SOURCE_DIR}/tests/words.sh" "${LUPDATE}")
