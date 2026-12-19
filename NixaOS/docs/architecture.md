# nixaOS Architecture

This document records confirmed project-level information. It should be expanded as the implementation is documented.

## Target and boot

- Target architecture: ARM64 / AArch64
- Boot flow: UEFI
- Current runtime environment: QEMU

## Languages

- Rust is the primary implementation language.
- C is used for selected components.

## Available system features

The current project includes system calls, applications, framebuffer-based graphics, a graphical desktop environment, blur and glass-style visual effects, UI animations, and a terminal.

## Architecture decisions to document

The following details have not yet been specified in the project overview. Update this document when they are confirmed:

- Kernel architecture (for example, monolithic, microkernel, or hybrid)
- Memory management design
- Scheduler and multitasking model
- Interrupt handling
- Device and driver model
- Syscall ABI and calling convention
- Application binary format and loading process
- Graphics and window-management architecture
- Build toolchain and target triple
