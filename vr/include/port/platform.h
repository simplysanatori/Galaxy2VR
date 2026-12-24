// What the sources need from the system beyond standard C++: Linux and Windows
// in one place (vr/port/platform.cpp).  Not from GalaxyFrame.
//
// Paths are UTF-8 with '/' on both.  On Windows this header is included first
// in every source (CMakeLists.txt), and the C names for files (fopen, rename,
// unlink, mkdir, stat, truncate) are then ones that take such paths: Windows'
// own take the system's code page, and rename() does not replace a file there.  So the copied sources can use them as they do on Linux.
#pragma once

#include <stddef.h>
#include <stdint.h>
#include <stdio.h>

#include <string>
#include <vector>

namespace plat {

// Libraries.  openLibrary sets `error` when it returns null.
void* openLibrary(const char* path, std::string* error);
void* symbol(void* library, const char* name);
void closeLibrary(void* library);
std::string libraryFile(const char* name);        // "gq_glsl": libgq_glsl.so, gq_glsl.dll
std::string libraryPathOf(const void* address);   // the library the address is in, empty if none
std::vector<std::string> mappedFiles();           // the libraries (Linux: any file) in the process, by path
std::vector<std::string> subfolders(const char* folder);  // their names, or what may be one, without hidden ones
extern const char* const kVulkanLibraries[2];     // the Vulkan loader's names, in the order to try

FILE* openMemory(const void* data, size_t size);  // to read as a file

// Memory.
void* reservePages(size_t size);                  // address space alone; null when there is none
bool commitPages(void* at, size_t size);          // ... and memory in a part of it, zeroed
void* mapPages(size_t size, bool populate);       // zeroed memory; null when there is none
void populatePages(void* start, size_t size);     // backs whole pages now, not at their first use
void* alignedAlloc(size_t size, size_t align);    // align: a power of two, a pointer's size at least
void alignedFree(void* p);

// The process.
void onQuitRequest(void (*ask)());                // SIGTERM, SIGINT; Ctrl+C, the console closed, the end of the login
[[noreturn]] void endProcess(int code);           // at once: no destructors, nothing waited for
std::string temporaryFolder();

}  // namespace plat

#ifdef _WIN32

// First, so that none of these names is met again once it is a macro.
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <time.h>
#include <unistd.h>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <ctime>

namespace plat {
FILE* openFile(const char* path, const char* mode);
int renameFile(const char* from, const char* to);  // replaces `to`, as POSIX has it
int removeFile(const char* path);
int makeFolder(const char* path);
int statFile(const char* path, struct ::stat* out);
int truncateFile(const char* path, int64_t size);
int setVariable(const char* name, const char* value);
}  // namespace plat

#undef stat
#define fopen(path, mode) ::plat::openFile(path, mode)
#define rename(from, to) ::plat::renameFile(from, to)
#define unlink(path) ::plat::removeFile(path)
#define mkdir(path, mode) ::plat::makeFolder(path)
#define stat(path, out) ::plat::statFile(path, out)
#define truncate(path, size) ::plat::truncateFile(path, size)
#define setenv(name, value, overwrite) ::plat::setVariable(name, value)

#endif
