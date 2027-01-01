//! First version of the bot, kept to measure the new one against.
//! Test bots. `quick` plays by simple rules. `think` tries each option in many short simulated games
//! played by `quick`, with the cards it can't see dealt at random, and takes the best on average.
use crate::defs::*;
use crate::game::*;

fn value(g: &Game, i: Id) -> f32 {
    let (o, c, d) = (g.o(i), g.ch(i), g.d(i));
    if c.is(CREATURE) {
        let mut v = 1.0 + c.p.max(0) as f32 * 1.1 + c.t.max(0) as f32 * 0.6;
        if c.has(FLYING) { v += 0.4 * c.p.max(0) as f32 + 0.3 }
        if c.has(LIFELINK) { v += 0.5 * c.p.max(0) as f32 }
        v + 0.7 * (d.trigs.len() + d.statics.len() + d.acts.len() + d.dmg_mod.is_some() as usize) as f32
    } else if c.is(LAND) { 0.6 } else if c.is(PLANESWALKER) { 0.7 * o.loyalty as f32 } else { 2.5 }
}
/// Chance-like score from 0 to 1 for player p.
pub fn eval(g: &Game, p: P) -> f32 {
    if let Some(w) = g.winner { return if w == p { 1.0 } else if w == 2 { 0.5 } else { 0.0 } }
    let side = |q: P| -> f32 {
        let pl = g.p(q);
        let board: f32 = g.bf.iter().filter(|i| g.o(**i).ctrl == q).map(|i| value(g, *i)).sum();
        let life = pl.life.max(0) as f32;
        board + pl.hand.len() as f32 * 1.6 + life.min(10.0) * 0.9 + (life - 10.0).max(0.0) * 0.35
    };
    let d = side(p) - side(1 - p);
    0.05 + 0.9 / (1.0 + (-d / 7.0).exp())
}

/// The mana value of each option's damage isn't known to the engine, so burn is judged at this size.
const BURN: i32 = 3;

