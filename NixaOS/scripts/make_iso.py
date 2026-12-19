#!/usr/bin/env python3
"""
Pure-Python UEFI Bootable ISO-9660 + El Torito generator for NixaOS.
Embeds a FAT16 EFI System Partition (ESP) containing:
  - /EFI/BOOT/BOOTAA64.EFI
  - /kernel.elf
Zero external tools (no xorriso/mtools/hdiutil/sudo) required.
"""
import os
import struct
import sys
import time

SECTOR = 2048


def pad_to(data: bytearray, align: int) -> None:
    rem = len(data) % align
    if rem:
        data.extend(b"\x00" * (align - rem))


def build_fat16_esp(efi_path: str, kernel_path: str, size_mb: int = 8) -> bytes:
    """Build a minimal, standards-compliant FAT16 EFI System Partition image."""
    bps = 512
    spc = 4  # 2 KiB clusters
    total_sectors = (size_mb * 1024 * 1024) // bps
    reserved_sectors = 1
    num_fats = 2
    root_entries = 512
    root_sectors = (root_entries * 32) // bps
    # Approximate FAT sectors
    data_sectors_est = total_sectors - reserved_sectors - root_sectors
    clusters_est = data_sectors_est // spc
    fat_sectors = ((clusters_est + 2) * 2 + bps - 1) // bps
    data_start_sector = reserved_sectors + num_fats * fat_sectors + root_sectors
    total_clusters = (total_sectors - data_start_sector) // spc

    img = bytearray(total_sectors * bps)

    # Boot sector (BPB)
    img[0:3] = b"\xEB\x3C\x90"
    img[3:11] = b"NIXAOS  "
    struct.pack_into("<H", img, 11, bps)
    img[13] = spc
    struct.pack_into("<H", img, 14, reserved_sectors)
    img[16] = num_fats
    struct.pack_into("<H", img, 17, root_entries)
    struct.pack_into("<H", img, 19, total_sectors if total_sectors < 65536 else 0)
    img[21] = 0xF8  # Media descriptor (fixed disk)
    struct.pack_into("<H", img, 22, fat_sectors)
    struct.pack_into("<H", img, 24, 63)
    struct.pack_into("<H", img, 26, 255)
    struct.pack_into("<I", img, 32, 0 if total_sectors < 65536 else total_sectors)
    img[36] = 0x80
    img[38] = 0x29
    struct.pack_into("<I", img, 39, 0x4E495841)  # Volume serial
    img[43:54] = b"NIXAOS     "
    img[54:62] = b"FAT16   "
    img[510:512] = b"\x55\xAA"

    # FAT helper
    fat = [0] * (fat_sectors * bps // 2)
    fat[0] = 0xFFF8
    fat[1] = 0xFFFF
    next_cluster = 2

    cluster_size = spc * bps

    def cluster_offset(c: int) -> int:
        return (data_start_sector + (c - 2) * spc) * bps

    def alloc_chain(data: bytes) -> int:
        nonlocal next_cluster
        if not data:
            return 0
        count = (len(data) + cluster_size - 1) // cluster_size
        start = next_cluster
        for i in range(count):
            c = next_cluster + i
            if c >= total_clusters + 2:
                raise RuntimeError("ESP image out of space")
            fat[c] = (c + 1) if i + 1 < count else 0xFFFF
            off = cluster_offset(c)
            chunk = data[i * cluster_size : (i + 1) * cluster_size]
            img[off : off + len(chunk)] = chunk
        next_cluster += count
        return start

    def make_dir_entry(name11: bytes, attr: int, cluster: int, size: int) -> bytes:
        assert len(name11) == 11
        entry = bytearray(32)
        entry[0:11] = name11
        entry[11] = attr
        struct.pack_into("<H", entry, 26, cluster & 0xFFFF)
        struct.pack_into("<I", entry, 28, size)
        return bytes(entry)

    # Read files
    with open(efi_path, "rb") as f:
        efi_bytes = f.read()
    with open(kernel_path, "rb") as f:
        kernel_bytes = f.read()

    # Allocate clusters for files and directories
    efi_clust = alloc_chain(efi_bytes)
    kernel_clust = alloc_chain(kernel_bytes)

    # /EFI/BOOT directory cluster
    boot_dir_clust = next_cluster
    next_cluster += 1
    fat[boot_dir_clust] = 0xFFFF

    # /EFI directory cluster
    efi_dir_clust = next_cluster
    next_cluster += 1
    fat[efi_dir_clust] = 0xFFFF

    # Fill /EFI/BOOT
    boff = cluster_offset(boot_dir_clust)
    boot_entries = (
        make_dir_entry(b".          ", 0x10, boot_dir_clust, 0)
        + make_dir_entry(b"..         ", 0x10, efi_dir_clust, 0)
        + make_dir_entry(b"BOOTAA64EFI", 0x20, efi_clust, len(efi_bytes))
    )
    img[boff : boff + len(boot_entries)] = boot_entries

    # Fill /EFI
    eoff = cluster_offset(efi_dir_clust)
    efi_entries = (
        make_dir_entry(b".          ", 0x10, efi_dir_clust, 0)
        + make_dir_entry(b"..         ", 0x10, 0, 0)
        + make_dir_entry(b"BOOT       ", 0x10, boot_dir_clust, 0)
    )
    img[eoff : eoff + len(efi_entries)] = efi_entries

    # Fill root directory
    roff = (reserved_sectors + num_fats * fat_sectors) * bps
    root_entries_data = (
        make_dir_entry(b"NIXAOS     ", 0x08, 0, 0)  # Volume label
        + make_dir_entry(b"EFI        ", 0x10, efi_dir_clust, 0)
        + make_dir_entry(b"KERNEL  ELF", 0x20, kernel_clust, len(kernel_bytes))
    )
    img[roff : roff + len(root_entries_data)] = root_entries_data

    # Write FAT tables
    fat_bytes = struct.pack(f"<{len(fat)}H", *fat)
    for n in range(num_fats):
        foff = (reserved_sectors + n * fat_sectors) * bps
        img[foff : foff + len(fat_bytes)] = fat_bytes

    return bytes(img)


def both_u16(v: int) -> bytes:
    return struct.pack("<HH", v, struct.unpack(">H", struct.pack("<H", v))[0])


def both_u32(v: int) -> bytes:
    return struct.pack("<II", v, struct.unpack(">I", struct.pack("<I", v))[0])


def iso_dir_record(lba: int, size: int, is_dir: bool, ident: bytes) -> bytes:
    t = time.gmtime()
    rec_date = bytes([t.tm_year - 1900, t.tm_mon, t.tm_mday, t.tm_hour, t.tm_min, t.tm_sec, 0])
    flags = 0x02 if is_dir else 0x00
    length = 33 + len(ident)
    if length % 2 == 1:
        length += 1
    rec = bytearray(length)
    rec[0] = length
    rec[1] = 0
    rec[2:10] = both_u32(lba)
    rec[10:18] = both_u32(size)
    rec[18:25] = rec_date
    rec[25] = flags
    rec[26] = 0
    rec[27] = 0
    rec[28:32] = both_u16(1)
    rec[32] = len(ident)
    rec[33 : 33 + len(ident)] = ident
    return bytes(rec)


def build_iso(efi_path: str, kernel_path: str, out_iso: str) -> None:
    esp_img = build_fat16_esp(efi_path, kernel_path, size_mb=8)
    esp_sectors = (len(esp_img) + SECTOR - 1) // SECTOR

    # Layout in 2048-byte sectors:
    # 0..15  : System Area (zeros)
    # 16     : Primary Volume Descriptor
    # 17     : Boot Record Volume Descriptor (El Torito)
    # 18     : Volume Descriptor Set Terminator
    # 19     : Boot Catalog
    # 20     : Root Directory
    # 21     : EFI Boot Image (FAT16 ESP, 8 MiB)
    pvd_lba = 16
    brvd_lba = 17
    term_lba = 18
    cat_lba = 19
    root_lba = 20
    esp_lba = 21

    root_dir = bytearray()
    root_dir.extend(iso_dir_record(root_lba, SECTOR, True, b"\x00"))
    root_dir.extend(iso_dir_record(root_lba, SECTOR, True, b"\x01"))
    root_dir.extend(iso_dir_record(esp_lba, len(esp_img), False, b"EFIBOOT.IMG;1"))
    pad_to(root_dir, SECTOR)

    total_sectors = esp_lba + esp_sectors

    # 16: Primary Volume Descriptor
    pvd = bytearray(SECTOR)
    pvd[0] = 1
    pvd[1:6] = b"CD001"
    pvd[6] = 1
    pvd[8:40] = b"NIXAOS                          "
    pvd[40:72] = b"NIXAOS_AURORA                   "
    pvd[80:88] = both_u32(total_sectors)
    pvd[120:124] = both_u16(1)
    pvd[124:128] = both_u16(1)
    pvd[128:132] = both_u16(SECTOR)
    pvd[132:140] = both_u32(0)
    root_rec = iso_dir_record(root_lba, SECTOR, True, b"\x00")
    pvd[156 : 156 + len(root_rec)] = root_rec
    pvd[881] = 1

    # 17: Boot Record Volume Descriptor (El Torito)
    brvd = bytearray(SECTOR)
    brvd[0] = 0
    brvd[1:6] = b"CD001"
    brvd[6] = 1
    brvd[7:39] = b"EL TORITO SPECIFICATION".ljust(32, b"\x00")
    struct.pack_into("<I", brvd, 71, cat_lba)

    # 18: Volume Descriptor Set Terminator
    term = bytearray(SECTOR)
    term[0] = 255
    term[1:6] = b"CD001"
    term[6] = 1

    # 19: El Torito Boot Catalog (UEFI Platform ID = 0xEF)
    cat = bytearray(SECTOR)
    # Validation Entry (32 bytes)
    val = bytearray(32)
    val[0] = 0x01  # Header ID
    val[1] = 0xEF  # Platform ID: EFI
    val[4:28] = b"NixaOS".ljust(24, b"\x00")
    val[30] = 0x55
    val[31] = 0xAA
    words = struct.unpack("<16H", val)
    checksum = (-sum(words)) & 0xFFFF
    struct.pack_into("<H", val, 28, checksum)
    cat[0:32] = val

    # Initial / Default Entry (32 bytes)
    entry = bytearray(32)
    entry[0] = 0x88  # Bootable
    entry[1] = 0x00  # No emulation
    struct.pack_into("<H", entry, 2, 0)  # Load segment
    entry[4] = 0x00
    struct.pack_into("<H", entry, 6, min(esp_sectors, 0xFFFF))  # Sector count (512-byte sectors)
    struct.pack_into("<I", entry, 8, esp_lba)  # Load RBA (2048-byte sector)
    # El Torito stores 512-byte virtual sector count:
    struct.pack_into("<H", entry, 6, 0)  # 0 means load full image per spec for large EFI imgs
    cat[32:64] = entry

    os.makedirs(os.path.dirname(os.path.abspath(out_iso)), exist_ok=True)
    with open(out_iso, "wb") as f:
        f.write(b"\x00" * (16 * SECTOR))
        f.write(pvd)
        f.write(brvd)
        f.write(term)
        f.write(cat)
        f.write(root_dir)
        f.write(esp_img)
        rem = len(esp_img) % SECTOR
        if rem:
            f.write(b"\x00" * (SECTOR - rem))

    print(f"Created {out_iso} ({os.path.getsize(out_iso) // (1024 * 1024)} MiB, UEFI El Torito ARM64)")


if __name__ == "__main__":
    efi = sys.argv[1] if len(sys.argv) > 1 else "build/esp/EFI/BOOT/BOOTAA64.EFI"
    kern = sys.argv[2] if len(sys.argv) > 2 else "build/esp/kernel.elf"
    out = sys.argv[3] if len(sys.argv) > 3 else "build/NixaOS.iso"
    build_iso(efi, kern, out)
