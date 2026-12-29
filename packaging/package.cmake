# The package that installs the terminal:
#
#   cmake --build build --target package     build/seaglass_VERSION_amd64.deb
#   sh tools/check-package.sh                says whether it is good

# The licences of everything inside. Asked for anew each time, as the core is.
find_package(Python3 REQUIRED COMPONENTS Interpreter)
set(notices "${CMAKE_BINARY_DIR}/copyright")
add_custom_target(notices ALL
  COMMAND "${Python3_EXECUTABLE}" -I "${CMAKE_SOURCE_DIR}/tools/notices.py" "${notices}" "${notices}-names"
  BYPRODUCTS "${notices}" "${notices}-names"
  COMMENT "Collecting the licences"
  VERBATIM)
add_dependencies(notices core-build)
install(FILES "${notices}" DESTINATION "${CMAKE_INSTALL_DATADIR}/doc/seaglass")

set(CPACK_GENERATOR DEB)
set(CPACK_DEBIAN_PACKAGE_HOMEPAGE "https://github.com/kutaibashi/seaglass")
set(CPACK_PACKAGING_INSTALL_PREFIX /usr)
set(CPACK_STRIP_FILES ON)
set(CPACK_INSTALL_DEFAULT_DIRECTORY_PERMISSIONS
  OWNER_READ OWNER_WRITE OWNER_EXECUTE GROUP_READ GROUP_EXECUTE WORLD_READ WORLD_EXECUTE)
set(CPACK_PACKAGE_CONTACT "kutaibashi <kutaibashi@users.noreply.github.com>")
set(CPACK_PACKAGE_DESCRIPTION_SUMMARY "terminal that shows Arabic as it is read")
set(CPACK_PACKAGE_DESCRIPTION "Letters are joined, Arabic sentences begin on the right, and commands and code
stay on the left. Many sessions stand in projects, and the state of each is
always in sight. It is made to be a good home for Claude Code.")
set(CPACK_DEBIAN_FILE_NAME DEB-DEFAULT)
set(CPACK_DEBIAN_PACKAGE_SECTION x11)
set(CPACK_DEBIAN_PACKAGE_CONTROL_STRICT_PERMISSION ON)
# Libraries that the program names are found by themselves. What it only asks
# for while it runs has to be said.
set(CPACK_DEBIAN_PACKAGE_SHLIBDEPS ON)
string(JOIN ", " CPACK_DEBIAN_PACKAGE_DEPENDS
  fonts-ibm-plex
  qml6-module-qtquick
  qml6-module-qtquick-window
  qml6-module-qtquick-layouts
  qml6-module-qtquick-shapes
  qml6-module-qtquick-templates
  qml6-module-qtquick-dialogs
  qt6-wayland)
# What it was called before. The one replaces the other.
set(CPACK_DEBIAN_PACKAGE_CONFLICTS arabic-terminal)
set(CPACK_DEBIAN_PACKAGE_REPLACES arabic-terminal)
# Without the second, the window that drops down is a window like others.
set(CPACK_DEBIAN_PACKAGE_RECOMMENDS "fonts-noto-core, qml6-module-org-kde-layershell")
include(CPack)
