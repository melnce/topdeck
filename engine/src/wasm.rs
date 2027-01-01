//! The browser side: one JSON command in, one JSON answer out.
use crate::{bot, defs::*, game::*, scenario, view};
use serde_json::{json, Value};
use std::cell::RefCell;

type Stops = [[u16; 2]; 2];
fn stops(v: &Value) -> Option<Stops> { let n = |i: usize| v[i].as_u64().map(|x| x as u16); Some([[n(0)?, n(1)?], [n(2)?, n(3)?]]) }
fn set_stops(g: &mut Game, v: &Value, k: usize) { for x in v.as_array().into_iter().flatten() { if x[0].as_u64() == Some(k as u64) { if let Some(m) = stops(&x[1]) { g.stops = m } } } }
struct Session { g: Game, past: Vec<Game>, snaps: Vec<(Game, usize)>, /// each choice, with full control as it was at that moment
    acts: Vec<(usize, [bool; 2], Stops)>, start: Value }
thread_local! { static S: RefCell<Vec<Option<Session>>> = const { RefCell::new(vec![]) }; static OUT: RefCell<Vec<u8>> = const { RefCell::new(vec![]) }; }

pub fn parse_deck(text: &str) -> Result<Vec<u16>, String> {
    let mut v = vec![];
    for l in text.lines() {
        let l = l.trim();
        let Some((n, r)) = l.split_once(' ') else { continue };
        let Ok(n) = n.parse::<usize>() else { continue };
        let name = r.split(" (").next().unwrap().trim();
        let d = db().find(name).ok_or(format!("unknown card: {name}"))?;
        v.extend(std::iter::repeat(d).take(n));
    }
    if v.len() < 7 { Err("a deck needs at least 7 cards".into()) } else { Ok(v) }
}
pub const DECKS: [(&str, &str, &str, &str); 5] = [
    ("mono-red-burn", "Mono-Red Burn", "R", include_str!("../decks/mono-red-burn-bo1.txt")),
    ("mono-white-lifegain", "Mono-White Lifegain", "W", include_str!("../decks/mono-white-lifegain-bo1.txt")),
    ("dimir-jace-control", "Dimir Jace Control", "UB", include_str!("../decks/dimir-jace-control-bo1.txt")),
    ("dimir-control", "Dimir Control", "UB", include_str!("../decks/dimir-control-bo1.txt")),
    ("mono-green-landfall", "Mono-Green Landfall", "G", include_str!("../decks/mono-green-landfall-bo1.txt")),
];
fn deck_of(v: &Value) -> Result<Vec<u16>, String> {
    let s = v.as_str().ok_or("a deck is an id or a decklist text")?;
    parse_deck(DECKS.iter().find(|d| d.0 == s).map_or(s, |d| d.3))
}
fn start(c: &Value) -> Result<Game, String> {
    let d = [deck_of(&c["decks"][0])?, deck_of(&c["decks"][1])?];
    let seed = c["seed"].as_u64().unwrap_or(1);
    let mut g = if c["scenario"].is_object() { scenario::start([&d[0], &d[1]], seed, &c["scenario"])? } else { { let mut g = Game::setup_with([&d[0], &d[1]], seed, c["first"].as_u64().map(|x| x as u8), true, if c["smoothHands"].as_bool() == Some(true) { 2 } else { 1 }); g.run(); g } };
    for p in 0..2 { if let Some(f) = c["fullControl"][p].as_bool() { g.full_control[p] = f } }
    Ok(g)
}

/// Full control of both seats as one number, for saves.
fn to_bits(f: [bool; 2]) -> u8 { f[0] as u8 | (f[1] as u8) << 1 }
fn bits(v: &Value) -> Option<[bool; 2]> { v.as_u64().map(|b| [b & 1 != 0, b & 2 != 0]) }

