//! Runs card effects. An effect that needs a choice returns false and is run again with the answer.
use crate::defs::*;
use crate::game::*;
use serde_json::json;

impl Game {
    pub fn amt(&self, a: &Amt, c: &Ctx) -> i32 { match a { Amt::N(n) => *n, Amt::F(f) => f(self, c) } }
    pub fn who(&self, w: Who, c: &Ctx) -> P { match w { Who::You => c.you, Who::Opp | Who::EachOpp => 1 - c.you, Who::EvPlayer => c.evp } }
    pub fn sel(&self, s: &Sel, c: &Ctx) -> Vec<Tgt> {
        match s {
            Sel::This => { let t = Tgt::Obj(c.src, c.src_zcc); self.same(t).map(|_| t).into_iter().collect() }
            Sel::T(n) => c.tg.iter().filter(|t| t.0 == *n).map(|t| t.1).collect(),
            Sel::Ev => c.ev.into_iter().collect(),
            Sel::Player(w) => vec![Tgt::Player(self.who(*w, c))],
            Sel::Mem => c.mem.clone(),
            Sel::All(f) => self.bf.iter().filter(|i| f(self, **i, c.you, c.src)).map(|i| self.tgt(*i)).collect(),
            Sel::Host => { let h = self.o(c.src).attached; if h == NONE { vec![] } else { vec![self.tgt(h)] } }
        }
    }
    fn perms(&self, s: &Sel, c: &Ctx) -> Vec<Id> { self.sel(s, c).into_iter().filter_map(|t| self.same(t)).filter(|i| self.on_bf(*i)).collect() }

