cmake_minimum_required(VERSION 3.22)
project(galaxy2_vr LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)

# ---------------------------------------------------------------------------
# Options
# ---------------------------------------------------------------------------
option(GALAXYVR_BUILD_XR "Build the OpenXR shell into libgalaxyvr.so" ON)
option(GQ_GLSL_STUB_SPVTOOLS "Build libgq_glsl.so without a SPIRV-Tools dependency" ON)
if(CMAKE_SYSROOT)
  set(_DEFAULT_GLSLANG_DIR "${CMAKE_SYSROOT}/usr/lib")
else()
  set(_DEFAULT_GLSLANG_DIR "/usr/lib")
endif()
set(GQ_GLSLANG_LIB_DIR "${_DEFAULT_GLSLANG_DIR}" CACHE PATH "Directory with the static glslang libraries")
set(OPENXR_LOADER "" CACHE FILEPATH "Path to libopenxr_loader.so (auto-detected on desktop if empty)")
# As GalaxyFrame's GQ_OPENXR_SONAME: the Khronos loader built for the Frame, shipped beside the library.
set(OPENXR_SONAME "" CACHE STRING "Soname of the OpenXR loader to ship (empty: one without a soname, found by file name)")

if(WIN32)
  # vr/windows/build.sh gives the loader. The libraries need nothing beside them but it.
  set(CMAKE_SHARED_LIBRARY_PREFIX "")
  set(CMAKE_FIND_LIBRARY_PREFIXES "lib" "")
  add_compile_definitions(GQ_NO_GLES=1)
  add_link_options(-static -static-libgcc -static-libstdc++)
elseif(GALAXYVR_BUILD_XR AND NOT OPENXR_LOADER)
  foreach(_cand
    "$ENV{HOME}/.local/share/Steam/steamapps/common/SteamVR/bin/linux64/libopenxr_loader.so"
    "/opt/steamvr/bin/linuxarm64/libopenxr_loader.so"
    "/usr/lib/libopenxr_loader.so"
  )
    if(EXISTS "${_cand}")
      set(OPENXR_LOADER "${_cand}" CACHE FILEPATH "Path to libopenxr_loader.so" FORCE)
      break()
    endif()
  endforeach()
endif()

# ---------------------------------------------------------------------------
# libgq_glsl.so (GLSL -> SPIR-V via static glslang, dlopen'd by vk_spirv.cpp)
# ---------------------------------------------------------------------------
set(GQ_GLSLANG_LIBS glslang-default-resource-limits glslang MachineIndependent GenericCodeGen OSDependent SPIRV)
set(GQ_GLSLANG_ARCHIVES)
set(GQ_GLSLANG_FOUND TRUE)
foreach(_lib ${GQ_GLSLANG_LIBS})
  set(_a "${GQ_GLSLANG_LIB_DIR}/lib${_lib}.a")
  if(EXISTS "${_a}")
    list(APPEND GQ_GLSLANG_ARCHIVES "${_a}")
  elseif(_lib STREQUAL "MachineIndependent" OR _lib STREQUAL "GenericCodeGen" OR _lib STREQUAL "OSDependent")
    # Newer glslang (16+) folds MachineIndependent / GenericCodeGen / OSDependent into libglslang.a.
  else()
    set(GQ_GLSLANG_FOUND FALSE)
    message(STATUS "Missing glslang archive: ${_a}")
  endif()
endforeach()

if(GQ_GLSLANG_FOUND)
  add_library(gq_glsl SHARED tools/glsl/gq_glsl.c)
  set_target_properties(gq_glsl PROPERTIES
    C_VISIBILITY_PRESET hidden
    CXX_VISIBILITY_PRESET hidden
    LINKER_LANGUAGE CXX
  )
  target_include_directories(gq_glsl PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/tools/glsl)
  if(GQ_GLSL_STUB_SPVTOOLS)
    target_sources(gq_glsl PRIVATE tools/glsl/gq_glsl_nospvtools.cpp)
    set_source_files_properties(tools/glsl/gq_glsl_nospvtools.cpp PROPERTIES COMPILE_OPTIONS "-fvisibility=hidden")
  endif()
  target_link_libraries(gq_glsl PRIVATE -Wl,--start-group ${GQ_GLSLANG_ARCHIVES} -Wl,--end-group pthread)
  if(NOT GQ_GLSL_STUB_SPVTOOLS)
    target_link_libraries(gq_glsl PRIVATE SPIRV-Tools-opt SPIRV-Tools)
  endif()
  target_link_options(gq_glsl PRIVATE -Wl,--exclude-libs,ALL -Wl,--no-undefined)
  if(WIN32)
    target_compile_definitions(gq_glsl PRIVATE "EXPORT=__declspec(dllexport)")
  endif()
else()
  message(WARNING "Static glslang libraries not found in ${GQ_GLSLANG_LIB_DIR}; libgq_glsl.so will not be built.")
endif()

# ---------------------------------------------------------------------------
# libgalaxyvr.so (GalaxyFrame GX recorder + Vulkan/GLES renderers + XR shell)
# ---------------------------------------------------------------------------
file(GLOB GX_SRCS CONFIGURE_DEPENDS "${CMAKE_CURRENT_SOURCE_DIR}/gx/*.cpp")
file(GLOB XR_SRCS CONFIGURE_DEPENDS "${CMAKE_CURRENT_SOURCE_DIR}/xr/*.cpp")

