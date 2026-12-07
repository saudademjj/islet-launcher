#!/usr/bin/env python3
"""Patch EasyTier's Windows build to drop the static Npcap Packet.dll import.

EasyTier (LGPL-3.0) pulls in `pnet_datalink 0.35.0`, which declares
`#[link(name = "Packet")]` on Windows. Even when EasyTier runs in `--no-tun`
mode without raw packet capture, the Windows loader refuses to start
`easytier-core.exe` (`0xC0000135`) unless Npcap's proprietary `Packet.dll` is
next to the executable.

This script:
  1. Downloads `pnet_datalink-0.35.0.crate` from crates.io and verifies its SHA-256.
  2. Replaces the static `#[link(name = "Packet")]` block with runtime lazy
     loading via `kernel32.dll` (`LoadLibraryA` / `GetProcAddress`) so
     `Packet.dll` is neither linked at build time nor bundled in release zips.
  3. Prevents `pnet_datalink::winpcap::interfaces()` from panicking when Npcap
     is not installed on the user's machine.
  4. Removes `Packet.lib` / `Packet.dll` from EasyTier's `third_party/` tree so
     MSVC physically cannot link against Npcap.
  5. Adds `[patch.crates-io]` in EasyTier's root `Cargo.toml`.

Also provides `--verify-pe <exe>` to assert that the resulting Windows PE binary
does not import `Packet.dll` or `wpcap.dll`.
"""
from __future__ import annotations

import argparse
import hashlib
import io
import pathlib
import re
import struct
import sys
import tarfile
import urllib.request

CRATE_VERSION = "0.35.0"
CRATE_URL = f"https://static.crates.io/crates/pnet_datalink/pnet_datalink-{CRATE_VERSION}.crate"
CRATE_SHA256 = "e79e70ec0be163102a332e1d2d5586d362ad76b01cec86f830241f2b6452a7b7"

STATIC_BLOCK_RE = re.compile(
    r'#\[link\(name = "Packet"\)\]\s*'
    r'#\[allow\(improper_ctypes\)\]\s*'
    r'extern "C" \{.*?\n\}',
    re.DOTALL,
)

