//! Plain-language reasons: why a card can't be used now, and where a creature's numbers come from.
use crate::defs::*;
use crate::game::*;
use serde_json::{json, Value};

const SORCERY_TIME: &str = "only in your own main phase, with nothing waiting to resolve";

impl Game {
    /// Continuous effects that change this permanent now, with the card each comes from.
    pub fn effects_on(&self, id: Id) -> Vec<Value> {
        let kws = |k: u32| KW_NAMES.iter().filter(|x| k & x.0 != 0).map(|x| x.1).collect::<Vec<_>>().join(", ");
        let mut v = vec![];
        for &src in &self.bf {
            if self.ch(src).noabil { continue }
            for s in &self.d(src).statics {
                if s.cond.is_some_and(|c| !c(self, src)) || !(s.affects)(self, id, self.o(src).ctrl, src) { continue }
                let t = match &s.eff {
                    SEff::Pump(a, b) => format!("{a:+}/{b:+}"),
                    SEff::PumpBy(f) => { let (a, b) = f(self, src); format!("{a:+}/{b:+}") }
                    SEff::Kw(k) => kws(*k), SEff::Ward(n) => format!("ward {n}"), SEff::AddType(t) => TYPE_NAMES.iter().filter(|x| t & x.0 != 0).map(|x| x.1).collect::<Vec<_>>().join(" "),
                    SEff::LoseAbilities => "loses all abilities".into(), SEff::SetPT(a, b) => format!("is {a}/{b}"),
                };
                v.push(json!({"from":self.d(src).name,"text":t}));
            }
        }
        for f in &self.floats {
            if f.id != id || f.zcc != self.o(id).zcc { continue }
            let mut t = vec![];
            if f.lose { t.push("loses all abilities".into()) }
            if let Some(a) = f.animate { t.push(format!("is a {}/{} creature", a.p, a.t)) }
            if f.p != 0 || f.t != 0 { t.push(format!("{:+}/{:+}", f.p, f.t)) }
            if f.kw != 0 { t.push(kws(f.kw)) }
            v.push(json!({"from":db().cards[f.from as usize].name,"text":t.join(", ") + match f.dur { Dur::Eot => " until end of turn", Dur::YourNextTurn => " until the next turn", Dur::Forever => "" }}));
        }
        v
    }

