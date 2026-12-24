// See port/platform.h.  The Linux half first, then Windows'.
#include "port/platform.h"

#ifndef _WIN32

#include <dirent.h>
#include <dlfcn.h>
#include <signal.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <unistd.h>

namespace plat {

const char* const kVulkanLibraries[2] = {"libvulkan.so.1", "libvulkan.so"};

void* openLibrary(const char* path, std::string* error) {
    void* library = dlopen(path, RTLD_NOW | RTLD_LOCAL);
    if (!library && error) {
        const char* e = dlerror();
        *error = e ? e : "dlopen failed";
    }
    return library;
}
void* symbol(void* library, const char* name) { return dlsym(library, name); }
void closeLibrary(void* library) { dlclose(library); }
std::string libraryFile(const char* name) { return std::string("lib") + name + ".so"; }

std::string libraryPathOf(const void* address) {
    Dl_info info;
    return address && dladdr(address, &info) && info.dli_fname ? info.dli_fname : "";
}

std::vector<std::string> mappedFiles() {
    std::vector<std::string> files;
    FILE* f = fopen("/proc/self/maps", "r");
    if (!f) return files;
    char line[512];
    while (fgets(line, sizeof(line), f)) {
        char* path = strchr(line, '/');
        if (!path) continue;
        path[strcspn(path, "\n")] = 0;
        files.push_back(path);
    }
    fclose(f);
    return files;
}

std::vector<std::string> subfolders(const char* folder) {
    std::vector<std::string> names;
    DIR* d = opendir(folder);
    if (!d) return names;
    while (dirent* e = readdir(d)) {
        if (e->d_name[0] == '.' || (e->d_type != DT_DIR && e->d_type != DT_UNKNOWN && e->d_type != DT_LNK)) continue;
        names.push_back(e->d_name);
    }
    closedir(d);
    return names;
}

FILE* openMemory(const void* data, size_t size) { return fmemopen(const_cast<void*>(data), size, "r"); }

void* reservePages(size_t size) {
    void* p = mmap(nullptr, size, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0);
    return p == MAP_FAILED ? nullptr : p;
}
bool commitPages(void* at, size_t size) { return mprotect(at, size, PROT_READ | PROT_WRITE) == 0; }

void* mapPages(size_t size, bool populate) {
    void* p = mmap(nullptr, size, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS, -1, 0);
    if (p == MAP_FAILED) return nullptr;
    if (populate) populatePages(p, size);
    return p;
}

void populatePages(void* start, size_t size) {
#ifdef MADV_POPULATE_WRITE
    madvise(start, size, MADV_POPULATE_WRITE);
#endif
    (void)start, (void)size;
}

void* alignedAlloc(size_t size, size_t align) {
    void* p = nullptr;
    return posix_memalign(&p, align, size) == 0 ? p : nullptr;
}
void alignedFree(void* p) { free(p); }

namespace {
void (*sAsk)() = nullptr;
void onSignal(int) { sAsk(); }
}  // namespace

void onQuitRequest(void (*ask)()) {
    sAsk = ask;
    signal(SIGTERM, onSignal);
    signal(SIGINT, onSignal);
}

void endProcess(int code) { _exit(code); }

std::string temporaryFolder() { return "/tmp"; }

}  // namespace plat

#else  // Windows

#define WIN32_LEAN_AND_MEAN
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <malloc.h>
#include <psapi.h>

#undef fopen
#undef rename
#undef unlink
#undef mkdir
#undef stat
#undef truncate
#undef setenv