LAZY_LOADER = r'''// Patched by islet-launcher: lazy-load Npcap's Packet.dll at runtime instead
// of statically linking Packet.lib, so easytier-core.exe starts cleanly on
// Windows without bundling or requiring Npcap in --no-tun mode.
#[allow(improper_ctypes)]
mod packet_lazy {
    use super::*;
    use std::ffi::CString;
    use std::sync::OnceLock;

    #[link(name = "kernel32")]
    extern "system" {
        fn LoadLibraryA(lpLibFileName: *const ctypes::c_char) -> PVOID;
        fn GetProcAddress(hModule: PVOID, lpProcName: *const ctypes::c_char) -> PVOID;
    }

    pub struct PacketFns {
        pub send_packet: unsafe extern "C" fn(LPADAPTER, LPPACKET, winnt::BOOLEAN) -> winnt::BOOLEAN,
        pub receive_packet: unsafe extern "C" fn(LPADAPTER, LPPACKET, winnt::BOOLEAN) -> winnt::BOOLEAN,
        pub allocate_packet: unsafe extern "C" fn() -> LPPACKET,
        pub init_packet: unsafe extern "C" fn(LPPACKET, PVOID, UINT),
        pub free_packet: unsafe extern "C" fn(LPPACKET),
        pub open_adapter: unsafe extern "C" fn(PCHAR) -> LPADAPTER,
        pub close_adapter: unsafe extern "C" fn(LPADAPTER),
        pub get_adapter_names: unsafe extern "C" fn(PTSTR, PULONG) -> winnt::BOOLEAN,
        pub set_hw_filter: unsafe extern "C" fn(LPADAPTER, ULONG) -> winnt::BOOLEAN,
        pub set_min_to_copy: unsafe extern "C" fn(LPADAPTER, ctypes::c_int) -> winnt::BOOLEAN,
        pub set_buff: unsafe extern "C" fn(LPADAPTER, ctypes::c_int) -> winnt::BOOLEAN,
        pub set_read_timeout: unsafe extern "C" fn(LPADAPTER, ctypes::c_int) -> winnt::BOOLEAN,
    }

    unsafe impl Send for PacketFns {}
    unsafe impl Sync for PacketFns {}

    fn load() -> Option<&'static PacketFns> {
        static FNS: OnceLock<Option<PacketFns>> = OnceLock::new();
        FNS.get_or_init(|| unsafe {
            let mut module = std::ptr::null_mut();
            if let Ok(sysroot) = std::env::var("SystemRoot") {
                if let Ok(path) = CString::new(format!(r"{}\System32\Npcap\Packet.dll", sysroot)) {
                    module = LoadLibraryA(path.as_ptr());
                }
            }
            if module.is_null() {
                module = LoadLibraryA(b"Packet.dll\0".as_ptr() as *const ctypes::c_char);
            }
            if module.is_null() {
                return None;
            }
            macro_rules! sym {
                ($name:literal) => {{
                    let ptr = GetProcAddress(module, concat!($name, "\0").as_ptr() as *const ctypes::c_char);
                    if ptr.is_null() {
                        return None;
                    }
                    std::mem::transmute(ptr)
                }};
            }
            Some(PacketFns {
                send_packet: sym!("PacketSendPacket"),
                receive_packet: sym!("PacketReceivePacket"),
                allocate_packet: sym!("PacketAllocatePacket"),
                init_packet: sym!("PacketInitPacket"),
                free_packet: sym!("PacketFreePacket"),
                open_adapter: sym!("PacketOpenAdapter"),
                close_adapter: sym!("PacketCloseAdapter"),
                get_adapter_names: sym!("PacketGetAdapterNames"),
                set_hw_filter: sym!("PacketSetHwFilter"),
                set_min_to_copy: sym!("PacketSetMinToCopy"),
                set_buff: sym!("PacketSetBuff"),
                set_read_timeout: sym!("PacketSetReadTimeout"),
            })
        })
        .as_ref()
    }

    pub fn get() -> Option<&'static PacketFns> {
        load()
    }
}

pub unsafe fn PacketSendPacket(
    AdapterObject: LPADAPTER,
    pPacket: LPPACKET,
    Sync: winnt::BOOLEAN,
) -> winnt::BOOLEAN {
    packet_lazy::get().map_or(0, |f| (f.send_packet)(AdapterObject, pPacket, Sync))
}

pub unsafe fn PacketReceivePacket(
    AdapterObject: LPADAPTER,
    lpPacket: LPPACKET,
    Sync: winnt::BOOLEAN,
) -> winnt::BOOLEAN {
    packet_lazy::get().map_or(0, |f| (f.receive_packet)(AdapterObject, lpPacket, Sync))
}

pub unsafe fn PacketAllocatePacket() -> LPPACKET {
    packet_lazy::get().map_or(std::ptr::null_mut(), |f| (f.allocate_packet)())
}

pub unsafe fn PacketInitPacket(lpPacket: LPPACKET, Buffer: PVOID, Length: UINT) {
    if let Some(f) = packet_lazy::get() {
        (f.init_packet)(lpPacket, Buffer, Length);
    }
}

pub unsafe fn PacketFreePacket(lpPacket: LPPACKET) {
    if let Some(f) = packet_lazy::get() {
        (f.free_packet)(lpPacket);
    }
}

pub unsafe fn PacketOpenAdapter(AdapterName: PCHAR) -> LPADAPTER {
    packet_lazy::get().map_or(std::ptr::null_mut(), |f| (f.open_adapter)(AdapterName))
}

pub unsafe fn PacketCloseAdapter(lpAdapter: LPADAPTER) {
    if let Some(f) = packet_lazy::get() {
        (f.close_adapter)(lpAdapter);
    }
}

pub unsafe fn PacketGetAdapterNames(pStr: PTSTR, BufferSize: PULONG) -> winnt::BOOLEAN {
    packet_lazy::get().map_or(0, |f| (f.get_adapter_names)(pStr, BufferSize))
}

pub unsafe fn PacketSetHwFilter(AdapterObject: LPADAPTER, Filter: ULONG) -> winnt::BOOLEAN {
    packet_lazy::get().map_or(0, |f| (f.set_hw_filter)(AdapterObject, Filter))
}

pub unsafe fn PacketSetMinToCopy(AdapterObject: LPADAPTER, nbytes: ctypes::c_int) -> winnt::BOOLEAN {
    packet_lazy::get().map_or(0, |f| (f.set_min_to_copy)(AdapterObject, nbytes))
}

pub unsafe fn PacketSetBuff(AdapterObject: LPADAPTER, dim: ctypes::c_int) -> winnt::BOOLEAN {
    packet_lazy::get().map_or(0, |f| (f.set_buff)(AdapterObject, dim))
}

pub unsafe fn PacketSetReadTimeout(
    AdapterObject: LPADAPTER,
    timeout: ctypes::c_int,
) -> winnt::BOOLEAN {
    packet_lazy::get().map_or(0, |f| (f.set_read_timeout)(AdapterObject, timeout))
}'''