pub fn quick(g: &mut Game) -> usize {
    let d = g.dec.clone().unwrap();
    let p = d.player;
    let jitter = |g: &mut Game| (g.rand() % 1000) as f32 / 1000.0;
    let best = |g: &mut Game, f: &dyn Fn(&Game, &Opt) -> f32, j: f32| {
        let mut b = (f32::MIN, 0);
        for (i, o) in d.opts.iter().enumerate() { let s = f(g, o) + jitter(g) * j; if s > b.0 { b = (s, i) } }
        b.1
    };
    let lands = |g: &Game| g.bf.iter().filter(|i| g.o(**i).ctrl == p && g.ch(**i).is(LAND)).count();
    match d.kind {
        DK::Mulligan => {
            let h = &g.p(p).hand;
            let l = h.iter().filter(|c| g.d(**c).is(LAND)).count();
            let taken = match g.frames.last() { Some(Frame::Mull { taken, .. }) => *taken, _ => 0 };
            let keep = (2..=5).contains(&l) || (l == 1 && taken == 0 && h.iter().filter(|c| !g.d(**c).is(LAND) && g.d(**c).cost.mv() <= 1).count() >= 5) || taken >= 2;
            d.opts.iter().position(|o| (o.ty == OT::Keep) == keep).unwrap()
        }
        DK::Priority => best(g, &|g, o| match o.ty {
            OT::PlayLand => 100.0,
            OT::Cast => {
                let f = &db().cards[g.face(o.card, o.via) as usize];
                let base = if f.is(CREATURE) { 60.0 + f.cost.mv() as f32 } else if f.is(PERMANENT) { 50.0 } else if f.name == "Flashback" { if g.p(p).gy.iter().any(|c| g.d(*c).is(INSTANT | SORCERY)) { 32.0 } else { 0.0 } } else { 40.0 };
                match o.via { Via::PlotAction => 15.0, Via::Warp => 45.0, Via::Adventure => if lands(g) >= 4 { 30.0 } else { 0.0 }, _ => base }
            }
            OT::Activate => 35.0,
            OT::Pass => 20.0,
            _ => -100.0,
        }, 25.0),
        DK::Target => best(g, &|g, o| match (o.ty, o.tgt) {
            (OT::Target, Some(Tgt::Player(q))) => if q == p { -50.0 } else if g.p(q).life <= 6 { 30.0 } else { 4.0 },
            (OT::Target, Some(Tgt::Obj(i, _))) => {
                let ob = g.o(i);
                if ob.zone == Zone::Graveyard { return 5.0 - g.d(i).cost.mv() as f32 }
                let v = value(g, i);
                if ob.ctrl == p { v } else if g.ch(i).is(CREATURE) && d.opts.iter().any(|x| matches!(x.tgt, Some(Tgt::Player(_)))) {
                    if (g.ch(i).t - ob.damage) as i32 <= BURN { v + 1.0 } else { -3.0 }
                } else { v }
            }
            _ => 0.0,
        }, 3.0),
        DK::Mode => best(g, &|g, o| {
            if d.prompt == "Scry" || d.prompt == "Surveil" {
                let l = lands(g);
                let land = g.d(o.card).is(LAND);
                let bad = if land { l >= 4 } else { l < 2 };
                return if (o.n == 1) == bad { 1.0 } else { 0.0 };
            }
            o.n as f32
        }, 0.1),
        DK::ChooseCard => best(g, &|g, o| {
            let c = o.card;
            if c == NONE { return 0.0 }
            match g.o(c).zone {
                Zone::Hand => if g.d(c).is(LAND) { if lands(g) >= 4 { 10.0 } else { -5.0 } } else { g.d(c).cost.mv() as f32 },
                Zone::Battlefield if g.o(c).ctrl == p => value(g, c),
                Zone::Library => { // scry and surveil above 1
                    let land = g.d(c).is(LAND);
                    if d.prompt.starts_with("Put back") { return if land == (lands(g) < 4) { 0.0 } else { 1.0 } }
                    if if land { lands(g) >= 4 } else { lands(g) < 2 } { 1.0 } else { -1.0 }
                }
                _ => { let k = (g.ch(c).t - g.o(c).damage) as i32; if o.n == k { value(g, c) } else if o.n > k { value(g, c) - 0.2 * (o.n - k) as f32 } else { -9.0 + o.n as f32 * 0.1 } }
            }
        }, 0.1),
        DK::Attackers => {
            let foe = 1 - p;
            let blockers: Vec<Id> = g.creatures(foe).filter(|b| !g.o(*b).tapped).collect();
            let total: i32 = g.creatures(p).filter(|i| g.can_attack(*i) || g.o(*i).attacking.is_some()).map(|i| g.ch(i).p as i32).sum();
            let all_in = total - blockers.len() as i32 * 2 >= g.p(foe).life;
            best(g, &|g, o| match o.ty {
                OT::Done => 0.0,
                OT::Attack => {
                    let (i, c) = (o.card, g.ch(o.card));
                    if c.p <= 0 { return -9.0 }
                    let can: Vec<Id> = blockers.iter().copied().filter(|b| g.can_block(*b, i)).collect();
                    let eff = if c.has(MENACE) && can.len() < 2 { &[][..] } else { &can[..] };
                    let dies = eff.iter().any(|b| g.ch(*b).p >= c.t);
                    let kills = eff.iter().all(|b| g.ch(*b).t <= c.p);
                    let walker = if let Some(Tgt::Obj(w, _)) = o.tgt { if (g.o(w).loyalty) <= c.p { 0.5 } else { -1.0 } } else { 0.0 };
                    walker + if eff.is_empty() { 3.0 } else if all_in { 2.5 } else if !dies { 2.0 } else if kills { 0.3 } else { -2.0 }
                }
                _ => -99.0,
            }, 0.8)
        }
        DK::Blockers => {
            let inc: i32 = g.attackers().filter(|x| !g.bf.iter().any(|b| g.o(*b).blocking == *x)).map(|x| g.ch(x).p as i32).sum();
            let life = g.p(p).life;
            best(g, &|g, o| match o.ty {
                OT::Done => 0.0,
                OT::Block => {
                    let Some(Tgt::Obj(x, _)) = o.tgt else { return -99.0 };
                    let (a, b) = (g.ch(x), g.ch(o.card));
                    let on = g.bf.iter().filter(|q| g.o(**q).blocking == x).count();
                    if a.has(MENACE) {
                        let free = d.opts.iter().filter(|q| q.ty == OT::Block && q.tgt == o.tgt).count();
                        if on == 1 { return 50.0 }
                        if on > 1 || inc < life || free < 2 { return -5.0 }
                    } else if on > 0 { return -3.0 }
                    let dies = a.p >= b.t - g.o(o.card).damage;
                    let kills = b.p >= a.t - g.o(x).damage;
                    let (va, vb) = (value(g, x), value(g, o.card));
                    (if kills && !dies { 3.0 } else if kills { 1.0 + va - vb } else if !dies { 1.5 } else { -vb }) + if inc >= life { 20.0 + a.p as f32 } else if inc * 2 >= life { 2.0 } else { 0.0 }
                }
                // only reached when a lone blocker on a menace creature has to be taken back
                _ => if d.opts.iter().any(|x| x.ty == OT::Done) { -99.0 } else { -1.0 },
            }, 0.8)
        }
    }
}

