# Contributing to nixaOS

Thanks for your interest in contributing to nixaOS.

## Before you start

- Read the project README.
- Check existing issues and discussions before opening a duplicate.
- Keep changes focused and explain the motivation behind them.
- Do not claim hardware or emulator support unless you have tested it.

## Development workflow

1. Fork the repository.
2. Create a branch for your change.
3. Make the change and document any relevant behavior.
4. Test the project using the documented QEMU workflow (`./run.sh`).
5. Open a pull request describing what changed and how it was tested.

## Code contributions

- Follow the conventions already used in the codebase.
- Prefer clear, maintainable Rust for Rust components.
- Keep C components compatible with the project's existing build setup.
- Avoid unrelated formatting or refactoring in focused pull requests.
- Document new syscalls, application interfaces, and user-visible behavior where appropriate.

## Bug reports

Include, when possible:

- Host operating system
- QEMU version
- Steps to reproduce
- Expected behavior
- Actual behavior
- Relevant terminal output or logs
- Screenshots for graphical issues

Please do not include secrets, personal data, or unrelated system files in reports.
