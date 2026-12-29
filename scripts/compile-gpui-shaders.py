"""Compile gpui_renderer_d3d11 0.3.0 HLSL shaders using Windows System32 d3dcompiler_47.dll."""
from __future__ import annotations

import ctypes
from ctypes import wintypes
import os
from pathlib import Path
import sys

SHADER_MODULES = [
    "quad",
    "opaque_quad",
    "shadow",
    "path_tile",
    "underline",
    "monochrome_sprite",
    "subpixel_sprite",
    "polychrome_sprite",
]
SHADER_STAGES = [("vertex", "vs"), ("fragment", "ps")]
D3DCOMPILE_OPTIMIZATION_LEVEL3 = 1 << 15


class ID3DBlobVtbl(ctypes.Structure):
    _fields_ = [
        ("QueryInterface", ctypes.c_void_p),
        ("AddRef", ctypes.c_void_p),
        ("Release", ctypes.WINFUNCTYPE(ctypes.c_ulong, ctypes.c_void_p)),
        ("GetBufferPointer", ctypes.WINFUNCTYPE(ctypes.c_void_p, ctypes.c_void_p)),
        ("GetBufferSize", ctypes.WINFUNCTYPE(ctypes.c_size_t, ctypes.c_void_p)),
    ]


class ID3DBlob(ctypes.Structure):
    _fields_ = [("lpVtbl", ctypes.POINTER(ID3DBlobVtbl))]


def blob_bytes(blob_ptr: ctypes.c_void_p) -> bytes:
    if not blob_ptr:
        return b""
    blob = ctypes.cast(blob_ptr, ctypes.POINTER(ID3DBlob))
    vtbl = blob.contents.lpVtbl.contents
    ptr = vtbl.GetBufferPointer(blob_ptr)
    size = vtbl.GetBufferSize(blob_ptr)
    try:
        return ctypes.string_at(ptr, size) if ptr and size else b""
    finally:
        vtbl.Release(blob_ptr)


def find_hlsl() -> Path:
    cargo_home = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo"))
    src_root = cargo_home / "registry" / "src"
    if not src_root.is_dir():
        raise FileNotFoundError(f"Cargo registry src not found: {src_root}")
    matches = sorted(src_root.glob("*/gpui_renderer_d3d11-0.3.0/src/shaders.hlsl"))
    if not matches:
        raise FileNotFoundError(
            "gpui_renderer_d3d11-0.3.0/src/shaders.hlsl not found in cargo cache. Run `cargo fetch` first."
        )
    return matches[0]


def main() -> int:
    root = Path(__file__).resolve().parent.parent
    out_dir = root / ".shaders"
    out_dir.mkdir(parents=True, exist_ok=True)
    hlsl_path = find_hlsl()
    source = hlsl_path.read_bytes()
    print(f"Compiling from: {hlsl_path} ({len(source)} bytes) -> {out_dir}")

    d3dc = ctypes.windll.LoadLibrary(r"C:\Windows\System32\d3dcompiler_47.dll")
    D3DCompile = d3dc.D3DCompile
    D3DCompile.argtypes = [
        ctypes.c_char_p,   # pSrcData
        ctypes.c_size_t,   # SrcDataSize
        ctypes.c_char_p,   # pSourceName
        ctypes.c_void_p,   # pDefines
        ctypes.c_void_p,   # pInclude (D3D_COMPILE_STANDARD_FILE_INCLUDE = 1)
        ctypes.c_char_p,   # pEntrypoint
        ctypes.c_char_p,   # pTarget
        wintypes.UINT,     # Flags1
        wintypes.UINT,     # Flags2
        ctypes.POINTER(ctypes.c_void_p),  # ppCode
        ctypes.POINTER(ctypes.c_void_p),  # ppErrorMsgs
    ]
    D3DCompile.restype = ctypes.c_long

    src_name = str(hlsl_path).encode("utf-8")
    compiled = 0
    for module in SHADER_MODULES:
        for entry_suffix, file_suffix in SHADER_STAGES:
            entry = f"{module}_{entry_suffix}".encode("ascii")
            target = f"{file_suffix}_4_1".encode("ascii")
            code_blob = ctypes.c_void_p()
            err_blob = ctypes.c_void_p()
            hr = D3DCompile(
                source,
                len(source),
                src_name,
                None,
                ctypes.c_void_p(1),  # D3D_COMPILE_STANDARD_FILE_INCLUDE
                entry,
                target,
                D3DCOMPILE_OPTIMIZATION_LEVEL3,
                0,
                ctypes.byref(code_blob),
                ctypes.byref(err_blob),
            )
            err_text = blob_bytes(err_blob).decode("utf-8", errors="replace").strip()
            if hr != 0:
                print(f"FAIL {entry.decode()} ({target.decode()}): hr=0x{hr & 0xFFFFFFFF:08X}\n{err_text}", file=sys.stderr)
                return 1
            data = blob_bytes(code_blob)
            if not data.startswith(b"DXBC"):
                print(f"FAIL {entry.decode()}: output does not start with DXBC ({len(data)} bytes)", file=sys.stderr)
                return 1
            out_file = out_dir / f"{module}_{file_suffix}.cso"
            out_file.write_bytes(data)
            compiled += 1
            print(f"  OK {out_file.name:<28} ({len(data):>6} bytes)")

    print(f"Compiled {compiled}/16 DXBC shaders cleanly.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
