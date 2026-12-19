<div align="center">

# nixaOS

### A Rust-first operating system for ARM64.

An experimental ARM64 operating system featuring a graphical desktop environment, framebuffer-based rendering, system calls, applications, and a built-in terminal.

**Rust · C · ARM64 · UEFI · QEMU**

</div>

---

## Overview

**nixaOS** is an experimental operating system targeting the **ARM64 (AArch64)** architecture. It is developed primarily in **Rust**, with selected components written in **C**.

The project currently boots through UEFI in QEMU and includes a graphical desktop environment. Its focus is on low-level operating-system development alongside a modern graphical experience.

## Current features

- **ARM64 / AArch64** target architecture
- **UEFI** boot flow
- **Rust-first codebase**, with selected C components
- **System calls (syscalls)**
- **Applications**
- **Framebuffer-based graphics**
- **Graphical desktop environment**
- **Blur and glass-style visual effects**
- **UI animations**
- **Built-in terminal**
- **QEMU** as the current supported runtime environment

> Feature availability and implementation details may evolve as development continues.

## Screenshots

Add screenshots of nixaOS here. For example:

```md
![nixaOS desktop](docs/images/desktop.png)
```

## Running nixaOS

The repository includes a `run.sh` script for launching nixaOS in QEMU.

```bash
chmod +x run.sh
./run.sh
```

The exact QEMU configuration and required host packages are defined by the project's `run.sh` script. Check that script if QEMU is not installed or the system does not start.

## Technology

| Area | Details |
|---|---|
| Target architecture | ARM64 / AArch64 |
| Boot | UEFI |
| Primary language | Rust |
| Additional language | C |
| Runtime / emulator | QEMU |
| Graphics | Framebuffer |
| Interface | Graphical desktop environment |

The kernel architecture and internal subsystem boundaries are intentionally not specified here until they are formally established.

## Project status

nixaOS is under active development. It currently has a graphical desktop environment and a collection of working operating-system features.

Interfaces, system components, and supported functionality may change as the project evolves.

## Repository

The main entry point for running the project is:

```text
run.sh
```

For implementation details, see the source code and the documentation in [`docs/`](docs/).

## Contributing

Contributions, bug reports, and technical suggestions are welcome.

Before submitting a change, please read [CONTRIBUTING.md](CONTRIBUTING.md).

## License

No license has been selected yet. Until a license is added, the default copyright rules apply; permission to reuse, modify, or redistribute the code is not automatically granted.
