# Third-party notices for `vr/`

The files in `vr/` (listed in [MANIFEST](MANIFEST)) are copied from GalaxyFrame
and carry the following third-party notices and licenses.

## GalaxyQuest / GalaxyFrame

The GX command processor, frame recorder, Vulkan/GLES renderers, VR rig, and
OpenXR shell in `vr/gx/`, `vr/xr/`, `vr/include/port/`, `vr/tools/glsl/`, and
`vr/xrmock/` are derived from GalaxyFrame and GalaxyQuest by bigmak94
(https://github.com/bigmak94/GalaxyQuest), released under The Unlicense.

## AMD FidelityFX CAS

`vr/xr/vr_game.cpp` contains a port of the contrast adaptive sharpening filter
of `ffx_cas.h` (https://github.com/GPUOpen-Effects/FidelityFX-CAS), under the
MIT license:

```
Copyright (c) 2017-2019 Advanced Micro Devices, Inc. All rights reserved.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in
all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.  IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN
THE SOFTWARE.
```

## Inter

`vr/xr/ui_font.h` is a glyph atlas rendered from Inter Bold
(https://github.com/rsms/inter), under the SIL Open Font License 1.1:

```
Copyright (c) 2016 The Inter Project Authors (https://github.com/rsms/inter)

This Font Software is licensed under the SIL Open Font License, Version 1.1.
http://scripts.sil.org/OFL
```

## Khronos OpenXR headers

`vr/third_party/openxr/` contains the Khronos OpenXR headers
(https://github.com/KhronosGroup/OpenXR-SDK-Source), licensed under the
Apache License 2.0 (see GalaxyFrame's `THIRD_PARTY_NOTICES.md` for full text).

## The Windows build

`vr/windows/build.sh` adds these, none of them kept in this repo:

- `openxr_loader.dll`: Khronos' OpenXR loader 1.1.63, as in their release
  (https://github.com/KhronosGroup/OpenXR-SDK-Source/releases/tag/release-1.1.63),
  under the Apache License 2.0. Its licence is in the download's `licenses` folder.
- glslang (https://github.com/KhronosGroup/glslang), built into `gq_glsl.dll`, under its own
  licences (BSD 3-clause, Apache 2.0, and GPL 3 with the Bison exception for its parser).
- The C and C++ runtime of GCC (GPL 3 with the runtime library exception) and
  mingw-w64's winpthreads (MIT and BSD), built into each file.
- Three libraries the player's game is linked with: bzip2 (its own BSD-style licence), liblzma of
  XZ Utils (0BSD), and mingw-w64's import library for `avrt.dll` (its runtime licence).

The download also has Rust's compiler (MIT and Apache 2.0), with GCC's linker for Windows as Rust
ships it, and nodtool (https://github.com/encounter/nod, MIT and Apache 2.0).

## The Linux PC build

`steam-frame/make-kit.sh --arch x86_64` adds these, none of them kept in this repo:

- `libopenxr_loader.so.1`: Khronos' OpenXR loader 1.1.63, built from their source, Apache License 2.0.
- `libSDL3.so.0`: SDL 3.4.22 (https://github.com/libsdl-org/SDL), built from its source, zlib licence.
- glslang, built into `libgq_glsl.so`, and GCC's C++ runtime, as in the Windows build.