def download_and_extract_crate(vendor_dir: pathlib.Path) -> pathlib.Path:
    req = urllib.request.Request(
        CRATE_URL,
        headers={"User-Agent": "saudademjj/islet-launcher (https://github.com/saudademjj/islet-launcher)"},
    )
    print(f"Downloading {CRATE_URL} ...")
    with urllib.request.urlopen(req, timeout=60) as resp:
        data = resp.read()
    digest = hashlib.sha256(data).hexdigest()
    if digest != CRATE_SHA256:
        raise RuntimeError(f"pnet_datalink SHA-256 mismatch: expected {CRATE_SHA256}, got {digest}")
    vendor_dir.mkdir(parents=True, exist_ok=True)
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as tf:
        for member in tf.getmembers():
            dest = (vendor_dir / member.name).resolve()
            if not str(dest).startswith(str(vendor_dir.resolve())):
                raise RuntimeError(f"Unsafe path in crate tarball: {member.name}")
        if sys.version_info >= (3, 12):
            tf.extractall(vendor_dir, filter="data")
        else:
            tf.extractall(vendor_dir)
    crate_dir = vendor_dir / f"pnet_datalink-{CRATE_VERSION}"
    if not crate_dir.is_dir():
        raise RuntimeError(f"Expected crate dir missing: {crate_dir}")
    return crate_dir


def apply_patch(easytier_root: pathlib.Path) -> None:
    crate_dir = download_and_extract_crate(easytier_root / "vendor")

    bindings_path = crate_dir / "src" / "bindings" / "winpcap.rs"
    bindings = bindings_path.read_text(encoding="utf-8")
    patched_bindings, count = STATIC_BLOCK_RE.subn(lambda _m: LAZY_LOADER, bindings, count=1)
    if count != 1:
        raise RuntimeError("Failed to locate #[link(name = \"Packet\")] block in pnet_datalink/src/bindings/winpcap.rs")
    bindings_path.write_text(patched_bindings, encoding="utf-8")

    winpcap_path = crate_dir / "src" / "winpcap.rs"
    winpcap = winpcap_path.read_text(encoding="utf-8")
    panic_stmt = 'panic!("Unable to get interface list despite increasing buffer size");'
    if panic_stmt not in winpcap:
        raise RuntimeError("Failed to locate PacketGetAdapterNames panic in pnet_datalink/src/winpcap.rs")
    winpcap_path.write_text(winpcap.replace(panic_stmt, "return Vec::new();", 1), encoding="utf-8")

    # Remove proprietary Packet.lib / Packet.dll from EasyTier's third_party directory
    # so the linker physically cannot pull in Npcap.
    removed: list[str] = []
    third_party = easytier_root / "easytier" / "third_party"
    if third_party.is_dir():
        for path in sorted(third_party.rglob("*")):
            if path.is_file() and path.name.lower() in {"packet.lib", "packet.dll", "wpcap.lib", "wpcap.dll"}:
                path.unlink()
                removed.append(str(path.relative_to(easytier_root)))
    print("Removed Npcap libs from third_party:", removed)

    root_cargo = easytier_root / "Cargo.toml"
    cargo_text = root_cargo.read_text(encoding="utf-8")
    patch_entry = f'pnet_datalink = {{ path = "vendor/pnet_datalink-{CRATE_VERSION}" }}'
    if patch_entry not in cargo_text:
        if "[patch.crates-io]" in cargo_text:
            cargo_text = cargo_text.replace("[patch.crates-io]", f"[patch.crates-io]\n{patch_entry}", 1)
        else:
            cargo_text = cargo_text.rstrip() + f"\n\n[patch.crates-io]\n{patch_entry}\n"
        root_cargo.write_text(cargo_text, encoding="utf-8")
    print("Patched EasyTier successfully for Npcap-free Windows build.")


