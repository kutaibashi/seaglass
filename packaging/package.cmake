# The package that installs the terminal:
#
#   cmake --build build --target package
#
# On Ubuntu that is build/seaglass_VERSION_amd64.deb, and tools/check-package.sh
# says whether it is good. On Fedora it is build/seaglass-VERSION-1.fcNN.x86_64.rpm,
# and tools/check-rpm.sh does. On Arch, packaging/arch/PKGBUILD makes it.

# The licences of everything inside. Asked for anew each time, as the core is.
find_package(Python3 REQUIRED COMPONENTS Interpreter)
set(notices "${CMAKE_BINARY_DIR}/copyright")
add_custom_target(notices ALL
  COMMAND "${Python3_EXECUTABLE}" -I "${CMAKE_SOURCE_DIR}/tools/notices.py" "${notices}" "${notices}-names"
  BYPRODUCTS "${notices}" "${notices}-names"
  COMMENT "Collecting the licences"
  VERBATIM)
add_dependencies(notices core-build)

# Each system makes its own kind.
find_program(DPKG dpkg-deb)
find_program(RPMBUILD rpmbuild)
if(RPMBUILD AND NOT DPKG)
  set(CPACK_GENERATOR RPM)
  # Fedora leaves out documentation if asked to, but never this folder.
  set(licences "${CMAKE_INSTALL_DATADIR}/licenses/seaglass")
elseif(DPKG)
  set(CPACK_GENERATOR DEB)
  set(licences "${CMAKE_INSTALL_DATADIR}/doc/seaglass")
else()
  # Only installed from here.
  set(CPACK_GENERATOR TGZ)
  set(licences "${CMAKE_INSTALL_DATADIR}/licenses/seaglass")
endif()
install(FILES "${notices}" DESTINATION "${licences}")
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
# Without the second, the window that drops down is a window like others, and
# without the third nobody hears the microphone. It is looked for only then.
set(CPACK_DEBIAN_PACKAGE_RECOMMENDS "fonts-noto-core, qml6-module-org-kde-layershell, libpulse0")

# Fedora. The libraries are found by themselves here, too.
set(CPACK_RPM_FILE_NAME RPM-DEFAULT)
set(CPACK_RPM_PACKAGE_RELEASE 1)
set(CPACK_RPM_PACKAGE_RELEASE_DIST ON)
set(CPACK_RPM_PACKAGE_URL "${CPACK_DEBIAN_PACKAGE_HOMEPAGE}")
set(CPACK_RPM_PACKAGE_LICENSE "LicenseRef-Apache-2.0-with-Commons-Clause")
set(CPACK_RPM_PACKAGE_GROUP "Applications/System")
string(JOIN ", " CPACK_RPM_PACKAGE_REQUIRES
  bash
  hicolor-icon-theme
  ibm-plex-mono-fonts
  ibm-plex-sans-fonts
  ibm-plex-sans-arabic-fonts
  qt6-qtdeclarative
  qt6-qtwayland)
set(CPACK_RPM_SPEC_MORE_DEFINE "Recommends: google-noto-naskh-arabic-fonts, layer-shell-qt, pulseaudio-libs")
# These folders belong to the system.
set(CPACK_RPM_EXCLUDE_FROM_AUTO_FILELIST_ADDITION
  /usr/libexec /usr/share/applications /usr/share/metainfo /usr/share/licenses /usr/share/icons /usr/share/icons/hicolor
  /usr/share/icons/hicolor/scalable /usr/share/icons/hicolor/scalable/apps)
foreach(size 16 22 24 32 48 64 72 96 128 192 256 512)
  list(APPEND CPACK_RPM_EXCLUDE_FROM_AUTO_FILELIST_ADDITION
    "/usr/share/icons/hicolor/${size}x${size}" "/usr/share/icons/hicolor/${size}x${size}/apps")
endforeach()
include(CPack)
