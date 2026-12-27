use abm_core::*;
fn main() {
    let mut w = World::new(Config::default(), 42);
    for t in 0..=300 {
        if t % 50 == 0 {
            let c = w.counts();
            println!("t={t} S={} I={} R={}", c[0], c[1], c[2]);
        }
        if t < 300 {
            w.step();
        }
    }
    println!(
        "peak_infected={} audit_failures={} checksum={:016x}",
        w.peak_infected,
        w.audit_failures,
        w.checksum()
    );
}
