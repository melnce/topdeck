//! Bot against bot: arena <games> <player> <player> [log|-] [seed], e.g. arena 100 red:20 white:20
use mtg_engine::{bot, defs::*, game::*};
use std::time::Instant;
pub fn deck(path: &str) -> Vec<u16> {
    std::fs::read_to_string(path).unwrap().lines().filter_map(|l| { let (n, r) = l.split_once(' ')?; let n: usize = n.parse().ok()?; let name = r.split(" (").next().unwrap(); Some(vec![db().find(name).unwrap_or_else(|| panic!("unknown card {name}")); n]) }).flatten().collect()
}
/// A player: deck and bot, e.g. red:20, white:q (quick), dimir:v1:20 (first bot version)
struct Pl { deck: Vec<u16>, old: u8, sims: usize, name: String }
fn player(s: &str) -> Pl {
    let dir = std::env::var("DECKS").unwrap_or("decks".into());
    let mut it = s.split(':');
    let d = it.next().unwrap();
    let f = match d { "red" => "mono-red-burn", "white" => "mono-white-lifegain", "jace" => "dimir-jace-control", "dimir" => "dimir-control", "green" => "mono-green-landfall", x => x };
    let rest: Vec<&str> = it.collect();
    Pl { deck: deck(&format!("{dir}/{f}-bo1.txt")), old: if rest.contains(&"v1") { 1 } else { 0 }, sims: rest.last().and_then(|x| x.parse().ok()).unwrap_or(0), name: s.into() }
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let games: usize = a[1].parse().unwrap();
    let ps = [player(&a[2]), player(&a[3])];
    let log = a.get(4).is_some_and(|x| x == "log");
    let seed: u64 = a.get(5).and_then(|x| x.parse().ok()).unwrap_or(0);
    let t = Instant::now();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let tot = std::sync::Mutex::new(([0usize; 3], 0u64, 0usize));
    let jobs = if log { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get()) };
    std::thread::scope(|sc| for _ in 0..jobs { sc.spawn(|| loop {
        let s = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if s >= games { break }
        let mut g = Game::new([&ps[0].deck, &ps[1].deck], s as u64 + 1 + seed, Some((s % 2) as u8), log);
        let mut guard = 0;
        while g.winner.is_none() {
            let x = &ps[g.dec.as_ref().unwrap().player as usize];
            let sd = g.rng ^ s as u64;
            let i = match (x.sims, x.old) { (0, 0) => bot::quick(&mut g), (0, _) => mtg_engine::bot1::quick(&mut g), (n, 0) => bot::think(&g, n, sd).0, (n, _) => mtg_engine::bot1::think(&g, n, sd).0 };
            g.act(i);
            guard += 1;
            assert!(guard < 20000, "game {s} does not end, turn {}", g.turn);
        }
        if log { for l in &g.log { println!("{l}") } }
        let w = g.winner.unwrap();
        let mut t = tot.lock().unwrap();
        t.0[w as usize] += 1; t.1 += g.turn as u64; if w == g.first { t.2 += 1 }
    }); });
    let (w, turns, first) = *tot.lock().unwrap();
    println!("{:>12} {:3}% - {:3}% {:<12} ({} games, {} draws, {:.1} turns, first player {}%, {:.1}s)", ps[0].name, w[0] * 100 / games, w[1] * 100 / games, ps[1].name, games, w[2], turns as f64 / games as f64, first * 100 / games, t.elapsed().as_secs_f64());
}
