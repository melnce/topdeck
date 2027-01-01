//! Start a game from a given position.
use crate::defs::*;
use crate::game::*;
use serde_json::Value;

/// Format in ENGINE_FORMAT.md. Cards named in the scenario are taken out of the deck where possible; the rest is the library.
pub fn start(decks: [&[u16]; 2], seed: u64, sc: &Value) -> Result<Game, String> {
    let mut rest: [Vec<u16>; 2] = [decks[0].to_vec(), decks[1].to_vec()];
    let active = sc["active"].as_u64().unwrap_or(0).min(1) as P;
    let mut want: [Vec<(Zone, u16, Value)>; 2] = [vec![], vec![]];
    for p in 0..2 {
        let pl = &sc["players"][p];
        for (key, z) in [("battlefield", Zone::Battlefield), ("hand", Zone::Hand), ("graveyard", Zone::Graveyard), ("exile", Zone::Exile), ("library", Zone::Library)] {
            for c in pl[key].as_array().into_iter().flatten() {
                let name = c.as_str().or(c["name"].as_str()).ok_or("a card needs a name")?;
                let d = db().find(name).ok_or(format!("unknown card: {name}"))?;
                if let Some(k) = rest[p].iter().position(|x| *x == d) { rest[p].remove(k); }
                want[p].push((z, d, c.clone()));
            }
        }
    }
    let mut g = Game::setup([&rest[0], &rest[1]], seed, Some(active), true);
    g.frames.clear(); g.log.clear();
    let mut attach = vec![];
    for p in 0..2 {
        // put the opening hand back: the scenario says what is in hand
        let h = g.pl[p].hand.clone();
        g.move_many(&h, Zone::Library);
        g.shuffle(p as P);
        let mut perms = vec![];
        // the first card listed under "library" is the top one
        for (z, d, c) in want[p].iter().rev() {
            let id = g.new_obj(*d, p as P, Zone::Gone);
            if *z == Zone::Battlefield { perms.push((id, c)) } else { g.move_to(id, *z) }
        }
        for v in [&mut g.pl[p].hand, &mut g.pl[p].gy, &mut g.pl[p].exile] { v.reverse() }
        perms.reverse();
        let ids: Vec<Id> = perms.iter().map(|x| x.0).collect();
        for (id, c) in perms {
            if let Some(h) = c["attachedTo"].as_u64() { attach.push((id, *ids.get(h as usize).ok_or("attachedTo is out of range")?)); }
            g.move_to(id, Zone::Battlefield);
            let o = g.om(id);
            o.tapped = c["tapped"].as_bool().unwrap_or(false);
            o.sick = c["sick"].as_bool().unwrap_or(false);
            o.prepared = c["prepared"].as_bool().unwrap_or(false);
            o.plus = c["counters"].as_i64().unwrap_or(0) as i16;
            o.damage = c["damage"].as_i64().unwrap_or(0) as i16;
            if let Some(l) = c["loyalty"].as_i64() { o.loyalty = l as i16 }
        }
        let x = &sc["players"][p];
        let pl = &mut g.pl[p];
        pl.life = x["life"].as_i64().unwrap_or(20) as i32;
        pl.lost = x["lostThisTurn"].as_i64().unwrap_or(0) as i32;
        pl.gained = x["gainedThisTurn"].as_i64().unwrap_or(0) as i32;
        pl.descended = false;
        pl.land_plays = if p == active as usize { x["landPlays"].as_i64().unwrap_or(1) as i32 } else { 0 };
    }
    for (a, h) in attach { g.om(a).attached = h }
    g.pending.clear(); g.returns.clear(); g.evs.clear();
    g.nonland_left = false;
    g.turn = sc["turn"].as_u64().unwrap_or(5) as u16;
    g.active = active;
    g.step = match sc["step"].as_str().unwrap_or("main1") { "upkeep" => Step::Upkeep, "draw" => Step::Draw, "main1" => Step::Main1, "attackers" => Step::Attackers, "main2" => Step::Main2, "end" => Step::End, s => return Err(format!("can't start in step {s}")) };
    // the turn-based part of a step still happens in steps before the main phase and in combat
    g.begun = matches!(g.step, Step::Main1 | Step::Main2);
    g.passes = 0; g.prio = active; g.dirty = true;
    g.run();
    Ok(g)
}
