# Proving ground — abm-core

n=1000, seed 42, 300 steps: peak_infected=165, final S=84 I=0 R=916, audit_failures=0, checksum=005201862baddbcf — identical Thor aarch64 / ProArt x86_64. Negative control: p_infect=0 ⇒ only the initial 5 ever recover.

Method: `cargo run --release --example proving` on Thor
(aarch64, cargo 1.100) and ProArt (x86_64), 2026-12-27, plus
`cargo test` (unit + doctest), `cargo clippy --all-targets --
-D warnings`, `cargo fmt --check`. Deterministic seeds throughout;
no wall-clock or network input, so numbers reproduce exactly.