file(GLOB PORT_SRCS CONFIGURE_DEPENDS "${CMAKE_CURRENT_SOURCE_DIR}/port/*.cpp")

if(WIN32)
  # Vulkan alone (port/no_gles.cpp), and Linux's scheduling left out.
  list(FILTER GX_SRCS EXCLUDE REGEX "/gl_renderer\\.cpp$")
  list(FILTER XR_SRCS EXCLUDE REGEX "/(xr_gfx_gl|vr_draw_gl)\\.cpp$")
  list(FILTER PORT_SRCS EXCLUDE REGEX "/thread_prio\\.cpp$")
endif()

set(GALAXYVR_SRCS ${GX_SRCS} ${PORT_SRCS} src/shim.cpp)
if(GALAXYVR_BUILD_XR)
  list(APPEND GALAXYVR_SRCS ${XR_SRCS})
else()
  list(APPEND GALAXYVR_SRCS xr/vr_rig.cpp)
endif()

add_library(galaxyvr SHARED ${GALAXYVR_SRCS})
target_include_directories(galaxyvr
  PUBLIC
    ${CMAKE_CURRENT_SOURCE_DIR}/include
  PRIVATE
    ${CMAKE_CURRENT_SOURCE_DIR}
    ${CMAKE_CURRENT_SOURCE_DIR}/gx
    ${CMAKE_CURRENT_SOURCE_DIR}/xr
    ${CMAKE_CURRENT_SOURCE_DIR}/tools/glsl
    ${CMAKE_CURRENT_SOURCE_DIR}/third_party/openxr/include
)
target_compile_definitions(galaxyvr PRIVATE
  TARGET_PC=1
  PORT_PLATFORM_CODE=1
  GQ_VULKAN=1
  NDEBUG=1
  $<$<BOOL:${GALAXYVR_BUILD_XR}>:GALAXYVR_WITH_XR=1>
)
target_compile_options(galaxyvr PRIVATE
  -fno-exceptions
  -fno-rtti
  -fno-strict-aliasing
  -include ${CMAKE_CURRENT_SOURCE_DIR}/include/port/vr_compat.h
  -Wno-deprecated-declarations
  -Wno-unused-function
  -Wno-unused-variable
  -Wno-switch
)
set_target_properties(galaxyvr PROPERTIES
  BUILD_RPATH "\$ORIGIN"
  INSTALL_RPATH "\$ORIGIN"
)
target_link_options(galaxyvr PRIVATE -Wl,--no-undefined)
if(WIN32)
  # Before any other header: files by UTF-8 names (port/platform.h).
  target_compile_options(galaxyvr PRIVATE "SHELL:-include ${CMAKE_CURRENT_SOURCE_DIR}/include/port/platform.h")
  target_link_options(galaxyvr PRIVATE -Wl,--export-all-symbols)
  target_link_libraries(galaxyvr PRIVATE psapi)
else()
  target_link_libraries(galaxyvr PRIVATE EGL GLESv2 pthread dl m)
endif()

if(GALAXYVR_BUILD_XR)
  if(NOT OPENXR_LOADER OR NOT EXISTS "${OPENXR_LOADER}")
    message(FATAL_ERROR "OPENXR_LOADER not found (set -DOPENXR_LOADER=... or -DGALAXYVR_BUILD_XR=OFF)")
  endif()
  add_library(openxr_loader SHARED IMPORTED)
  set_target_properties(openxr_loader PROPERTIES
    IMPORTED_LOCATION "${OPENXR_LOADER}"
    IMPORTED_IMPLIB "${OPENXR_LOADER}"  # Windows: the linker reads the DLL itself
  )
  if(WIN32)
  elseif(OPENXR_SONAME)
    set_target_properties(openxr_loader PROPERTIES IMPORTED_SONAME "${OPENXR_SONAME}")
    # Only $ORIGIN: not the folder of the loader on the machine that built it.
    set_target_properties(galaxyvr PROPERTIES BUILD_WITH_INSTALL_RPATH ON)
  else()
    set_target_properties(openxr_loader PROPERTIES IMPORTED_NO_SONAME ON)
  endif()
  target_link_libraries(galaxyvr PRIVATE openxr_loader)
endif()

if(TARGET gq_glsl)
  add_dependencies(galaxyvr gq_glsl)
endif()

# ---------------------------------------------------------------------------
# Gate 2 / Gate 3 standalone .dff replay & timing tool (built when present)
# ---------------------------------------------------------------------------
if(EXISTS "${CMAKE_CURRENT_SOURCE_DIR}/tools/dff_render.cpp")
  add_executable(dff_render tools/dff_render.cpp)
  target_include_directories(dff_render PRIVATE
    ${CMAKE_CURRENT_SOURCE_DIR}/include
    ${CMAKE_CURRENT_SOURCE_DIR}/gx
  )
  target_compile_definitions(dff_render PRIVATE GQ_VULKAN=1 NDEBUG=1)
  target_compile_options(dff_render PRIVATE -fno-exceptions -fno-rtti)
  set_target_properties(dff_render PROPERTIES BUILD_RPATH "\$ORIGIN")
  if(WIN32)
    target_link_libraries(dff_render PRIVATE galaxyvr)
  else()
    target_link_libraries(dff_render PRIVATE galaxyvr pthread dl m)
  endif()
endif()