    pub fn effect(&mut self, e: &'static Eff, c: &mut Ctx, ops: &mut Vec<&'static Eff>) -> bool {
        match e {
            Eff::Nop => {}
            Eff::Seq(v) => ops.extend(v.iter().rev()),
            Eff::If(f, a, b) => ops.push(if f(self, c) { a } else { b }),
            Eff::Damage(a, s) => {
                let n = self.amt(a, c);
                let l: Vec<_> = self.sel(s, c).into_iter().map(|t| (c.src, t, n)).collect();
                self.deal(&l, false);
            }
            Eff::Draw(w, a) => { let (p, n) = (self.who(*w, c), self.amt(a, c)); self.draw(p, n) }
            Eff::Gain(w, a) => { let (p, n) = (self.who(*w, c), self.amt(a, c)); self.gain(p, n) }
            Eff::Lose(w, a) => { let (p, n) = (self.who(*w, c), self.amt(a, c)); self.lose(p, n) }
            Eff::Mill(w, a) => {
                let (p, n) = (self.who(*w, c), self.amt(a, c));
                let v: Vec<Id> = self.p(p).lib.iter().rev().take(n.max(0) as usize).copied().collect();
                self.move_many(&v, Zone::Graveyard);
            }
            Eff::Discard(w, a) => {
                let p = self.who(*w, c);
                if c.stage == 0 { c.n = self.amt(a, c); c.stage = 1 }
                if let Some(o) = self.ans.take() { self.discard(o.card); c.n -= 1 }
                if c.n > 0 && !self.p(p).hand.is_empty() {
                    let v = self.p(p).hand.iter().map(|i| Opt::new(OT::Card).card(*i)).collect();
                    self.ask(p, DK::ChooseCard, "Discard a card", c.src, v);
                    return false;
                }
                c.stage = 0;
            }
            Eff::Destroy(s) => {
                let v: Vec<Id> = self.perms(s, c).into_iter().filter(|i| !self.ch(*i).has(INDESTRUCTIBLE)).collect();
                for &i in &v { self.say(|g| format!("{} is destroyed", g.d(i).name)) }
                self.move_many(&v, Zone::Graveyard);
            }
            Eff::Exile(s) => {
                let v: Vec<Id> = self.sel(s, c).into_iter().filter_map(|t| self.same(t)).collect();
                for &i in &v { self.say(|g| format!("{} is exiled", g.d(i).name)) }
                self.move_many(&v, Zone::Exile);
            }
            Eff::ExileUntilLeaves(s) => {
                // if the source has already left, nothing is exiled
                if self.o(c.src).zcc == c.src_zcc && self.on_bf(c.src) {
                    for i in self.perms(s, c) {
                        self.say(|g| format!("{} exiles {}", g.d(c.src).name, g.d(i).name));
                        self.move_to(i, Zone::Exile);
                        if self.o(i).zone == Zone::Exile { self.links.push((c.src, c.src_zcc, i, self.o(i).zcc)) }
                    }
                }
            }
            Eff::Bounce(s) => { let v = self.perms(s, c); self.move_many(&v, Zone::Hand) }
            Eff::Sacrifice(s) => { let v = self.perms(s, c); self.move_many(&v, Zone::Graveyard) }
            Eff::CounterSpell(s) => for t in self.sel(s, c) { if let Some(i) = self.same(t) { self.counter_spell(i) } },
            Eff::Pump(s, a, b, kw, dur) => {
                let (p, t) = (self.amt(a, c), self.amt(b, c));
                for i in self.perms(s, c) { self.floats.push(Float { from: self.o(c.src).def, id: i, zcc: self.o(i).zcc, p: p as i16, t: t as i16, kw: *kw, dur: *dur, you: c.you, lose: false, animate: None }) }
                self.dirty = true;
            }
            Eff::Counters(s, a) => { let n = self.amt(a, c); for i in self.perms(s, c) { self.add_counters(i, n) } }
            Eff::Token(w, name, a) => { let (p, n) = (self.who(*w, c), self.amt(a, c)); for _ in 0..n { self.say(|g| format!("{} creates a {name} token", g.pname(p))); self.token(name, p); } }
            Eff::Tap(s) => for i in self.perms(s, c) { self.tap(i, true) },
            Eff::Untap(s) => for i in self.perms(s, c) { self.tap(i, false) },
            Eff::Scry(a) | Eff::Surveil(a) => {
                // c.mem: cards still to place. Cards kept on top are placed one by one, the first ending up deepest.
                let sur = matches!(e, Eff::Surveil(_));
                let p = c.you;
                if c.stage == 0 {
                    c.stage = 1;
                    let n = self.amt(a, c).max(0) as usize;
                    c.mem = self.p(p).lib.iter().rev().take(n).map(|i| self.tgt(*i)).collect();
                }
                let look: Vec<Id> = c.mem.iter().filter_map(|t| self.same(*t)).collect();
                if c.stage == 1 {
                    // which go away
                    if let Some(o) = self.ans.take() { match (o.ty, o.n) {
                        (OT::Mode, 0) | (OT::Done, _) => c.stage = 2,
                        _ => {
                            c.mem.retain(|t| self.same(*t) != Some(o.card));
                            if sur { self.move_to(o.card, Zone::Graveyard) } else { let l = &mut self.pm(p).lib; l.retain(|x| *x != o.card); l.insert(0, o.card) }
                        }
                    } }
                }
                let look: Vec<Id> = if c.stage == 1 { c.mem.iter().filter_map(|t| self.same(*t)).collect() } else { look };
                if c.stage == 1 && look.len() == 1 && self.amt(a, c) == 1 {
                    let card = look[0];
                    self.ask_l(p, DK::Mode, if sur { "Surveil" } else { "Scry" }, card, vec![Opt::new(OT::Mode).card(card).n(1), Opt::new(OT::Mode).card(card).n(0)], vec!["Keep on top", if sur { "Put into graveyard" } else { "Put on the bottom" }]);
                    return false;
                }
                if c.stage == 1 && !look.is_empty() {
                    let mut v: Vec<Opt> = look.iter().map(|i| Opt::new(OT::Card).card(*i)).collect();
                    v.push(Opt::new(OT::Done));
                    self.ask(p, DK::ChooseCard, if sur { "Surveil: choose cards for the graveyard, then Done" } else { "Scry: choose cards for the bottom, then Done" }, c.src, v);
                    return false;
                }
                if c.stage == 2 {
                    if let Some(o) = self.ans.take() {
                        c.mem.retain(|t| self.same(*t) != Some(o.card));
                        let l = &mut self.pm(p).lib; l.retain(|x| *x != o.card); l.push(o.card);
                    }
                    let look: Vec<Id> = c.mem.iter().filter_map(|t| self.same(*t)).collect();
                    if look.len() > 1 {
                        self.ask(p, DK::ChooseCard, "Put back on top: choose the card to draw last", c.src, look.iter().map(|i| Opt::new(OT::Card).card(*i)).collect());
                        return false;
                    }
                    if let Some(i) = look.first() { let l = &mut self.pm(p).lib; l.retain(|x| x != i); l.push(*i) }
                }
                c.mem.clear();
                c.stage = 0;
                self.say(|g| format!("{} {}", g.pname(p), if sur { "surveils" } else { "scries" }));
            }
            Eff::May(q, x) => match self.ans.take() {
                Some(o) => if o.n == 1 { ops.push(x) },
                None => { self.ask_l(c.you, DK::Mode, q, c.src, vec![Opt::new(OT::Mode).n(1), Opt::new(OT::Mode).n(0)], vec!["No", "Yes"]); return false }
            },
            Eff::MayPay(q, cost, yes, no) => match self.ans.take() {
                Some(o) if o.n == 1 => { self.pay_mana(c.you, &cost.mana); if cost.life > 0 { self.pay_life(c.you, cost.life) } ops.push(yes) }
                Some(_) => ops.push(no),
                None => {
                    if self.plan(c.you, &cost.mana, false, NONE).is_none() || !self.can_pay_life(c.you, cost.life) { ops.push(no) }
                    else { self.ask_l(c.you, DK::Mode, q, c.src, vec![Opt::new(OT::Mode).n(1), Opt::new(OT::Mode).n(0)], vec!["Don't pay", "Pay"]); return false }
                }
            },
            Eff::Ward => {
                // c.n: the stack item that did the targeting, c.x: the price, c.evp: who pays
                let uid = c.n as u32;
                if !self.stack.iter().any(|s| s.uid == uid) { return true }
                let m = Mana { gen: c.x, ..Default::default() };
                match self.ans.take() {
                    Some(o) if o.n == 1 => { self.pay_mana(c.evp, &m); self.say(|g| format!("{} pays for ward", g.pname(c.evp))) }
                    None if self.plan(c.evp, &m, false, NONE).is_some() => {
                        self.ask_l(c.evp, DK::Mode, "Pay for ward, or your spell or ability is countered", c.src, vec![Opt::new(OT::Mode).n(1), Opt::new(OT::Mode).n(0)], vec!["Don't pay", "Pay"]);
                        return false;
                    }
                    _ => {
                        let k = self.stack.iter().position(|s| s.uid == uid).unwrap();
                        match self.stack[k].spell { Some(i) => self.counter_spell(i), None => { self.stack.remove(k); self.event(|| json!({"t":"counter","id":uid})); } }
                        self.say(|g| format!("{}'s ward counters it", g.d(c.src).name));
                    }
                }
            }
            Eff::Prepare(s, v) => for i in self.perms(s, c) { self.om(i).prepared = *v; self.event(|| json!({"t":"prepared","id":i,"value":v})) },
            Eff::GiveFlashback(s) => for t in self.sel(s, c) { if let Some(i) = self.same(t) { self.om(i).fb = true; self.say(|g| format!("{} gains flashback", g.d(i).name)) } },
            Eff::Dig { look, take, rest } => {
                let p = c.you;
                if c.stage == 0 {
                    c.stage = 1;
                    let n = self.amt(look, c).max(0) as usize;
                    c.mem = self.p(p).lib.iter().rev().take(n).map(|i| self.tgt(*i)).collect();
                    c.n = self.amt(take, c).min(c.mem.len() as i32);
                }
                if let Some(o) = self.ans.take() {
                    c.mem.retain(|t| self.same(*t) != Some(o.card));
                    if c.stage == 1 { self.move_to(o.card, Zone::Hand); c.n -= 1 } else { self.to_library_bottom(o.card) }
                }
                let left: Vec<Id> = c.mem.iter().filter_map(|t| self.same(*t)).collect();
                if c.stage == 1 {
                    if c.n > 0 && left.len() as i32 > c.n {
                        self.ask(p, DK::ChooseCard, "Put which card into your hand?", c.src, left.iter().map(|i| Opt::new(OT::Card).card(*i)).collect());
                        return false;
                    }
                    if c.n > 0 { self.move_many(&left, Zone::Hand); c.mem.clear() }
                    c.stage = 2;
                }
                let mut left: Vec<Id> = c.mem.iter().filter_map(|t| self.same(*t)).collect();
                match rest {
                    Rest::Exile => self.move_many(&left, Zone::Exile),
                    Rest::BottomRandom => { self.shuffle_vec(&mut left); for i in left { self.to_library_bottom(i) } }
                    Rest::BottomAny => {
                        if left.len() > 1 { self.ask(p, DK::ChooseCard, "Put the rest on the bottom: choose the next card", c.src, left.iter().map(|i| Opt::new(OT::Card).card(*i)).collect()); return false }
                        for i in left { self.to_library_bottom(i) }
                    }
                }
                c.mem.clear(); c.stage = 0;
            }
            Eff::Edict(w, f) => {
                let p = self.who(*w, c);
                let v = f(self, p);
                let pick = match self.ans.take() { Some(o) => o.card, None if v.len() > 1 => { self.ask(p, DK::ChooseCard, "Choose what to sacrifice", c.src, v.iter().map(|i| Opt::new(OT::Card).card(*i)).collect()); return false } None => match v.first() { Some(i) => *i, None => return true } };
                self.say(|g| format!("{} sacrifices {}", g.pname(p), g.d(pick).name));
                self.move_to(pick, Zone::Graveyard);
            }
            Eff::FetchBasic(w, how) => {
                let p = self.who(*w, c);
                match self.ans.take() {
                    Some(o) => {
                        if o.ty == OT::Card { self.say(|g| format!("{} puts {} onto the battlefield", g.pname(p), g.d(o.card).name)); self.enter(o.card, p, NONE, *how > 0); if *how == 2 && self.count(|g, i| g.ch(i).is(LAND) && g.o(i).ctrl == p) >= 4 { self.tap(o.card, false) } }
                        self.shuffle(p);
                    }
                    None => {
                        let mut v: Vec<Opt> = vec![];
                        for &i in &self.p(p).lib { if self.d(i).types & (BASIC | LAND) == BASIC | LAND && !v.iter().any(|o| self.o(o.card).def == self.o(i).def) { v.push(Opt::new(OT::Card).card(i)) } }
                        v.push(Opt::new(OT::Done));
                        self.ask(p, DK::ChooseCard, "You may search your library for a basic land", c.src, v);
                        return false;
                    }
                }
            }
            Eff::Ask(f) => { let a = self.ans.take(); return f(self, c, a) }
            Eff::Do(f) => f(self, c),
        }
        true
    }
    pub fn counter_spell(&mut self, id: Id) {
        if let Some(k) = self.stack.iter().position(|s| s.spell == Some(id)) {
            let it = self.stack.remove(k);
            self.event(|| json!({"t":"counter","id":id}));
            self.say(|g| format!("{} is countered", g.d(id).name));
            self.leave_stack(id, if it.via == Via::Adventure { Via::Normal } else { it.via });
        }
    }
}
