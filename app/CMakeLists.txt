set_source_files_properties(qml/Look.qml PROPERTIES QT_QML_SINGLETON_TYPE TRUE)

# Everything but main(), so the tests use the same window.
qt_add_library(terminal STATIC)
qt_add_qml_module(terminal
  URI Seaglass
  SOURCES
    src/alerts.h src/alerts.cpp
    src/tray.h src/tray.cpp
    src/global_key.h src/global_key.cpp
    src/arguments.h src/arguments.cpp
    src/awake.h src/awake.cpp
    src/changes_model.h src/changes_model.cpp
    src/account_limits.h src/account_limits.cpp
    src/borders.h src/borders.cpp
    src/colours.h src/colours.cpp
    src/contrast.h src/contrast.cpp
    src/folder_chooser.h src/folder_chooser.cpp
    src/glass_window.h src/glass_window.cpp
    src/interface.h src/interface.cpp
    src/keyboard.h src/keyboard.cpp
    src/library.h src/library.cpp
    src/one_window.h src/one_window.cpp
    src/inside.h src/inside.cpp
    src/wallet.h src/wallet.cpp
    src/helper.h src/helper.cpp
    src/spoken.h src/spoken.cpp
    src/opening.h src/opening.cpp
    src/outline.h src/outline.cpp
    src/page.h src/page.cpp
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
    src/window_keys.h src/window_keys.cpp
    src/command_line.h src/command_line.cpp
    src/words.h
    src/workspace.h src/workspace.cpp
    src/given_pictures.h src/given_pictures.cpp
    src/writing.h src/writing.cpp
  QML_FILES
    qml/AssistantIcon.qml
    qml/ChangesPanel.qml
    qml/Choice.qml
    qml/Chooser.qml
    qml/Counts.qml
    qml/IconButton.qml
    qml/LineBetween.qml
    qml/LinkTip.qml
    qml/FoldSign.qml
    qml/FoldedOutput.qml
    qml/Look.qml
    qml/Main.qml
    qml/Notice.qml
    qml/Offer.qml
    qml/OwnWindow.qml
    qml/SavedCommand.qml
    qml/SavedMessages.qml
    qml/DropWindow.qml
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
    qml/SettingsPanel.qml
    qml/ShortcutsPage.qml
    qml/Sidebar.qml
    qml/Stage.qml
    qml/StateSign.qml
    qml/Stepper.qml
    qml/Switch_.qml
    qml/Toast.qml
    qml/Tip.qml
    qml/TopBar.qml
    qml/Veil.qml
    qml/WritingBox.qml)
target_include_directories(terminal PUBLIC src)
target_compile_options(terminal PRIVATE -Wall -Wextra -Wpedantic -Wshadow -Wconversion)
target_compile_definitions(terminal PRIVATE QT_NO_CAST_FROM_ASCII QT_NO_CAST_TO_ASCII APP_VERSION="${PROJECT_VERSION}")
target_link_libraries(terminal PUBLIC Qt6::Quick Qt6::DBus Qt6::Network KF6::WindowSystem core)

# The words of the window in other languages.
find_program(LRELEASE lrelease HINTS /usr/lib/qt6/bin /usr/lib64/qt6/bin REQUIRED)
find_program(LUPDATE lupdate HINTS /usr/lib/qt6/bin /usr/lib64/qt6/bin REQUIRED)
set(arabic_words "${CMAKE_CURRENT_BINARY_DIR}/terminal_ar.qm")
add_custom_command(OUTPUT "${arabic_words}"
  COMMAND "${LRELEASE}" -silent "${CMAKE_CURRENT_SOURCE_DIR}/i18n/terminal_ar.ts" -qm "${arabic_words}"
  DEPENDS i18n/terminal_ar.ts
  VERBATIM)
qt_add_resources(terminal words PREFIX /words BASE "${CMAKE_CURRENT_BINARY_DIR}" FILES "${arabic_words}")

