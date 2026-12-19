# NixaOS Build System (ARM64 UEFI + Bare-Metal Rust & C Kernel)

export PATH := $(HOME)/.cargo/bin:$(PATH)
CARGO      := $(HOME)/.cargo/bin/cargo
RUSTC      := $(HOME)/.cargo/bin/rustc
QEMU       := qemu-system-aarch64
EDK2_CODE  := /opt/homebrew/share/qemu/edk2-aarch64-code.fd

BOOT_EFI   := boot/target/aarch64-unknown-uefi/release/nixa-boot.efi
KERNEL_ELF := kernel/target/aarch64-unknown-none/release/nixa-kernel
ESP_DIR    := build/esp

.PHONY: all boot kernel esp iso run run-tcg clean

all: esp

boot:
	@echo "==> Building NixaOS UEFI Bootloader (Rust)..."
	cd boot && $(CARGO) build --release

kernel:
	@echo "==> Building NixaOS Bare-Metal Kernel (Rust + C)..."
	cd kernel && $(CARGO) build --release

esp: boot kernel
	@echo "==> Packaging EFI System Partition (build/esp)..."
	@rm -rf $(ESP_DIR)
	@mkdir -p $(ESP_DIR)/EFI/BOOT
	@cp $(BOOT_EFI) $(ESP_DIR)/EFI/BOOT/BOOTAA64.EFI
	@cp $(KERNEL_ELF) $(ESP_DIR)/kernel.elf
	@ls -lh $(ESP_DIR)/EFI/BOOT/BOOTAA64.EFI $(ESP_DIR)/kernel.elf

iso: esp
	@echo "==> Creating bootable UEFI ISO (build/NixaOS.iso)..."
	@python3 scripts/make_iso.py $(ESP_DIR)/EFI/BOOT/BOOTAA64.EFI $(ESP_DIR)/kernel.elf build/NixaOS.iso
	@ls -lh build/NixaOS.iso

run: esp
	./run.sh

run-tcg: esp
	NIXA_ACCEL=tcg ./run.sh

clean:
	rm -rf build boot/target kernel/target