pub fn command(c: &Value) -> Result<Value, String> {
    let op = c["op"].as_str().unwrap_or("");
    match op {
        "cards" => return Ok(view::cards()),
        "decks" => return Ok(json!(DECKS.iter().map(|d| {
            let mut l: Vec<Value> = vec![];
            for x in d.3.lines() { if let Some((n, r)) = x.split_once(' ') { if let Ok(n) = n.parse::<u32>() { l.push(json!({"name":r.split(" (").next().unwrap(),"count":n})) } } }
            json!({"id":d.0,"name":d.1,"colors":d.2.chars().map(|c| c.to_string()).collect::<Vec<_>>(),"cards":l})
        }).collect::<Vec<_>>())),
        "new" => {
            let mut g = start(c)?;
            let mut acts = vec![];
            for (k, a) in c["actions"].as_array().into_iter().flatten().enumerate() {
                if let Some(f) = bits(&c["controls"][k]) { g.full_control = f }
                for x in c["stops"].as_array().into_iter().flatten() { if x[0].as_u64() == Some(k as u64) { if let Some(m) = stops(&x[1]) { g.stops = m } } }
                let i = a.as_u64().unwrap_or(u64::MAX) as usize;
                if g.dec.as_ref().map_or(true, |d| i >= d.opts.len()) { return Err("the saved game doesn't fit this engine version".into()) }
                g.evs.clear();
                set_stops(&mut g, &c["stops"], k);
                acts.push((i, g.full_control, g.stops));
                g.act(i);
            }
            if let Some(f) = bits(&c["controlNow"]) { g.full_control = f }
            set_stops(&mut g, &c["stops"], acts.len());
            return S.with(|s| { let mut s = s.borrow_mut(); s.push(Some(Session { g, past: vec![], snaps: vec![], acts, start: c.clone() })); Ok(json!(s.len() - 1)) });
        }
        _ => {}
    }
    S.with(|s| {
        let mut s = s.borrow_mut();
        let h = c["game"].as_u64().unwrap_or(u64::MAX) as usize;
        let slot = s.get_mut(h).ok_or("no such game")?;
        if op == "free" { *slot = None; return Ok(Value::Null) }
        let x = slot.as_mut().ok_or("no such game")?;
        let seat = c["seat"].as_i64().unwrap_or(-1) as i32;
        Ok(match op {
            "view" => x.g.view(seat),
            "events" => x.g.events(0, seat),
            "act" => {
                let i = c["i"].as_u64().unwrap_or(u64::MAX) as usize;
                let n = x.g.dec.as_ref().ok_or("the game is over")?.opts.len();
                if i >= n { return Err(format!("option {i} doesn't exist, there are {n}")) }
                let before = x.g.clone();
                x.past.push(before);
                if x.past.len() > 400 { x.past.remove(0); }
                x.g.evs.clear();
                x.acts.push((i, x.g.full_control, x.g.stops));
                x.g.act(i);
                x.g.events(0, seat)
            }
            "undo" => match x.past.pop() { Some(g) => { let f = (x.g.full_control, x.g.stops); x.g = g; (x.g.full_control, x.g.stops) = f; x.g.evs.clear(); x.acts.pop(); json!(true) } None => json!(false) },
            "snapshot" => { x.snaps.push((x.g.clone(), x.acts.len())); json!(x.snaps.len() - 1) }
            "restore" => {
                let (g, n) = x.snaps.get(c["token"].as_u64().unwrap_or(u64::MAX) as usize).ok_or("no such snapshot")?;
                if *n > x.acts.len() { return Err("that snapshot is ahead of the current game".into()) }
                let f = (x.g.full_control, x.g.stops);
                x.g = g.clone(); (x.g.full_control, x.g.stops) = f; x.g.evs.clear();
                while x.acts.len() > *n { x.acts.pop(); x.past.pop(); }
                json!(true)
            }
            "why" => json!(x.g.why(c["card"].as_u64().unwrap_or(u64::MAX) as usize, seat as u8)),
            "save" => { let mut v = x.start.clone(); v["actions"] = json!(x.acts.iter().map(|a| a.0).collect::<Vec<_>>());
                v["controls"] = json!(x.acts.iter().map(|a| to_bits(a.1)).collect::<Vec<_>>());
                v["controlNow"] = json!(to_bits(x.g.full_control));
                // stops: only where they changed, as [choice number, masks]
                let (mut l, mut old) = (vec![], [DEFAULT_STOPS; 2]);
                for (k, m) in x.acts.iter().map(|a| a.2).chain([x.g.stops]).enumerate() { if m != old { l.push(json!([k, [m[0][0], m[0][1], m[1][0], m[1][1]]])); old = m } }
                v["stops"] = json!(l); v }
            "stops" => {
                let m = |k: &str| -> Result<u16, String> { c[k].as_array().into_iter().flatten().try_fold(0, |a, n| Ok(a | 1 << Step::ALL.iter().find(|s| Some(s.name()) == n.as_str()).ok_or(format!("no step called {n}"))?.to_owned() as u16)) };
                x.g.stops[(seat & 1) as usize] = [m("own")?, m("other")?]; Value::Null
            }
            "control" => { x.g.full_control[(seat & 1) as usize] = c["on"].as_bool().unwrap_or(false); Value::Null }
            "bot" | "analyze" => {
                let d = x.g.dec.as_ref().ok_or("the game is over")?;
                let sims = c["sims"].as_u64().unwrap_or(40) as usize;
                let seed = x.g.rng ^ x.acts.len() as u64;
                if op == "analyze" { json!(bot::scores(&x.g, sims.max(1), seed).into_iter().map(|(i, s)| json!({"i":i,"label":x.g.label(d, &d.opts[i]),"score":(s * 1000.0).round() / 1000.0})).collect::<Vec<_>>()) }
                else if sims == 0 { let mut g = x.g.clone(); json!(bot::quick(&mut g)) }
                else { json!(bot::think(&x.g, sims, seed).0) }
            }
            _ => return Err(format!("unknown command {op}")),
        })
    })
}

#[no_mangle]
pub extern "C" fn mtg_alloc(n: usize) -> *mut u8 { let mut v = Vec::<u8>::with_capacity(n.max(1)); let p = v.as_mut_ptr(); std::mem::forget(v); p }
/// Takes over the buffer from mtg_alloc. The answer is at mtg_out(), with the returned length.
/// # Safety
/// `p` must come from `mtg_alloc(n)` with n bytes written.
#[no_mangle]
pub unsafe extern "C" fn mtg_call(p: *mut u8, n: usize) -> usize {
    let b = Vec::from_raw_parts(p, n, n.max(1));
    let r = serde_json::from_slice::<Value>(&b).map_err(|e| e.to_string()).and_then(|c| command(&c));
    let v = match r { Ok(v) => json!({"ok":v}), Err(e) => json!({"error":e}) };
    OUT.with(|o| { *o.borrow_mut() = serde_json::to_vec(&v).unwrap(); o.borrow().len() })
}
#[no_mangle]
pub extern "C" fn mtg_out() -> *const u8 { OUT.with(|o| o.borrow().as_ptr()) }