namespace plat {
namespace {

// A UTF-8 path as Windows' own functions want it.
std::wstring wide(const char* text) {
    std::wstring out;
    int n = MultiByteToWideChar(CP_UTF8, 0, text, -1, nullptr, 0);
    if (n > 1) {
        out.resize((size_t)n);
        MultiByteToWideChar(CP_UTF8, 0, text, -1, &out[0], n);
        out.resize((size_t)n - 1);
    }
    for (wchar_t& c : out) {
        if (c == L'/') c = L'\\';
    }
    return out;
}

std::string narrow(const wchar_t* text) {
    std::string out;
    int n = WideCharToMultiByte(CP_UTF8, 0, text, -1, nullptr, 0, nullptr, nullptr);
    if (n > 1) {
        out.resize((size_t)n);
        WideCharToMultiByte(CP_UTF8, 0, text, -1, &out[0], n, nullptr, nullptr);
        out.resize((size_t)n - 1);
    }
    for (char& c : out) {
        if (c == '\\') c = '/';
    }
    return out;
}

std::string modulePath(HMODULE module) {
    std::vector<wchar_t> path(32768);
    DWORD n = GetModuleFileNameW(module, path.data(), (DWORD)path.size());
    return n > 0 && n < path.size() ? narrow(path.data()) : "";
}

}  // namespace

const char* const kVulkanLibraries[2] = {"vulkan-1.dll", "vulkan-1.dll"};

void* openLibrary(const char* path, std::string* error) {
    // A library with a folder finds the ones it needs beside it.
    bool folder = strpbrk(path, "/\\") != nullptr;
    HMODULE library = LoadLibraryExW(wide(path).c_str(), nullptr, folder ? LOAD_WITH_ALTERED_SEARCH_PATH : 0);
    if (!library && error) *error = "error " + std::to_string(GetLastError());
    return (void*)library;
}
void* symbol(void* library, const char* name) { return (void*)GetProcAddress((HMODULE)library, name); }
void closeLibrary(void* library) { FreeLibrary((HMODULE)library); }
std::string libraryFile(const char* name) { return std::string(name) + ".dll"; }

std::string libraryPathOf(const void* address) {
    HMODULE module = nullptr;
    const DWORD flags = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
    return address && GetModuleHandleExW(flags, (LPCWSTR)address, &module) ? modulePath(module) : "";
}

std::vector<std::string> mappedFiles() {
    std::vector<HMODULE> modules(1024);
    DWORD bytes = 0;
    std::vector<std::string> files;
    if (!EnumProcessModules(GetCurrentProcess(), modules.data(), (DWORD)(modules.size() * sizeof(HMODULE)), &bytes)) return files;
    size_t n = bytes / sizeof(HMODULE);
    for (size_t i = 0; i < n && i < modules.size(); i++) {
        std::string path = modulePath(modules[i]);
        if (!path.empty()) files.push_back(path);
    }
    return files;
}

std::vector<std::string> subfolders(const char* folder) {
    std::vector<std::string> names;
    WIN32_FIND_DATAW e;
    HANDLE d = FindFirstFileW((wide(folder) + L"\\*").c_str(), &e);
    if (d == INVALID_HANDLE_VALUE) return names;
    do {
        if (e.cFileName[0] != L'.' && (e.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY)) names.push_back(narrow(e.cFileName));
    } while (FindNextFileW(d, &e));
    FindClose(d);
    return names;
}

// Windows has no such thing: a file which goes when it is closed.
FILE* openMemory(const void* data, size_t size) {
    wchar_t folder[MAX_PATH + 2], path[MAX_PATH + 2];
    if (!GetTempPathW(MAX_PATH + 1, folder) || !GetTempFileNameW(folder, L"gvr", 0, path)) return nullptr;
    FILE* f = _wfopen(path, L"w+bTD");
    if (!f) return nullptr;
    fwrite(data, 1, size, f);
    rewind(f);
    return f;
}

void* reservePages(size_t size) { return VirtualAlloc(nullptr, size, MEM_RESERVE, PAGE_NOACCESS); }
bool commitPages(void* at, size_t size) { return VirtualAlloc(at, size, MEM_COMMIT, PAGE_READWRITE) != nullptr; }

void* mapPages(size_t size, bool populate) {
    void* p = VirtualAlloc(nullptr, size, MEM_RESERVE | MEM_COMMIT, PAGE_READWRITE);
    if (p && populate) populatePages(p, size);
    return p;
}

void populatePages(void* start, size_t size) {
    // Written with what is there: the caller may have data in them already.
    volatile char* p = (volatile char*)start;
    for (size_t i = 0; i < size; i += 4096) p[i] = p[i];
}

void* alignedAlloc(size_t size, size_t align) { return _aligned_malloc(size, align); }
void alignedFree(void* p) { _aligned_free(p); }

namespace {
void (*sAsk)() = nullptr;
BOOL WINAPI onConsole(DWORD event) {
    sAsk();
    // For all but Ctrl+C and Ctrl+Break, Windows ends the process when this returns
    // (or after 5 seconds): the session and the save need the time.
    if (event != CTRL_C_EVENT && event != CTRL_BREAK_EVENT) Sleep(10000);
    return TRUE;
}
}  // namespace

void onQuitRequest(void (*ask)()) {
    sAsk = ask;
    SetConsoleCtrlHandler(onConsole, TRUE);
}

void endProcess(int code) {
    // _exit() and ExitProcess() run every library's own ending with the other
    // threads killed wherever they were, and can hang on a lock one of them held.
    TerminateProcess(GetCurrentProcess(), (UINT)code);
    for (;;) Sleep(INFINITE);
}

std::string temporaryFolder() {
    wchar_t path[MAX_PATH + 2] = {};
    DWORD n = GetTempPathW(MAX_PATH + 1, path);
    std::string folder = n > 0 && n <= MAX_PATH + 1 ? narrow(path) : ".";
    if (folder.size() > 1 && folder.back() == '/') folder.pop_back();
    return folder;
}

FILE* openFile(const char* path, const char* mode) { return _wfopen(wide(path).c_str(), wide(mode).c_str()); }
int renameFile(const char* from, const char* to) {
    return MoveFileExW(wide(from).c_str(), wide(to).c_str(), MOVEFILE_REPLACE_EXISTING) ? 0 : -1;
}
int removeFile(const char* path) { return DeleteFileW(wide(path).c_str()) ? 0 : -1; }
int makeFolder(const char* path) { return CreateDirectoryW(wide(path).c_str(), nullptr) ? 0 : -1; }
int statFile(const char* path, struct ::stat* out) { return ::wstat(wide(path).c_str(), out); }
int truncateFile(const char* path, int64_t size) {
    HANDLE f = CreateFileW(wide(path).c_str(), GENERIC_WRITE, FILE_SHARE_READ, nullptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, nullptr);
    if (f == INVALID_HANDLE_VALUE) return -1;
    LARGE_INTEGER at;
    at.QuadPart = size;
    bool ok = SetFilePointerEx(f, at, nullptr, FILE_BEGIN) && SetEndOfFile(f);
    CloseHandle(f);
    return ok ? 0 : -1;
}
int setVariable(const char* name, const char* value) { return _putenv_s(name, value); }

}  // namespace plat

// The scheduling of vr/port/thread_prio.cpp is Linux's: here every thread keeps
// the priority it has.
extern "C" {
void port_boost_thread(void) {}
void port_boost_thread_realtime(void) {}
void port_thread_prio_tick(void) {}
}

#endif
