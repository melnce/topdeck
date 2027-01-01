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
/// How good it is to make this creature bigger now: it can attack, tramples, or doubles its counters.
fn grow(g: &Game, i: Id) -> f32 {
    let c = g.ch(i);
    if !c.is(CREATURE) { return 0.0 }
    (if g.active == g.o(i).ctrl && g.can_attack(i) { 4.0 } else { 0.0 }) + (if c.has(TRAMPLE) { 2.0 } else { 0.0 }) + if g.d(i).enters_counters > 0 { 4.0 } else { 0.0 }
}
/// Does this card get better with each land that enters?
fn landfall(g: &Game, i: Id) -> bool { let d = g.d(i); d.top_birds || d.landfall }
/// Chance-like score from 0 to 1 for player p.
pub fn eval(g: &Game, p: P) -> f32 {
    if let Some(w) = g.winner { return if w == p { 1.0 } else if w == 2 { 0.5 } else { 0.0 } }
    let side = |q: P| -> f32 {
        let pl = g.p(q);
        let board: f32 = g.bf.iter().filter(|i| g.o(**i).ctrl == q).map(|i| value(g, *i)).sum();
        let life = pl.life.max(0) as f32;
        // life matters a lot when it is low and little when it is high
        board + pl.hand.len() as f32 * 1.7 + life.min(8.0) * 1.1 + (life - 8.0).clamp(0.0, 12.0) * 0.4 + (life - 20.0).max(0.0) * 0.15
    };
    let d = side(p) - side(1 - p);
    0.05 + 0.9 / (1.0 + (-d / 7.0).exp())
}

fn lands(g: &Game, p: P) -> usize { g.bf.iter().filter(|i| g.o(**i).ctrl == p && g.ch(**i).is(LAND)).count() }
/// Extra damage each burn spell of p does (Tomik).
fn burn_bonus(g: &Game, p: P) -> i32 { g.bf.iter().filter(|i| g.o(**i).ctrl == p && g.d(**i).dmg_mod.is_some()).count() as i32 }
/// Damage to the face p can still do this turn with burn in hand, counting mana.
fn burn_reach(g: &Game, p: P) -> i32 {
    let mut mana = g.bf.iter().filter(|i| g.o(**i).ctrl == p && !g.o(**i).tapped && !g.d(**i).mana.is_empty()).count() as i32;
    let sorc = g.active == p && matches!(g.step, Step::Main1 | Step::Main2);
    let b = burn_bonus(g, p);
    let mut v: Vec<(i32, i32)> = g.p(p).hand.iter().filter_map(|i| { let d = g.d(*i); if !d.is(INSTANT) && !sorc { return None } match d.ai { Ai::Burn(n) | Ai::Face(n) => Some((d.cost.mv().max(1), n + b)), _ => None } }).collect();
    for i in &g.bf { let o = g.o(*i); if sorc && o.ctrl == p && o.prepared { v.push((1, 1 + b)) } }
    v.sort_by(|a, b| (b.1 * a.0).cmp(&(a.1 * b.0)));
    let mut t = 0;
    for (c, n) in v { if c <= mana { mana -= c; t += n } }
    t
}
/// Power of attackers that nothing the other player has can block.
fn free_damage(g: &Game, p: P) -> i32 {
    let bl: Vec<Id> = g.creatures(1 - p).filter(|b| !g.o(*b).tapped).collect();
    g.creatures(p).filter(|i| g.can_attack(*i)).filter(|i| { let n = bl.iter().filter(|b| g.can_block(**b, *i)).count(); n == 0 || (n < 2 && g.ch(*i).has(MENACE)) }).map(|i| g.ch(i).p as i32).sum()
}
fn can_win_now(g: &Game, p: P) -> bool {
    let att = if g.active == p && g.step <= Step::Main1 { free_damage(g, p) } else { 0 };
    let burn = burn_reach(g, p);
    burn + att + if att > 0 && burn > 0 { barbs_bonus(g, p) } else { 0 } >= g.p(1 - p).life
}
/// Master of Barbs: each burn spell makes every creature that gets through hit for one more.
fn barbs_bonus(g: &Game, p: P) -> i32 {
    let m = g.bf.iter().filter(|i| g.o(**i).ctrl == p && g.d(**i).name == "Master of Barbs").count() as i32;
    if m == 0 { return 0 }
    let mana = lands(g, p) as i32;
    let burns = g.p(p).hand.iter().filter(|i| matches!(g.d(**i).ai, Ai::Burn(_) | Ai::Face(_))).count() as i32 + g.bf.iter().filter(|i| g.o(**i).ctrl == p && g.o(**i).prepared).count() as i32;
    let bl: Vec<Id> = g.creatures(1 - p).filter(|b| !g.o(*b).tapped).collect();
    let free = g.creatures(p).filter(|i| g.can_attack(*i) && { let n = bl.iter().filter(|b| g.can_block(**b, *i)).count(); n == 0 || (n < 2 && g.ch(*i).has(MENACE)) }).count() as i32;
    m * burns.min(mana) * free
}
/// Best creature of the other player that n damage would kill.
fn best_kill(g: &Game, p: P, n: i32) -> f32 {
    let n = n + burn_bonus(g, p);
    g.creatures(1 - p).filter(|i| (g.ch(*i).t - g.o(*i).damage) as i32 <= n).map(|i| value(g, i)).fold(0.0, f32::max)
}

