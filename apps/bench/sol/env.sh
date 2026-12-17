# Sourced by every bench job. B is the bench scratch folder; the Rust toolchain and crates live under it.
export B=/scratch/$USER/bench-sparky
export RUSTUP_HOME=$B/rust/rustup CARGO_HOME=$B/rust/cargo PATH=$B/rust/cargo/bin:$PATH
export CARGO_NET_OFFLINE=true
module load gcc/12.5.0 cmake/3.30.2 >/dev/null 2>&1 || true