def parse_pe_imports(exe_path: pathlib.Path) -> list[str]:
    """Pure-Python PE32 / PE32+ import directory parser."""
    data = exe_path.read_bytes()
    if data[:2] != b"MZ":
        raise RuntimeError(f"{exe_path} is not a PE executable (missing MZ header)")
    pe_offset = struct.unpack_from("<I", data, 0x3C)[0]
    if data[pe_offset : pe_offset + 4] != b"PE\x00\x00":
        raise RuntimeError(f"{exe_path} is missing PE signature")
    num_sections = struct.unpack_from("<H", data, pe_offset + 6)[0]
    opt_header_size = struct.unpack_from("<H", data, pe_offset + 20)[0]
    opt_offset = pe_offset + 24
    magic = struct.unpack_from("<H", data, opt_offset)[0]
    if magic == 0x20B:  # PE32+ (64-bit)
        data_dir_offset = opt_offset + 112
    elif magic == 0x10B:  # PE32 (32-bit)
        data_dir_offset = opt_offset + 96
    else:
        raise RuntimeError(f"Unsupported PE optional header magic: 0x{magic:x}")

    import_rva, _import_size = struct.unpack_from("<II", data, data_dir_offset + 8)
    if import_rva == 0:
        return []

    sections: list[tuple[int, int, int]] = []
    sec_offset = opt_offset + opt_header_size
    for i in range(num_sections):
        off = sec_offset + i * 40
        vsize, va, raw_size, raw_ptr = struct.unpack_from("<IIII", data, off + 8)
        sections.append((va, max(vsize, raw_size), raw_ptr))

    def rva_to_offset(rva: int) -> int:
        for va, span, raw_ptr in sections:
            if va <= rva < va + span:
                return raw_ptr + (rva - va)
        raise RuntimeError(f"RVA 0x{rva:x} not mapped in any PE section")

    dlls: list[str] = []
    pos = rva_to_offset(import_rva)
    while True:
        orig_first_thunk, _ts, _fwd, name_rva, first_thunk = struct.unpack_from("<IIIII", data, pos)
        if orig_first_thunk == 0 and name_rva == 0 and first_thunk == 0:
            break
        name_off = rva_to_offset(name_rva)
        end = data.index(b"\x00", name_off)
        dlls.append(data[name_off:end].decode("ascii", errors="replace"))
        pos += 20
    return dlls


def verify_pe(exe_paths: list[pathlib.Path]) -> None:
    forbidden = {"packet.dll", "wpcap.dll"}
    for exe in exe_paths:
        dlls = parse_pe_imports(exe)
        print(f"{exe.name} imports ({len(dlls)}): {', '.join(dlls)}")
        bad = [d for d in dlls if d.lower() in forbidden or "npcap" in d.lower()]
        if bad:
            raise SystemExit(f"ERROR: {exe.name} still imports forbidden Npcap DLL(s): {bad}")
    print("OK: zero Npcap/Packet.dll imports detected.")


def main() -> int:
    parser = argparse.ArgumentParser(description="Patch EasyTier Windows build to drop static Packet.dll dependency.")
    parser.add_argument("--apply", type=pathlib.Path, help="Path to cloned EasyTier repository root")
    parser.add_argument("--verify-pe", type=pathlib.Path, nargs="+", help="Verify PE executables do not import Packet.dll")
    args = parser.parse_args()

    if args.apply:
        apply_patch(args.apply)
    if args.verify_pe:
        verify_pe(args.verify_pe)
    if not args.apply and not args.verify_pe:
        parser.error("pass --apply <dir> or --verify-pe <exe...>")
    return 0


if __name__ == "__main__":
    sys.exit(main())
