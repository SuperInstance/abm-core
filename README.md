# abm-core

**Deterministic agent-based modeling with conservation audit.** Zero dependencies, MIT, edition 2021.

Structure-of-arrays agent storage, synchronous stepping, per-agent seeded randomness (`hash(seed, agent, step)`): a run is a pure function of (config, seed) and replays bit-identically on any architecture. The instrument is SIR on a torus; the substrate is the point — conservation `S+I+R == N` audited every step, replay checksum included.

## Why this exists (documented absence)

TRENDING-SCOUT #25 (2026-12-27): Julia Agents.jl / Python Mesa class; Rust has `krabmaga` (22.7k downloads) but the gap is determinism/ergonomics — sequential activation with a shared RNG makes classic ABM results order-dependent. Name `abm-core` 404 crates.io + GitHub 2026-12-27.

## Use

```rust
use abm_core::{Config, World};
let mut w = World::new(Config::default(), 42);
for _ in 0..300 { w.step(); }
println!("peak {} checksum {:016x}", w.peak_infected, w.checksum());
```

Full API in the crate docs (`cargo doc`); runnable proving ground in
`examples/proving.rs`.

## Near-miss routing — when this is the wrong crate

- Want ODE compartment models? Sibling `system-dynamics-core` — ABM is for heterogeneity and space.
- Want discrete-event queues? Sibling `discrete-event-core`.
- Want GPU/parallel stepping? Not here; synchronous semantics are chosen so parallelism *could* be added without changing results.

## What it goes with

`system-dynamics-core` (aggregate dual), `sensitivity-uq` (parameter sweeps over seeds), `dst-core` (deterministic simulation testing).

## Honest limitations

O(n²) neighbour scan, stated plainly — fine to n≈2000, a spatial grid is the known next step. One model (SIR); the substrate (SoA + per-agent draws + audit) is the reusable part. Positions are f64; checksum quantizes to 1e-6.

## Proving ground (measured, not claimed)

n=1000, seed 42, 300 steps: peak_infected=165, final S=84 I=0 R=916, audit_failures=0, checksum=005201862baddbcf — identical Thor aarch64 / ProArt x86_64. Negative control: p_infect=0 ⇒ only the initial 5 ever recover.

Reproduce: `cargo run --release --example proving`. Numbers above are
from that command on Thor (aarch64) and ProArt (x86_64), 2026-12-27;
checksums identical across architectures where printed.

## Help improve it

The limitations list is the roadmap, in order. Issues/PRs welcome —
especially a failing case for the contract in `CONTRACT.md`: a
counterexample is worth more than a feature. If you build on this,
the synergy notes in SuperInstance/synergy-brainstorming record how
it composes with the certificates-and-honesty family.

## License

MIT. Not yet on crates.io at first push; the publish sequencer owns
registry publication and the manifest version will match the
registry when it lands.
