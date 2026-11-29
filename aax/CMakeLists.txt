# Wraps the CLAP build of the loudness meter as an AAX plugin for Pro Tools, using clap-wrapper.
# Run through build.sh (macOS) or build.ps1 (Windows), which pass the AAX SDK, the CLAP's path,
# the bundle name and the version.
#
# On macOS the CLAP is embedded in the .aaxplugin, so it works on its own. On Windows
# clap-wrapper can't embed it: the .aaxplugin loads <name>.clap from the CLAP folders
# (Common Files\CLAP first), so the CLAP must be installed too.
#
# The result is unsigned and only loads in Pro Tools Developer. sign.sh or sign.ps1 signs it with
# PACE's wraptool for the retail Pro Tools.
cmake_minimum_required(VERSION 3.21)
project(open-loudness-meter-aax LANGUAGES C CXX)
if (APPLE)
    enable_language(OBJC OBJCXX)
endif()

set(AAX_SDK_ROOT "" CACHE PATH "The AAX SDK from Avid: the folder holding Interfaces/AAX.h")
set(PLUGIN_CLAP "" CACHE FILEPATH "macOS only: the universal .clap bundle to embed")
set(PLUGIN_NAME "" CACHE STRING "The bundle name, as bundler.toml gives it")
set(PLUGIN_VERSION "" CACHE STRING "The plugin's version")

# Without AAX_SDK_ROOT, clap-wrapper would download an AAX SDK from a third-party GitHub mirror.
# Only build against the SDK downloaded from Avid.
if (NOT EXISTS "${AAX_SDK_ROOT}/Interfaces/AAX.h")
    message(FATAL_ERROR "Set AAX_SDK_ROOT to the AAX SDK from Avid (the folder holding Interfaces/AAX.h)")
endif()
if (PLUGIN_NAME STREQUAL "" OR PLUGIN_VERSION STREQUAL "")
    message(FATAL_ERROR "Set PLUGIN_NAME and PLUGIN_VERSION, or run aax/build.sh or aax/build.ps1")
endif()
if (APPLE AND NOT EXISTS "${PLUGIN_CLAP}")
    message(FATAL_ERROR "Set PLUGIN_CLAP to the universal .clap bundle, or run aax/build.sh")
endif()
if (WIN32 AND NOT MSVC)
    message(FATAL_ERROR "clap-wrapper only builds AAX with MSVC on Windows. Run aax/build.ps1")
endif()

# The same standard as the Audio Unit build.
set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)

# clap-wrapper downloads the CLAP SDK itself. The AAX SDK comes from AAX_SDK_ROOT, checked above.
set(CLAP_WRAPPER_DOWNLOAD_DEPENDENCIES ON CACHE BOOL "" FORCE)

include(FetchContent)
FetchContent_Declare(clap-wrapper
    GIT_REPOSITORY https://github.com/free-audio/clap-wrapper.git
    GIT_TAG c3a2531a5e66572b4246fc64271e2103d0de37bb # v0.18.0, as for the Audio Unit
)
FetchContent_MakeAvailable(clap-wrapper)

# clap-wrapper derives the AAX identity from the CLAP: the manufacturer ID from the CLAP vendor
# ("hamelatoire"), the product ID from CLAP_ID ("com.hamelatoire.loudness") and one plugin ID per
# channel layout from CLAP_ID and the layout's name. Pro Tools saves those IDs in sessions, so
# the vendor and CLAP_ID must never change.
add_library(loudness_aax MODULE)
if (APPLE)
    target_add_aax_wrapper(
        TARGET loudness_aax
        OUTPUT_NAME "${PLUGIN_NAME}"
        BUNDLE_IDENTIFIER "com.hamelatoire.loudness.aax"
        BUNDLE_VERSION "${PLUGIN_VERSION}"
        MACOS_EMBEDDED_CLAP_LOCATION "${PLUGIN_CLAP}"
    )
else()
    target_add_aax_wrapper(
        TARGET loudness_aax
        OUTPUT_NAME "${PLUGIN_NAME}"
        BUNDLE_IDENTIFIER "com.hamelatoire.loudness.aax"
        BUNDLE_VERSION "${PLUGIN_VERSION}"
    )
endif()
