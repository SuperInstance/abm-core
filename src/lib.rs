//! Deterministic agent-based modeling (ABM): structure-of-arrays
//! agent storage, synchronous stepping, and per-agent seeded
//! randomness — so a run is a pure function of `(config, seed)` and
//! replays bit-identically on any architecture. The instrument is
//! the SIR epidemic model on a torus; the point is the substrate:
//! conservation audit every step (`S + I + R == N`, checked, not
//! assumed) and a replay checksum.
//!
//! Why synchronous + per-agent RNG: sequential activation with a
//! shared RNG makes results depend on iteration order — the classic
//! ABM reproducibility trap. Here each agent's random draw at step
//! `t` is `hash(seed, agent_id, t)`, so order cannot matter.
//!
//! ```
//! use abm_core::{Config, World};
//! let mut w = World::new(Config { n: 500, ..Config::default() }, 42);
//! for _ in 0..50 { w.step(); }
//! assert_eq!(w.counts().iter().sum::<usize>(), 500);
//! ```

/// splitmix64 finalizer — the per-agent draw function.
pub fn draw(seed: u64, agent: u64, step: u64) -> u64 {
    let mut z =
        seed ^ agent.wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ step.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}
fn unit(seed: u64, agent: u64, step: u64) -> f64 {
    (draw(seed, agent, step) >> 11) as f64 / (1u64 << 53) as f64
}

#[derive(Clone, Copy, Debug)]
pub struct Config {
    pub n: usize,
    /// Torus side length; positions in `[0, size)`.
    pub size: f64,
    /// Infection radius.
    pub radius: f64,
    /// Per-contact-step infection probability given an infected
    /// neighbour inside `radius`.
    pub p_infect: f64,
    /// Steps an agent stays infected before recovering.
    pub infectious_steps: u32,
    /// Initially infected agents.
    pub initial_infected: usize,
    /// Random-walk step length per step.
    pub speed: f64,
}
impl Default for Config {
    fn default() -> Self {
        Config {
            n: 1000,
            size: 100.0,
            radius: 3.0,
            p_infect: 0.25,
            infectious_steps: 14,
            initial_infected: 5,
            speed: 1.0,
        }
    }
}

pub const S: u8 = 0;
pub const I: u8 = 1;
pub const R: u8 = 2;

/// SoA world: parallel arrays, no per-agent allocation.
pub struct World {
    cfg: Config,
    seed: u64,
    pub step_count: u64,
    x: Vec<f64>,
    y: Vec<f64>,
    state: Vec<u8>,
    infected_for: Vec<u32>,
    /// Conservation audit failures observed (must stay 0).
    pub audit_failures: u64,
    pub peak_infected: usize,
}

impl World {
    pub fn new(cfg: Config, seed: u64) -> Self {
        let n = cfg.n;
        let mut x = vec![0.0; n];
        let mut y = vec![0.0; n];
        let mut state = vec![S; n];
        for i in 0..n {
            x[i] = unit(seed, i as u64, u64::MAX) * cfg.size;
            y[i] = unit(seed ^ 0xabcd, i as u64, u64::MAX) * cfg.size;
            if i < cfg.initial_infected {
                state[i] = I;
            }
        }
        World {
            cfg,
            seed,
            step_count: 0,
            x,
            y,
            state,
            infected_for: vec![0; n],
            audit_failures: 0,
            peak_infected: cfg.initial_infected,
        }
    }

    pub fn counts(&self) -> [usize; 3] {
        let mut c = [0usize; 3];
        for &s in &self.state {
            c[s as usize] += 1;
        }
        c
    }

    fn torus_dist2(&self, a: usize, b: usize) -> f64 {
        let mut dx = (self.x[a] - self.x[b]).abs();
        let mut dy = (self.y[a] - self.y[b]).abs();
        if dx > self.cfg.size / 2.0 {
            dx = self.cfg.size - dx;
        }
        if dy > self.cfg.size / 2.0 {
            dy = self.cfg.size - dy;
        }
        dx * dx + dy * dy
    }

    /// One synchronous step: infection and recovery computed from the
    /// state at the start of the step, then movement. O(n^2) neighbour
    /// scan — stated plainly; a spatial grid is the known next step,
    /// and at the proving-ground scale (n=2000) this is milliseconds.
    pub fn step(&mut self) {
        let n = self.cfg.n;
        let t = self.step_count;
        let r2 = self.cfg.radius * self.cfg.radius;
        let mut next = self.state.clone();
        for a in 0..n {
            match self.state[a] {
                S => {
                    let mut exposed = false;
                    for b in 0..n {
                        if self.state[b] == I && self.torus_dist2(a, b) <= r2 {
                            exposed = true;
                            break;
                        }
                    }
                    if exposed && unit(self.seed, a as u64, t) < self.cfg.p_infect {
                        next[a] = I;
                    }
                }
                I => {
                    self.infected_for[a] += 1;
                    if self.infected_for[a] >= self.cfg.infectious_steps {
                        next[a] = R;
                    }
                }
                _ => {}
            }
        }
        self.state = next;
        for a in 0..n {
            let ang = unit(self.seed ^ 0x1234, a as u64, t) * std::f64::consts::TAU;
            self.x[a] = (self.x[a] + ang.cos() * self.cfg.speed).rem_euclid(self.cfg.size);
            self.y[a] = (self.y[a] + ang.sin() * self.cfg.speed).rem_euclid(self.cfg.size);
        }
        self.step_count += 1;
        let c = self.counts();
        if c.iter().sum::<usize>() != n {
            self.audit_failures += 1;
        }
        self.peak_infected = self.peak_infected.max(c[1]);
    }

    /// FNV-1a over quantized positions and states — replay identity.
    pub fn checksum(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut mix = |b: u8| {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        };
        for a in 0..self.cfg.n {
            mix(self.state[a]);
            ((self.x[a] * 1e6) as i64)
                .to_le_bytes()
                .iter()
                .for_each(|b| mix(*b));
            ((self.y[a] * 1e6) as i64)
                .to_le_bytes()
                .iter()
                .for_each(|b| mix(*b));
        }
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conservation_every_step() {
        let mut w = World::new(Config::default(), 1);
        for _ in 0..100 {
            w.step();
            assert_eq!(w.counts().iter().sum::<usize>(), 1000);
        }
        assert_eq!(w.audit_failures, 0);
    }

    #[test]
    fn replay_is_bit_identical_and_seed_sensitive() {
        let run = |seed| {
            let mut w = World::new(
                Config {
                    n: 300,
                    ..Default::default()
                },
                seed,
            );
            for _ in 0..60 {
                w.step();
            }
            (w.checksum(), w.counts())
        };
        assert_eq!(run(42), run(42));
        assert_ne!(run(42).0, run(43).0);
    }

    #[test]
    fn no_infection_without_transmission() {
        let cfg = Config {
            p_infect: 0.0,
            ..Default::default()
        };
        let mut w = World::new(cfg, 3);
        for _ in 0..40 {
            w.step();
        }
        let c = w.counts();
        assert_eq!(c[2], 5, "only the initial five recover");
        assert_eq!(c[1], 0);
    }

    #[test]
    fn epidemic_takes_off_at_default_parameters() {
        let mut w = World::new(Config::default(), 42);
        for _ in 0..300 {
            w.step();
        }
        assert!(w.peak_infected > 50, "peak {}", w.peak_infected);
        assert_eq!(w.counts()[1], 0, "burns out");
    }
}