    fn mana_reason(&self, p: P, cost: &Mana, creature: bool) -> Option<String> {
        if self.plan(p, cost, creature, NONE).is_some() { return None }
        let have = (0..40).take_while(|n| self.plan(p, &Mana { gen: n + 1, ..Default::default() }, creature, NONE).is_some()).count() as i32;
        Some(if have < cost.mv() { format!("costs {} mana, and you can make {have}", cost.mv()) } else { "you have enough mana, but not of the right colour".into() })
    }
    fn cast_reasons(&self, p: P, id: Id, via: Via) -> Vec<String> {
        let f = &db().cards[self.face(id, via) as usize];
        let mut v: Vec<String> = vec![];
        let fast = (f.is(INSTANT) || f.kw & FLASH != 0) && !matches!(via, Via::Plotted | Via::PlotAction);
        if !fast && !(self.active == p && self.stack.is_empty() && matches!(self.step, Step::Main1 | Step::Main2)) { v.push(format!("can be used {SORCERY_TIME}")) }
        v.extend(if self.first_choice(p, id, via).is_some() { None } else { self.mana_reason(p, &self.cast_cost(id, via, crate::play::Ch::default(), p), f.is(CREATURE) && via != Via::PlotAction) });
        if via != Via::PlotAction {
            let none = |s: &TSpec| s.min > 0 && self.cands(s, p, id).len() < s.min as usize;
            if f.enchant.as_ref().is_some_and(none) || (!f.modes.is_empty() && f.modes.iter().all(|m| m.targets.iter().any(none))) { v.push("there is no legal target".into()) }
            if !f.adds.is_empty() && !f.adds.iter().any(|a| self.extra_ok(p, &a.cost, id)) { v.push("you can't pay its additional cost".into()) }
            if let Some(c) = &f.extra_cost { if !self.extra_ok(p, c, id) { v.push("you can't pay its additional cost".into()) } }
        }
        v
    }
    /// Reasons, in plain words, why `p` can't use this card now. Empty: it can be used, or there is nothing to do with it.
    pub fn why(&self, id: usize, p: P) -> Vec<String> {
        if id >= self.objs.len() { return vec![] }
        let id = id as Id;
        let (o, d) = (self.o(id), self.d(id));
        // never say anything about a card the player can't see
        if matches!(o.zone, Zone::Library | Zone::Gone) || (o.zone == Zone::Hand && o.owner != p) { return vec![] }
        let Some(dec) = &self.dec else { return vec!["the game is over".into()] };
        if dec.opts.iter().any(|x| (x.card == id || x.tgt == Some(self.tgt(id))) && dec.player == p && x.ty != OT::Mana) { return vec![] }
        if dec.player != p { return vec!["it's the other player's choice now".into()] }
        let creature = self.ch(id).is(CREATURE);
        match dec.kind {
            DK::Attackers if self.on_bf(id) => {
                let mut v = vec![];
                if o.ctrl != p { return vec!["it isn't yours".into()] }
                if !creature { return vec!["only creatures attack".into()] }
                if o.tapped { v.push("it's tapped".into()) }
                if o.sick && !self.ch(id).has(HASTE) { v.push("it came under your control this turn and doesn't have haste".into()) }
                if self.ch(id).has(DEFENDER) { v.push("it has defender".into()) }
                v
            }
            DK::Blockers if self.on_bf(id) => {
                let mut v = vec![];
                if o.ctrl != p { return vec!["none of your creatures can block it".into()] }
                if !creature { return vec!["only creatures block".into()] }
                if o.tapped { return vec!["it's tapped".into()] }
                if self.ch(id).has(CANT_BLOCK) { return vec!["it can't block".into()] }
                for x in self.attackers() {
                    let (a, n) = (self.ch(x), self.d(x).name);
                    if a.has(UNBLOCKABLE) { v.push(format!("{n} can't be blocked")) }
                    else if a.has(FLYING) && self.ch(id).kw & (FLYING | REACH) == 0 { v.push(format!("{n} has flying, so only flying or reach can block it")) }
                    else if a.has(MENACE) { v.push(format!("{n} has menace, so it takes two or more blockers")) }
                }
                v
            }
            DK::Priority => {
                match o.zone {
                    Zone::Hand if d.is(LAND) => {
                        if self.p(p).land_plays <= 0 && self.active == p { vec!["you have already played a land this turn".into()] } else { vec![format!("lands can be played {SORCERY_TIME}")] }
                    }
                    Zone::Hand => self.cast_reasons(p, id, Via::Normal),
                    Zone::Graveyard if o.owner == p && (o.fb || d.flashback.is_some()) => self.cast_reasons(p, id, Via::Flashback),
                    Zone::Graveyard => vec!["it's in the graveyard and has no flashback".into()],
                    Zone::Exile => match o.exile_play {
                        Some(Via::Plotted | Via::Warp) if o.owner == p && self.turn <= o.exile_turn => vec!["it can be cast from exile on a later turn".into()],
                        Some(Via::Plotted) if o.owner == p => self.cast_reasons(p, id, Via::Plotted),
                        Some(_) if o.owner == p && d.is(LAND) => vec![format!("lands can be played {SORCERY_TIME}, one each turn")],
                        Some(_) if o.owner == p => self.cast_reasons(p, id, Via::FromExile),
                        _ => vec!["it's exiled".into()],
                    },
                    Zone::Battlefield if o.ctrl != p => vec!["the other player controls it".into()],
                    Zone::Battlefield => {
                        let mut v = vec![];
                        for (k, a) in d.acts.iter().enumerate() {
                            let mut w: Vec<String> = vec![];
                            if (a.sorcery || a.cost.loyalty.is_some()) && !(self.active == p && self.stack.is_empty() && matches!(self.step, Step::Main1 | Step::Main2)) { w.push(format!("can be used {SORCERY_TIME}")) }
                            if a.cost.loyalty.is_some() && o.used & 0x8000 != 0 || a.once_per_turn && o.used & (1 << (8 + k)) != 0 { w.push("was already used this turn".into()) }
                            if a.cost.loyalty.is_some_and(|l| o.loyalty as i32 + l < 0) { w.push("it doesn't have enough loyalty".into()) }
                            if a.cost.tap && o.tapped { w.push("it's tapped".into()) }
                            if a.cost.tap && o.sick && creature && !self.ch(id).has(HASTE) { w.push("it came under your control this turn and doesn't have haste".into()) }
                            if a.cond.is_some_and(|c| !c(self, id)) { w.push("its condition isn't met".into()) }
                            w.extend(self.mana_reason(p, &a.cost.mana, false));
                            if a.targets.iter().any(|s| s.min > 0 && self.cands(s, p, id).len() < s.min as usize) { w.push("there is no legal target".into()) }
                            v.push(format!("{}: {}", a.text, if w.is_empty() { "can't be paid for now".into() } else { w.join("; ") }));
                        }
                        if d.prep_ix.is_some() { if o.prepared { v.extend(self.cast_reasons(p, id, Via::Prepared)) } else { v.push("it isn't prepared; that happens at the beginning of your upkeep".into()) } }
                        v
                    }
                    _ => vec![],
                }
            }
            DK::Target => {
                if self.on_bf(id) && o.ctrl != p && self.ch(id).has(HEXPROOF) && !self.exposed(id) { vec!["it has hexproof".into()] } else { vec!["it isn't a legal target here".into()] }
            }
            _ => vec![],
        }
    }
}