fn cast_score(g: &Game, p: P, o: &Opt) -> f32 {
    let f = &db().cards[g.face(o.card, o.via) as usize];
    let foe = 1 - p;
    let mine = g.active == p;
    let main = mine && g.stack.is_empty();
    let reply = g.stack.last().is_some_and(|s| s.ctx.you == foe);
    let late = !mine && matches!(g.step, Step::End);
    let big = g.creatures(foe).map(|i| value(g, i)).fold(0.0, f32::max);
    match o.via { Via::PlotAction => return if lands(g, p) == 2 || g.p(foe).hand.len() > 9 { 55.0 } else { 15.0 }, Via::Warp => return 45.0, Via::Adventure if f.ai == Ai::None => return if lands(g, p) >= 4 { 30.0 } else { 0.0 }, _ => {} }
    // spells before the attack make these attackers bigger
    let hot = main && g.step == Step::Main1 && g.bf.iter().any(|i| g.o(*i).ctrl == p && g.can_attack(*i) && matches!(g.d(*i).name, "Slickshot Show-Off" | "Tomik, Izzet Sparkmage" | "Master of Barbs"));
    let fast = f.is(INSTANT) || f.kw & FLASH != 0;
    match f.ai {
        Ai::Burn(n) | Ai::Face(n) => {
            if can_win_now(g, p) { return 95.0 }
            let kill = if matches!(f.ai, Ai::Burn(_)) { best_kill(g, p, n) } else { 0.0 };
            let spare = if g.p(foe).life <= 9 { 12.0 } else { 0.0 };
            return if kill >= 2.5 { 42.0 + kill } else if fast && mine && !hot { 12.0 + spare } else { 22.0 + spare + if hot { 15.0 } else { 0.0 } + if late { 12.0 } else { 0.0 } };
        }
        Ai::Counter => {
            if let (true, Some(s)) = (reply, g.stack.last().and_then(|s| s.spell)) { return match g.d(s).ai { Ai::Burn(_) | Ai::Face(_) if g.p(p).life > 8 => 21.0, _ => 42.0 + 4.0 * g.mv(s) as f32 } }
            return if late { 32.0 } else { -20.0 };
        }
        Ai::Kill | Ai::Edict => {
            let any = f.ai == Ai::Edict && g.creatures(foe).count() > 1;
            if big < 2.4 || any { return 8.0 }
            return if !mine && g.stack.is_empty() { 45.0 + big } else if !fast { 40.0 + big } else if mine && g.creatures(p).count() > 0 { 24.0 + big } else { 10.0 };
        }
        Ai::Draw => {
            let dry = lands(g, p) <= 4 && !g.p(p).hand.iter().any(|i| g.d(*i).is(LAND));
            return if late { 60.0 } else if mine && dry && g.step == Step::Main1 { 34.0 } else { 4.0 };
        }
        Ai::Sweep => {
            let v = |q: P| g.creatures(q).map(|i| value(g, i)).sum::<f32>();
            let hit: i32 = g.creatures(foe).map(|i| g.ch(i).p as i32).sum();
            return if v(foe) - v(p) > 5.0 || (hit >= g.p(p).life - 5 && hit > 0) { 85.0 } else { 0.0 };
        }
        Ai::Never => return -50.0,
        Ai::Protect => {
            let hit = reply && g.stack.last().is_some_and(|s| s.ctx.tg.iter().any(|t| g.same(t.1).is_some_and(|i| g.on_bf(i) && g.o(i).ctrl == p && g.ch(i).is(CREATURE))));
            let fight = g.step == Step::Blockers && g.creatures(p).any(|i| g.o(i).attacking.is_some() || g.o(i).blocking != NONE);
            return if hit { 70.0 } else if fight { 22.0 } else { -60.0 };
        }
        Ai::None => {}
    }
    if f.is(CREATURE) { if fast && mine { return 15.0 } return 60.0 + f.cost.mv() as f32 }
    if f.is(PLANESWALKER) { return if g.creatures(foe).count() <= g.creatures(p).count() + 1 { 75.0 } else { 18.0 } }
    if f.is(PERMANENT) { return if f.trigs.iter().any(|t| matches!(t.eff, Eff::ExileUntilLeaves(_))) { if g.bf.iter().any(|i| g.o(*i).ctrl == foe && !g.ch(*i).is(LAND) && value(g, *i) > 2.4) { 62.0 } else { 6.0 } } else { 50.0 } }
    if f.name == "Flashback" { return if g.p(p).gy.iter().any(|c| matches!(g.d(*c).ai, Ai::Burn(_) | Ai::Face(_))) && lands(g, p) >= 2 { 30.0 } else { -5.0 } }
    40.0
}