/// Deals the cards `p` can't see at random: the other hand, and both libraries.
/// Cards the bot is looking at right now (scry, search) keep their place.
pub fn shuffle_unknown(g: &mut Game, p: P) {
    let f = 1 - p as usize;
    let mut known: Vec<Id> = vec![];
    if let Some(d) = &g.dec { known.push(d.src); known.extend(d.opts.iter().map(|o| o.card)) }
    if let Some(Frame::Res { ctx, .. }) = g.frames.last() { known.extend(ctx.mem.iter().filter_map(|t| g.same(*t))) }
    known.retain(|i| *i != NONE && matches!(g.o(*i).zone, Zone::Library | Zone::Hand));
    let split = |v: Vec<Id>| -> (Vec<Id>, Vec<Id>) { v.into_iter().partition(|i| known.contains(i)) };
    let (hk, hu) = split(std::mem::take(&mut g.pl[f].hand));
    let (lk, lu) = split(std::mem::take(&mut g.pl[f].lib));
    let n = hu.len();
    let mut v = [hu, lu].concat();
    // sorted first, so the real order can't influence the guess in any way
    v.sort_unstable();
    g.shuffle_vec(&mut v);
    let lib = v.split_off(n);
    for &i in &v { g.om(i).zone = Zone::Hand }
    for &i in &lib { g.om(i).zone = Zone::Library }
    g.pl[f].hand = [hk, v].concat();
    g.pl[f].lib = [lib, lk].concat();
    let (k, mut u) = split(std::mem::take(&mut g.pl[p as usize].lib));
    u.sort_unstable();
    g.shuffle_vec(&mut u);
    g.pl[p as usize].lib = [u, k].concat();
}

pub fn rollout(g: &mut Game, p: P, turns: u16) -> f32 {
    let end = g.turn + turns;
    let mut guard = 0;
    while g.winner.is_none() && g.turn < end && guard < 600 { guard += 1; let i = quick(g); g.act(i) }
    // a faster win is better, and so is a slower loss
    let late = (g.turn + turns - end) as f32 * 0.01;
    let e = eval(g, p);
    if g.winner.is_some() { e + (0.5 - e) * late } else { e }
}

/// `sims`: simulated games per option. Returns the option and its average score.
pub fn think(g: &Game, sims: usize, seed: u64) -> (usize, f32) { let s = scores(g, sims, seed); s.into_iter().fold((0, -1.0), |b, x| if x.1 > b.1 { x } else { b }) }
pub fn scores(g: &Game, sims: usize, seed: u64) -> Vec<(usize, f32)> {
    let d = g.dec.as_ref().unwrap();
    let mut idx: Vec<usize> = (0..d.opts.len()).filter(|i| !matches!(d.opts[*i].ty, OT::Mana | OT::Unattack | OT::Unblock)).collect();
    if idx.is_empty() { idx = (0..d.opts.len()).collect() }
    if d.kind == DK::Blockers {
        // finish a menace block that has been started before anything else
        if let Some(x) = g.attackers().find(|x| g.ch(*x).has(MENACE) && g.bf.iter().filter(|b| g.o(**b).blocking == *x).count() == 1) {
            let fin: Vec<usize> = idx.iter().copied().filter(|i| d.opts[*i].ty == OT::Block && d.opts[*i].tgt == Some(g.tgt(x))).collect();
            if !fin.is_empty() { idx = fin } else { idx = (0..d.opts.len()).filter(|i| d.opts[*i].ty == OT::Unblock).collect() }
        }
    }
    // the same card twice in hand is one choice
    let mut seen = vec![];
    idx.retain(|i| {
        let o = d.opts[*i];
        if o.card == NONE || g.o(o.card).zone != Zone::Hand { return true }
        let k = (g.o(o.card).def, o.ty as u8, o.via, o.n);
        if seen.contains(&k) { false } else { seen.push(k); true }
    });
    if idx.len() == 1 && sims < 2 { return vec![(idx[0], 0.5)] }
    let mut tot = vec![0f32; idx.len()];
    for s in 0..sims {
        let mut base = g.clone();
        base.rec = false; base.log = vec![]; base.evs = vec![]; base.full_control = [false; 2];
        base.rng = (seed ^ (s as u64 + 1).wrapping_mul(0x9E3779B97F4A7C15)) | 1;
        for _ in 0..4 { base.rand(); }
        // every option meets the same hidden cards, which makes the comparison fairer
        shuffle_unknown(&mut base, d.player);
        for (k, &i) in idx.iter().enumerate() {
            let mut h = base.clone();
            h.act(i);
            tot[k] += rollout(&mut h, d.player, 5);
        }
    }
    idx.into_iter().zip(tot).map(|(i, t)| (i, t / sims as f32)).collect()
}