# The marks of the AIs, made by packaging/assistants/build.py.
file(GLOB assistants CONFIGURE_DEPENDS "${CMAKE_CURRENT_SOURCE_DIR}/assistants/*.png")
qt_add_resources(terminal assistants PREFIX /assistants BASE "${CMAKE_CURRENT_SOURCE_DIR}/assistants" FILES ${assistants})

# The plugin of our own module is named here, so Qt need not search for others.
function(add_window_program name)
  qt_add_executable(${name} ${ARGN})
  set_target_properties(${name} PROPERTIES QT_QML_MODULE_NO_IMPORT_SCAN TRUE)
  target_compile_options(${name} PRIVATE -Wall -Wextra -Wpedantic -Wshadow -Wconversion)
  target_link_libraries(${name} PRIVATE terminal terminalplugin terminalplugin_init)
endfunction()

add_window_program(seaglass src/main.cpp)
set_target_properties(seaglass PROPERTIES INSTALL_RPATH "")
install(TARGETS seaglass RUNTIME DESTINATION "${CMAKE_INSTALL_BINDIR}")
install(PROGRAMS "${keeper}" DESTINATION "${CMAKE_INSTALL_LIBEXECDIR}")
# CMake strips only what it built itself.
install(CODE "
  if(CMAKE_INSTALL_DO_STRIP)
    execute_process(COMMAND \"${CMAKE_STRIP}\" \"\$ENV{DESTDIR}\${CMAKE_INSTALL_PREFIX}/${CMAKE_INSTALL_LIBEXECDIR}/seaglass-keeper\"
      COMMAND_ERROR_IS_FATAL ANY)
  endif()")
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
    "QT_QPA_PLATFORM=offscreen;SEAGLASS_TEST_BUS=1;HOME=${CMAKE_CURRENT_BINARY_DIR}/home;XDG_DATA_HOME=${CMAKE_CURRENT_BINARY_DIR}/home/data;XDG_CONFIG_HOME=${CMAKE_CURRENT_BINARY_DIR}/home/config"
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
add_window_test(tst_limits)
add_window_test(tst_changes)
add_window_test(tst_restore)
add_window_test(tst_rows)
target_compile_definitions(tst_rows PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
add_window_test(tst_palette)
add_window_test(tst_find)
add_window_test(tst_extras)
add_window_test(tst_command_box)
add_window_test(tst_helper)
add_window_test(tst_spoken)
add_window_test(tst_writing)
add_window_test(tst_reading)
add_window_test(tst_language)
add_window_test(tst_settings)
add_window_test(tst_beginners)
target_compile_definitions(tst_beginners PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
add_window_test(tst_everyday)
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
target_compile_definitions(tst_spoken PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
target_compile_definitions(tst_helper PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
target_compile_definitions(tst_extras PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
target_compile_definitions(tst_drop_down PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
target_compile_definitions(tst_own_window PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
target_compile_definitions(tst_alerts PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")
target_compile_definitions(tst_palette PRIVATE STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude.sh")

# A day in the window, for tools/tour.sh.
add_window_program(tour tests/tour.cpp tests/desk.h tests/bash.h tests/lasting.h tests/model.h)
target_link_libraries(tour PRIVATE Qt6::Test)
target_compile_definitions(tour PRIVATE KEEPER="${keeper}" STAND_IN_CLAUDE="${CMAKE_SOURCE_DIR}/crates/bridge/tests/claude-box.sh")

# The window with the real Claude Code. tools/check-claude.sh runs it.
add_window_program(real_claude tests/real_claude.cpp tests/desk.h)
target_link_libraries(real_claude PRIVATE Qt6::Test)
add_window_program(real_pictures tests/real_pictures.cpp tests/desk.h)
target_link_libraries(real_pictures PRIVATE Qt6::Test)

# Every word the window says has its Arabic.
add_test(NAME words COMMAND sh "${CMAKE_CURRENT_SOURCE_DIR}/tests/words.sh" "${LUPDATE}")