/// The purpose of the spell a question is about.
fn src_ai(g: &Game, d: &Decision) -> Ai {
    match g.frames.last() {
        Some(Frame::Cast(c)) if c.act.is_none() => db().cards[g.face(c.id, c.via) as usize].ai,
        _ => if d.src != NONE { g.d(d.src).ai } else { Ai::None },
    }
}

pub fn quick(g: &mut Game) -> usize {
    let d = g.dec.take().unwrap();
    let i = quick_d(g, &d);
    g.dec = Some(d);
    i
}
fn quick_d(g: &mut Game, d: &Decision) -> usize {
    let p = d.player;
    let foe = 1 - p;
    fn best(g: &mut Game, d: &Decision, j: f32, f: impl Fn(&Game, &Opt) -> f32) -> usize {
        let mut b = (f32::MIN, 0);
        for (i, o) in d.opts.iter().enumerate() { let s = f(g, o) + (g.rand() % 1000) as f32 * 0.001 * j; if s > b.0 { b = (s, i) } }
        b.1
    }
    match d.kind {
        DK::Mulligan => {
            let h = &g.p(p).hand;
            let l = h.iter().filter(|c| g.d(**c).is(LAND)).count();
            let cheap = h.iter().filter(|c| !g.d(**c).is(LAND) && g.d(**c).cost.mv() <= 2).count();
            let taken = match g.frames.last() { Some(Frame::Mull { taken, .. }) => *taken, _ => 0 };
            let keep = (3..=4).contains(&l) || (l == 2 && cheap >= 2) || (l == 5 && (taken > 0 || h.iter().any(|c| g.d(*c).cost.mv() >= 2))) || (l == 1 && taken == 0 && cheap >= 5 && g.first != p) || taken >= 2;
            d.opts.iter().position(|o| (o.ty == OT::Keep) == keep).unwrap()
        }
        DK::Priority => {
            let mine = g.active == p;
            let grows = d.opts.iter().any(|o| o.ty == OT::Cast && landfall(g, o.card));
            best(g, d, 12.0, |g, o| match o.ty {
                // creatures that grow with lands come first, if they can be cast without this land
                OT::PlayLand => if mine && grows { 26.0 } else { 110.0 },
                OT::Cast => cast_score(g, p, o),
                OT::Activate => { let a = &g.d(o.card).acts[o.n as usize]; if mine { a.ai.0 as f32 } else { a.ai.1 as f32 } }
                OT::Pass => 24.0,
                _ => -100.0,
            })
        }
        DK::Target => {
            let src = src_ai(g, d);
            let both = [p, foe].iter().all(|q| d.opts.iter().any(|o| matches!(o.tgt, Some(Tgt::Obj(i, _)) if g.o(i).ctrl == *q)));
            let hit: Vec<Tgt> = g.stack.last().map_or(vec![], |s| s.ctx.tg.iter().map(|t| t.1).collect());
            let size = match src { Ai::Burn(n) => n + burn_bonus(g, p), _ => 3 };
            let face = can_win_now(g, p) || g.p(foe).life <= size;
            best(g, d, 1.0, |g, o| match (o.ty, o.tgt) {
                (OT::Target, Some(Tgt::Player(q))) => if q == p { -50.0 } else if face { 99.0 } else if g.p(foe).life <= 8 { 4.0 } else { 2.0 },
                (OT::Target, Some(Tgt::Obj(i, _))) => {
                    let ob = g.o(i);
                    match ob.zone {
                        Zone::Graveyard => return if g.d(i).is(CREATURE) { g.mv(i) as f32 } else { 5.0 - g.d(i).cost.mv() as f32 + if matches!(g.d(i).ai, Ai::Burn(_) | Ai::Face(_)) { 5.0 } else { 0.0 } },
                        Zone::Stack => return if ob.ctrl == p { -50.0 } else { g.mv(i) as f32 },
                        _ => {}
                    }
                    let v = value(g, i);
                    if matches!(src, Ai::Kill | Ai::Burn(_)) && ob.ctrl == p { return -40.0 }
                    if ob.ctrl == p { v + grow(g, i) + if src == Ai::None && both { 30.0 } else { 0.0 } + if src == Ai::Protect && hit.contains(&g.tgt(i)) { 50.0 } else { 0.0 } } else if matches!(src, Ai::Burn(_)) {
                        if g.ch(i).is(CREATURE) && (g.ch(i).t - ob.damage) as i32 <= size { v + 0.5 } else if g.ch(i).is(PLANESWALKER) && ob.loyalty as i32 <= size { v + 1.0 } else { -3.0 }
                    } else { v }
                }
                _ => 0.0,
            })
        }
        DK::Mode => {
            let ln = lands(g, p);
            let src = src_ai(g, d);
            let copies = |g: &Game, n: i32| g.p(foe).hand.iter().chain(&g.p(foe).lib).filter(|i| g.o(**i).base as i32 == n).count() as f32;
            best(g, d, 0.1, |g, o| match d.prompt {
                "Scry" | "Surveil" => {
                    let bad = if g.d(o.card).is(LAND) { ln >= 5 } else { ln < 3 && g.d(o.card).cost.mv() > 2 };
                    if (o.n == 1) == bad { 1.0 } else { 0.0 }
                }
                "Choose what it does" => if src == Ai::Counter { let c = (o.n + 1) & 1 != 0; (if c == g.stack.last().is_some_and(|s| s.ctx.you == foe) { 20.0 } else { 0.0 }) + (o.n + 1).count_ones() as f32 * 3.0 } else { -o.n as f32 },
                "Choose the additional cost" => match src {
                    Ai::Sweep => o.n as f32,
                    _ if g.d(d.src).adds[o.n as usize].cost.discard > 0 => if g.p(p).life <= 10 || (ln >= 5 && g.p(p).hand.iter().any(|i| g.d(*i).is(LAND))) { 1.0 } else { -1.0 },
                    _ => -o.n as f32 * 0.5,
                },
                "Choose X" => {
                    if src == Ai::Sweep { let m = g.creatures(foe).map(|i| g.mv(i)).max().unwrap_or(0); -((o.n - m).abs() as f32) } else { o.n as f32 }
                }
                "Choose a card name" => copies(g, o.n) * if db().cards[o.n as usize].is(LAND) { 0.1 } else { 1.0 },
                "Choose a land card name" => g.bf.iter().filter(|i| g.o(**i).ctrl == foe && g.o(**i).def as i32 == o.n && !g.d(**i).acts.is_empty()).count() as f32 + if g.ch(d.src).is(LAND) && g.d(d.src).acts.is_empty() && o.n == 0 { 0.1 } else { 0.0 },
                "Pay 2 life, or this land enters tapped" => if (o.n == 1) == (g.p(p).life > 8) { 1.0 } else { 0.0 },
                _ => o.n as f32,
            })
        }
        DK::ChooseCard => {
            let ln = lands(g, p);
            best(g, d, 0.1, |g, o| {
                let c = o.card;
                if c == NONE { return 0.0 }
                let ob = g.o(c);
                let cd = g.d(c);
                // how much I want this card in hand
                let want = if cd.is(LAND) { if ln < 4 { 6.0 } else if ln < 6 { 2.0 } else { 0.5 } } else { 3.0 + if cd.cost.mv() as usize <= ln + 1 { 1.0 } else { -1.0 } + cd.cost.mv() as f32 * 0.3 };
                match ob.zone {
                    Zone::Hand if ob.owner == p => -want,
                    Zone::Library if ob.owner == p => match d.prompt {
                        x if x.starts_with("Scry") || x.starts_with("Surveil") => 2.5 - want,
                        x if x.starts_with("Put back") || x.starts_with("Put the rest") => -want,
                        _ => want,
                    },
                    Zone::Graveyard if ob.owner == p => 1.0 - if cd.cost.mv() == 0 { 0.0 } else { 0.1 },
                    Zone::Battlefield if o.n == 3 => -value(g, c),
                    Zone::Battlefield if d.prompt.starts_with("Legend") => value(g, c),
                    Zone::Battlefield if ob.ctrl == p => -value(g, c),
                    Zone::Battlefield => { let k = (g.ch(c).t - ob.damage) as i32; if o.n == k { value(g, c) } else if o.n > k { value(g, c) - 0.2 * (o.n - k) as f32 } else { -9.0 + o.n as f32 * 0.1 } }
                    // the other player's cards: take the best
                    _ => cd.cost.mv() as f32 + if cd.is(LAND) { 0.0 } else { 2.0 },
                }
            })
        }
        DK::Attackers => {
            let blockers: Vec<Id> = g.creatures(foe).filter(|b| !g.o(*b).tapped).collect();
            let mine: Vec<Id> = g.creatures(p).filter(|i| g.can_attack(*i) || g.o(*i).attacking.is_some()).collect();
            let total: i32 = mine.iter().map(|i| g.ch(*i).p as i32).sum();
            let life = g.p(foe).life;
            let burn = burn_reach(g, p);
            // if each blocker stops the biggest attacker
            let mut ps: Vec<i32> = mine.iter().map(|i| g.ch(*i).p as i32).collect();
            ps.sort_unstable_by(|a, b| b.cmp(a));
            let through: i32 = ps.iter().skip(blockers.len()).sum();
            let all_in = through + burn >= life || free_damage(g, p) + burn >= life;
            // what comes back at me
            let swing: i32 = g.creatures(foe).map(|i| g.ch(i).p.max(0) as i32).sum();
            let foes = g.creatures(foe).count();
            let home = g.creatures(p).filter(|i| !g.o(*i).tapped && (g.o(*i).attacking.is_none() || g.ch(*i).has(VIGILANCE))).count();
            let danger = !all_in && swing >= g.p(p).life && home <= foes;
            best(g, d, 0.8, |g, o| match o.ty {
                OT::Done => 0.4,
                OT::Attack => {
                    let (i, c) = (o.card, g.ch(o.card));
                    if c.p <= 0 { return -9.0 }
                    let n = blockers.iter().filter(|b| g.can_block(**b, i)).count();
                    let can = blockers.iter().copied().filter(|b| g.can_block(*b, i));
                    let (mut dies, mut kills) = (false, true);
                    for b in can { let x = g.ch(b); if x.p >= c.t - g.o(i).damage || x.has(DEATHTOUCH) { dies = true } if x.t - g.o(b).damage > c.p { kills = false } }
                    let free = n == 0 || (n < 2 && c.has(MENACE));
                    let aim = match o.tgt { Some(Tgt::Obj(w, _)) => if all_in { -2.0 } else if g.o(w).loyalty <= c.p { if g.o(w).tok { 0.2 } else { 1.2 } } else if g.o(w).loyalty > 2 && free { 0.3 } else { -1.0 }, _ => 0.0 };
                    let back = if danger && !c.has(VIGILANCE) { -6.0 } else { 0.0 };
                    aim + back + if free { 3.0 } else if all_in { 2.5 } else if !dies { 2.0 } else if kills { 0.4 } else if total > 0 && mine.len() > blockers.len() * 2 { 0.2 } else { -2.0 }
                }
                _ => -99.0,
            })
        }
        DK::Blockers => {
            let inc: i32 = g.attackers().filter(|x| matches!(g.o(*x).attacking, Some(Tgt::Player(_))) && !g.bf.iter().any(|b| g.o(*b).blocking == *x)).map(|x| g.ch(x).p as i32).sum();
            let life = g.p(p).life;
            best(g, d, 0.6, |g, o| match o.ty {
                OT::Done => 0.0,
                OT::Block => {
                    let Some(Tgt::Obj(x, _)) = o.tgt else { return -99.0 };
                    let (a, b) = (g.ch(x), g.ch(o.card));
                    let on = g.bf.iter().filter(|q| g.o(**q).blocking == x).count();
                    let (va, vb) = (value(g, x), value(g, o.card));
                    if a.has(MENACE) {
                        let free = d.opts.iter().filter(|q| q.ty == OT::Block && q.tgt == o.tgt).count();
                        if on == 1 { return 50.0 - vb }
                        if on > 1 || inc < life || free < 2 { return -5.0 }
                    } else if on == 1 {
                        // a second blocker that makes the difference between losing one creature and killing the attacker
                        let sum: i32 = g.bf.iter().filter(|q| g.o(**q).blocking == x).map(|q| g.ch(*q).p as i32).sum();
                        let t = (a.t - g.o(x).damage) as i32;
                        return if sum < t && sum + b.p as i32 >= t && va > vb { 1.0 + va - vb } else { -3.0 };
                    } else if on > 1 { return -3.0 }
                    let first = a.kw & (FIRST_STRIKE | DOUBLE_STRIKE) != 0;
                    let dies = a.p >= b.t - g.o(o.card).damage || a.has(DEATHTOUCH);
                    let kills = (b.p >= a.t - g.o(x).damage || b.has(DEATHTOUCH)) && !(first && dies);
                    let walker = match g.o(x).attacking { Some(Tgt::Obj(w, _)) => value(g, w).min(a.p as f32 * 0.7), _ => 0.0 };
                    walker + (if kills && !dies { 3.0 } else if kills { 0.6 + va - vb } else if !dies { 1.5 } else { -vb })
                        + if inc >= life { 20.0 + a.p as f32 } else if inc * 2 >= life || life - inc <= 5 { 1.5 + a.p as f32 * 0.4 } else { a.p as f32 * 0.15 }
                }
                _ => if d.opts.iter().any(|x| x.ty == OT::Done) { -99.0 } else { -1.0 },
            })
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
    if g.sees_top(p) { known.extend(g.p(p).lib.last()) }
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

/// The options worth comparing: no taking back, no tapping by hand, equal cards in hand once.
fn candidates(g: &Game) -> Vec<usize> {
    let d = g.dec.as_ref().unwrap();
    let mut idx: Vec<usize> = (0..d.opts.len()).filter(|i| !matches!(d.opts[*i].ty, OT::Mana | OT::Unattack | OT::Unblock)).collect();
    if idx.is_empty() { idx = (0..d.opts.len()).collect() }
    if d.kind == DK::Blockers {
        // finish a menace block that has been started before anything else
        if let Some(x) = g.attackers().find(|x| g.ch(*x).has(MENACE) && g.bf.iter().filter(|b| g.o(**b).blocking == *x).count() == 1) {
            let fin: Vec<usize> = idx.iter().copied().filter(|i| d.opts[*i].ty == OT::Block && d.opts[*i].tgt == Some(g.tgt(x))).collect();
            idx = if !fin.is_empty() { fin } else { (0..d.opts.len()).filter(|i| d.opts[*i].ty == OT::Unblock).collect() };
        }
    }
    // clear mistakes: wasting a protection spell, and giving a creature of the other player a bonus
    let p = d.player;
    let own = |o: &Opt| matches!(o.tgt, Some(Tgt::Obj(i, _)) if g.o(i).ctrl == p);
    let gift = d.kind == DK::Target && src_ai(g, d) == Ai::None && !d.opts.iter().any(|o| matches!(o.tgt, Some(Tgt::Obj(i, _)) if g.o(i).zone != Zone::Battlefield)) && d.opts.iter().any(own);
    let good: Vec<usize> = idx.iter().copied().filter(|i| { let o = &d.opts[*i];
        !(gift && o.ty == OT::Target && !own(o)) && !(o.ty == OT::Cast && g.d(o.card).ai == Ai::Protect && cast_score(g, p, o) <= -50.0) }).collect();
    if !good.is_empty() { idx = good }
    let mut seen = vec![];
    idx.retain(|i| {
        let o = d.opts[*i];
        if o.card == NONE || !matches!(g.o(o.card).zone, Zone::Hand | Zone::Library) { return true }
        let k = (g.o(o.card).def, o.ty as u8, o.via, o.n, g.o(o.card).zone);
        if seen.contains(&k) { false } else { seen.push(k); true }
    });
    if d.prompt.starts_with("Divide") { idx.retain(|i| { let o = d.opts[*i]; o.n == (g.ch(o.card).t - g.o(o.card).damage) as i32 || !d.opts.iter().any(|q| q.card == o.card && q.n > o.n) }) }
    idx
}
/// One simulated deal, played out after each of the given options. Adds to the totals.
fn simulate(g: &Game, idx: &[usize], tot: &mut [f32], s: usize, seed: u64) {
    let p = g.dec.as_ref().unwrap().player;
    let mut base = g.clone();
    base.rec = false; base.log = vec![]; base.evs = vec![]; base.full_control = [false; 2]; base.stops = [DEFAULT_STOPS; 2];
    base.rng = (seed ^ (s as u64 + 1).wrapping_mul(0x9E3779B97F4A7C15)) | 1;
    for _ in 0..4 { base.rand(); }
    // every option meets the same hidden cards, which makes the comparison fairer
    shuffle_unknown(&mut base, p);
    for (k, &i) in idx.iter().enumerate() {
        let mut h = base.clone();
        h.act(i);
        tot[k] += rollout(&mut h, p, 5);
    }
}
/// Every option with its average score over `sims` simulated games.
pub fn scores(g: &Game, sims: usize, seed: u64) -> Vec<(usize, f32)> {
    let idx = candidates(g);
    let mut tot = vec![0f32; idx.len()];
    for s in 0..sims { simulate(g, &idx, &mut tot, s, seed) }
    idx.into_iter().zip(tot).map(|(i, t)| (i, t / sims.max(1) as f32)).collect()
}
/// The option to choose. About `sims` simulated games per option, but weak options are dropped early
/// and their share goes to the good ones.
pub fn think(g: &Game, sims: usize, seed: u64) -> (usize, f32) {
    let mut idx = candidates(g);
    if idx.len() == 1 { return (idx[0], 0.5) }
    let rounds = (idx.len() as f32).log2().ceil() as usize;
    let budget = sims * idx.len();
    let mut tot = vec![0f32; idx.len()];
    let mut done = 0;
    for _ in 0..rounds {
        let n = (budget / rounds / idx.len()).max(1);
        for s in done..done + n { simulate(g, &idx, &mut tot, s, seed) }
        done += n;
        let mut o: Vec<usize> = (0..idx.len()).collect();
        o.sort_by(|a, b| tot[*b].total_cmp(&tot[*a]));
        o.truncate(idx.len().div_ceil(2));
        idx = o.iter().map(|k| idx[*k]).collect();
        tot = o.iter().map(|k| tot[*k]).collect();
    }
    (idx[0], tot[0] / done as f32)
}
