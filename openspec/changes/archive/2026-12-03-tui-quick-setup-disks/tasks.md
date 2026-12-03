# Tasks

## 1. Implementation

- [x] 1.1 Quick setup without a product and without storage data asks Agama to probe the storage once (`probe` action limited to storage), and preselects a single candidate disk when the disks arrive; verify with app tests (probe, only once, not with a product) and a pty scenario with a mock that lists the disks only after probing

## 2. Integration

- [x] 2.1 Run `cargo fmt --check`, `cargo clippy --all-targets` and `cargo test -p agama-cli`; all pass
