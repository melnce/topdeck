//! Turn structure, priority, mana, casting and combat.
use crate::defs::*;
use crate::game::*;
use serde_json::json;

#[derive(Clone, Copy, Debug)]
pub enum Pay { Pool(usize, bool), Fire, Src(Id, u8) }
/// The choices that decide what a spell costs.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ch { pub kicked: bool, pub mode: usize, pub add: usize, pub x: i32 }

impl Game {
    // ---------- mana ----------
    fn untapped_for_mana(&self, id: Id) -> bool {
        let o = self.o(id);
        !o.tapped && !(o.sick && self.ch(id).is(CREATURE) && !self.ch(id).has(HASTE)) && !self.ch(id).noabil
    }
    /// Colours a permanent can make now. `creature`: the mana is for a creature spell.
    pub fn mana_mask(&self, id: Id, creature: bool) -> u8 {
        self.hamlet(id) as u8 * C | self.d(id).mana.iter().filter(|m| (creature || !m.creature_only) && m.cond.map_or(true, |c| c(self, id))).fold(0, |a, m| a | m.mask)
    }
    /// Is this land's name the one chosen for Petrified Hamlet?
    pub fn hamlet(&self, id: Id) -> bool { self.bf.iter().any(|i| self.o(*i).named == self.o(id).def && !self.ch(*i).noabil) }
    pub fn plan(&self, p: P, cost: &Mana, creature: bool, not: Id) -> Option<Vec<Pay>> { self.plan_with(p, cost, creature, not, false) }
    /// Finds a way to pay, keeping flexible sources for later.
    pub fn plan_with(&self, p: P, cost: &Mana, creature: bool, not: Id, bend: bool) -> Option<Vec<Pay>> {
        let need = cost.pips.len() + cost.gen.max(0) as usize;
        if need == 0 { return Some(vec![]) }
        let mut src: Vec<(i32, u8, Pay)> = vec![];
        for c in 0..6 {
            for _ in 0..self.p(p).pool[c] { src.push((-5, 1 << c, Pay::Pool(c, false))) }
            if creature { for _ in 0..self.p(p).cpool[c] { src.push((-9, 1 << c, Pay::Pool(c, true))) } }
        }
        for _ in 0..self.p(p).fire { src.push((-7, R, Pay::Fire)) }
        for &id in &self.bf {
            if bend && id != not && self.o(id).ctrl == p && !self.o(id).tapped && self.ch(id).is(CREATURE | ARTIFACT) && self.d(id).mana.is_empty() { src.push((1, 0, Pay::Src(id, 0))); continue }
            if id == not || self.o(id).ctrl != p || (self.d(id).mana.is_empty() && !self.ch(id).is(LAND)) || !self.untapped_for_mana(id) { continue }
            let m = self.mana_mask(id, creature);
            if m == 0 { continue }
            let w = m.count_ones() as i32 * 2 + if self.ch(id).is(CREATURE) { 20 } else { 0 } + if self.d(id).acts.is_empty() { 0 } else { 1 };
            for _ in 0..self.d(id).mana.first().map_or(1, |a| a.amount) { src.push((w, m, Pay::Src(id, m))) }
        }
        if src.len() < need { return None }
        src.sort_by_key(|s| s.0);
        let n = cost.pips.len();
        let mut of_pip = vec![usize::MAX; n];
        fn aug(s: usize, src: &[(i32, u8, Pay)], pips: &[u8], of: &mut [usize], seen: &mut u32) -> bool {
            for k in 0..pips.len() {
                if pips[k] & src[s].1 == 0 || *seen & (1 << k) != 0 { continue }
                *seen |= 1 << k;
                if of[k] == usize::MAX || aug(of[k], src, pips, of, seen) { of[k] = s; return true }
            }
            false
        }
        let mut done = 0;
        for s in 0..src.len() { if done == n { break } let mut seen = 0u32; if aug(s, &src, &cost.pips, &mut of_pip, &mut seen) { done += 1 } }
        if done < n { return None }
        let fix = |s: usize, want: u8| match src[s].2 { Pay::Src(i, m) => { let c = m & want; Pay::Src(i, c & c.wrapping_neg()) } x => x };
        let mut out: Vec<Pay> = (0..n).map(|k| fix(of_pip[k], cost.pips[k])).collect();
        let mut left = cost.gen.max(0);
        for s in 0..src.len() { if left == 0 { break } if !of_pip.contains(&s) { out.push(fix(s, 63)); left -= 1 } }
        if left > 0 { None } else { Some(out) }
    }
    fn pay(&mut self, p: P, plan: &[Pay]) {
        for x in plan { match *x {
            Pay::Pool(c, true) => self.pm(p).cpool[c] -= 1,
            Pay::Pool(c, false) => self.pm(p).pool[c] -= 1,
            Pay::Fire => self.pm(p).fire -= 1,
            Pay::Src(i, _) => self.tap(i, true),
        } }
        // mana a source made beyond what was needed stays in the pool
        let mut done: Vec<Id> = vec![];
        for x in plan { if let Pay::Src(i, c) = *x {
            let n = self.d(i).mana.first().map_or(1, |a| a.amount) as usize;
            if n < 2 || done.contains(&i) { continue }
            done.push(i);
            let used = plan.iter().filter(|y| matches!(y, Pay::Src(j, _) if *j == i)).count();
            self.pm(p).pool[c.trailing_zeros().min(5) as usize] += (n - used.min(n)) as u8;
        } }
    }
    pub fn pay_mana(&mut self, p: P, cost: &Mana) -> bool { match self.plan(p, cost, false, NONE) { Some(x) => { self.pay(p, &x); true } None => false } }

    // ---------- targets ----------
    pub fn legal_target(&self, s: &TSpec, t: Tgt, you: P, src: Id) -> bool {
        match t {
            Tgt::Player(_) => s.zones & Z_PL != 0 && (s.ok)(self, t, you, src),
            Tgt::Obj(i, z) => {
                let o = self.o(i);
                if o.zcc != z { return false }
                let zone = match o.zone { Zone::Battlefield => Z_BF, Zone::Stack => Z_ST, Zone::Graveyard => Z_GY, _ => 0 };
                s.zones & zone != 0 && !(zone == Z_BF && o.ctrl != you && self.ch(i).has(HEXPROOF) && !self.exposed(i)) && (s.ok)(self, t, you, src)
            }
        }
    }
    pub fn cands(&self, s: &TSpec, you: P, src: Id) -> Vec<Tgt> {
        let mut v = vec![];
        if s.zones & Z_PL != 0 { for p in [1 - you, you] { v.push(Tgt::Player(p)) } }
        if s.zones & Z_BF != 0 { v.extend(self.bf.iter().map(|i| self.tgt(*i))) }
        if s.zones & Z_ST != 0 { v.extend(self.stack.iter().filter_map(|i| i.spell).map(|i| self.tgt(i))) }
        if s.zones & Z_GY != 0 { for p in 0..2 { v.extend(self.pl[p].gy.iter().map(|i| self.tgt(*i))) } }
        v.retain(|t| self.legal_target(s, *t, you, src));
        v
    }
    fn targets_exist(&self, specs: &[TSpec], you: P, src: Id) -> bool { specs.iter().all(|s| s.min == 0 || self.cands(s, you, src).len() >= s.min as usize) }
    pub fn ask(&mut self, player: P, kind: DK, prompt: &'static str, src: Id, opts: Vec<Opt>) { self.ask_l(player, kind, prompt, src, opts, vec![]) }
    pub fn ask_l(&mut self, player: P, kind: DK, prompt: &'static str, src: Id, opts: Vec<Opt>, labels: Vec<&'static str>) {
        debug_assert!(!opts.is_empty(), "no options for {prompt}");
        self.dec = Some(Decision { player, kind, prompt, src, opts, labels });
    }
    /// Target selection, one at a time. Returns false while waiting for an answer.
    fn choose_targets(&mut self, specs: &'static [TSpec], ctx: &mut Ctx, slot: &mut usize, auto: bool) -> bool {
        while *slot < specs.len() {
            let s = &specs[*slot];
            match self.ans.take() {
                Some(Opt { ty: OT::Target, tgt: Some(t), .. }) => ctx.tg.push((*slot as u8, t)),
                Some(_) => { *slot += 1; continue }
                None => {}
            }
            let have = ctx.tg.iter().filter(|t| t.0 as usize == *slot).count();
            if have >= s.max as usize { *slot += 1; continue }
            let mut c = self.cands(s, ctx.you, ctx.src);
            c.retain(|t| !ctx.tg.contains(&(*slot as u8, *t)));
            if c.is_empty() { *slot += 1; continue }
            if c.len() == 1 && s.min == 1 && s.max == 1 && (auto || matches!(c[0], Tgt::Player(_))) { ctx.tg.push((*slot as u8, c[0])); *slot += 1; continue }
            let mut o: Vec<Opt> = c.iter().map(|t| Opt::new(OT::Target).tgt(*t)).collect();
            if have >= s.min as usize { o.push(Opt::new(OT::Done)) }
            self.ask(ctx.you, DK::Target, s.prompt, ctx.src, o);
            return false;
        }
        true
    }

    // ---------- what can be done now ----------
    fn sorcery_time(&self, p: P) -> bool { self.active == p && self.stack.is_empty() && matches!(self.step, Step::Main1 | Step::Main2) }
    /// The face that is cast.
    pub fn face(&self, id: Id, via: Via) -> u16 {
        match via { Via::Adventure => self.d(id).adv_ix.unwrap(), Via::Prepared => self.d(id).prep_ix.unwrap(), _ => self.o(id).def }
    }
    pub fn cast_cost(&self, id: Id, via: Via, h: Ch, p: P) -> Mana {
        let f = &db().cards[self.face(id, via) as usize];
        let mut m = match via {
            Via::Plotted => Mana::default(),
            Via::PlotAction => return f.plot.clone().unwrap(),
            Via::Warp => f.warp.clone().unwrap(),
            Via::Flashback => f.flashback.clone().unwrap_or_else(|| f.cost.clone()),
            _ => f.cost.clone(),
        };
        m.gen += h.x * m.x as i32;
        if h.kicked { m = m.plus(f.kicker.as_ref().unwrap()) }
        if let Some(c) = f.modes.get(h.mode).and_then(|x| x.cost.as_ref()) { m = m.plus(c) }
        if let Some(a) = f.adds.get(h.add) { m = m.plus(&a.cost.mana) }
        if let Some(c) = f.self_cost { m.gen += c(self, id, p) }
        for &i in &self.bf { if let Some(c) = self.d(i).cost_mod { if !self.ch(i).noabil { m.gen += c(self, i, id, p) } } }
        m.gen = m.gen.max(0);
        // "mana of any type can be spent"
        if self.o(id).zone == Zone::Exile && (self.o(id).may_play.is_some() || self.o(id).owner != p) { m.gen += m.pips.len() as i32; m.pips.clear() }
        m
    }
    /// Can it be cast with these choices: a legal target, costs that can be paid, enough mana?
    pub fn choice_ok(&self, p: P, id: Id, via: Via, h: Ch) -> bool {
        let f = &db().cards[self.face(id, via) as usize];
        f.modes.get(h.mode).map_or(true, |m| self.targets_exist(&m.targets, p, id))
            && f.adds.get(h.add).map_or(true, |a| self.extra_ok(p, &a.cost, id))
            && self.cast_plan(p, id, via, h).is_some()
    }
    /// The first set of choices that works.
    pub fn first_choice(&self, p: P, id: Id, via: Via) -> Option<Ch> {
        let f = &db().cards[self.face(id, via) as usize];
        for mode in 0..f.modes.len().max(1) { for add in 0..f.adds.len().max(1) { let h = Ch { mode, add, ..Ch::default() }; if self.choice_ok(p, id, via, h) { return Some(h) } } }
        None
    }
    pub fn can_cast(&self, p: P, id: Id, via: Via) -> bool { self.can_cast_when(p, id, via, false) }
    /// `flash`: may be cast any time an instant could be.
    fn can_cast_when(&self, p: P, id: Id, via: Via, flash: bool) -> bool {
        let f = &db().cards[self.face(id, via) as usize];
        if f.is(LAND) { return false }
        let fast = flash || (f.is(INSTANT) || f.kw & FLASH != 0) && !matches!(via, Via::Plotted | Via::PlotAction);
        if !fast && !self.sorcery_time(p) { return false }
        if via == Via::PlotAction { return self.cast_plan(p, id, via, Ch::default()).is_some() }
        if let Some(e) = &f.enchant { if self.cands(e, p, id).is_empty() { return false } }
        if let Some(c) = &f.extra_cost { if !self.extra_ok(p, c, id) { return false } }
        self.first_choice(p, id, via).is_some()
    }
    /// How a spell would be paid for. Casting and the preview both use this.
    pub fn cast_plan(&self, p: P, id: Id, via: Via, h: Ch) -> Option<Vec<Pay>> {
        let creature = db().cards[self.face(id, via) as usize].is(CREATURE) && via != Via::PlotAction;
        self.plan(p, &self.cast_cost(id, via, h, p), creature, NONE)
    }
    pub fn act_plan(&self, p: P, id: Id, k: usize) -> Option<Vec<Pay>> {
        let c = &self.d(id).acts[k].cost;
        self.plan_with(p, &c.mana, false, if c.tap || c.sac_self { id } else { NONE }, c.waterbend)
    }
    /// A Jace to behold: one you control, or one in hand to reveal.
    pub fn jace_to_behold(&self, p: P, not: Id) -> Option<Id> {
        let j = crate::cards::jace();
        self.bf.iter().copied().find(|i| self.o(*i).ctrl == p && self.ch(*i).subs & j != 0).or_else(|| self.p(p).hand.iter().copied().find(|i| *i != not && self.d(*i).subs & j != 0))
    }
    /// The parts of a cost other than mana and tapping.
    pub fn extra_ok(&self, p: P, c: &Cost, src: Id) -> bool {
        let gy = || self.p(p).gy.iter().copied().filter(move |i| *i != src);
        c.sac.map_or(true, |(n, f, _)| self.bf.iter().filter(|i| self.o(**i).ctrl == p && f(self, **i, p, src)).count() >= n as usize)
            && self.p(p).hand.iter().filter(|i| **i != src).count() >= c.discard as usize
            && (c.life == 0 || self.can_pay_life(p, c.life))
            && gy().count() >= c.gy_exile as usize
            && (c.evidence == 0 || gy().map(|i| self.mv(i)).sum::<i32>() >= c.evidence as i32)
            && (c.blight == 0 || self.creatures(p).next().is_some())
            && (!c.behold_jace || self.jace_to_behold(p, src).is_some())
    }
    fn can_act(&self, p: P, id: Id, k: usize) -> bool {
        let a = &self.d(id).acts[k];
        let o = self.o(id);
        let now = a.cost.loyalty.is_some() && self.p(p).jace_flash && self.ch(id).subs & crate::cards::jace() != 0;
        if (a.sorcery || a.cost.loyalty.is_some()) && !now && !self.sorcery_time(p) { return false }
        if a.cost.loyalty.is_some_and(|l| o.loyalty as i32 + l < 0 || o.used & 0x8000 != 0) { return false }
        if a.once_per_turn && o.used & (1 << (8 + k)) != 0 { return false }
        if a.exhaust && o.spent & (1 << k) != 0 { return false }
        if a.cost.tap && (o.tapped || (o.sick && self.ch(id).is(CREATURE) && !self.ch(id).has(HASTE))) { return false }
        if self.hamlet(id) { return false }
        a.cond.map_or(true, |c| c(self, id)) && self.targets_exist(&a.targets, p, id) && self.extra_ok(p, &a.cost, id) && self.act_plan(p, id, k).is_some()
    }
    /// Everything player p can do with priority. Returns the options and whether any is more than passing or making mana.
    pub fn priority_opts(&self, p: P) -> (Vec<Opt>, bool) {
        let mut v = vec![];
        let pl = self.p(p);
        let land_ok = self.sorcery_time(p) && pl.land_plays > 0;
        for &id in &pl.hand {
            let d = self.d(id);
            if d.is(LAND) { if land_ok { v.push(Opt::new(OT::PlayLand).card(id)) } }
            else if self.can_cast(p, id, Via::Normal) { v.push(Opt::new(OT::Cast).card(id)) }
            if d.adv_ix.is_some() && self.can_cast(p, id, Via::Adventure) { v.push(Opt::new(OT::Cast).card(id).via(Via::Adventure)) }
            if d.warp.is_some() && self.can_cast(p, id, Via::Warp) { v.push(Opt::new(OT::Cast).card(id).via(Via::Warp)) }
            if d.plot.is_some() && self.can_cast(p, id, Via::PlotAction) { v.push(Opt::new(OT::Cast).card(id).via(Via::PlotAction)) }
        }
        for &id in &pl.gy {
            if (self.o(id).fb || self.d(id).flashback.is_some()) && self.can_cast(p, id, Via::Flashback) { v.push(Opt::new(OT::Cast).card(id).via(Via::Flashback)) }
        }
        for &id in &pl.exile {
            let o = self.o(id);
            match o.exile_play {
                Some(Via::Plotted) if self.turn > o.exile_turn && self.can_cast(p, id, Via::Plotted) => v.push(Opt::new(OT::Cast).card(id).via(Via::Plotted)),
                Some(Via::Warp) if self.turn > o.exile_turn && self.can_cast(p, id, Via::FromExile) => v.push(Opt::new(OT::Cast).card(id).via(Via::FromExile)),
                Some(Via::Adventure) => if self.d(id).is(LAND) { if land_ok { v.push(Opt::new(OT::PlayLand).card(id)) } } else if self.can_cast(p, id, Via::FromExile) { v.push(Opt::new(OT::Cast).card(id).via(Via::FromExile)) },
                _ => {}
            }
        }
        if self.sees_top(p) { if let Some(&id) = pl.lib.last() {
            if self.d(id).is(LAND) { if land_ok { v.push(Opt::new(OT::PlayLand).card(id)) } }
            else if self.d(id).subs & crate::cards::bird() != 0 && self.can_cast(p, id, Via::FromExile) { v.push(Opt::new(OT::Cast).card(id).via(Via::FromExile)) }
        } }
        // cards another player owns, exiled face down for you, or exiled with a permanent that lets you cast them
        for q in 0..2 { for &id in &self.pl[q].exile {
            if self.o(id).may_play != Some(p) { continue }
            if self.d(id).is(LAND) { if land_ok { v.push(Opt::new(OT::PlayLand).card(id)) } } else if self.can_cast(p, id, Via::FromExile) { v.push(Opt::new(OT::Cast).card(id).via(Via::FromExile)) }
        } }
        if self.active == p { for &(s, sz, c, cz) in &self.with {
            let ok = self.o(s).zcc == sz && self.on_bf(s) && self.o(s).ctrl == p && !self.ch(s).noabil && self.d(s).cast_exiled && self.o(c).zcc == cz && self.o(c).zone == Zone::Exile;
            if ok && self.can_cast_when(p, c, Via::FromExile, true) { v.push(Opt::new(OT::Cast).card(c).via(Via::FromExile)) }
        } }
        for &id in &self.bf {
            if self.o(id).ctrl != p || self.ch(id).noabil { continue }
            for k in 0..self.d(id).acts.len() { if self.can_act(p, id, k) { v.push(Opt::new(OT::Activate).card(id).n(k as i32)) } }
            if self.o(id).prepared && self.d(id).prep_ix.is_some() && self.can_cast(p, id, Via::Prepared) { v.push(Opt::new(OT::Cast).card(id).via(Via::Prepared)) }
        }
        let real = !v.is_empty();
        v.push(Opt::new(OT::Pass));
        if real { for &id in &self.bf {
            if self.o(id).ctrl != p || !self.untapped_for_mana(id) { continue }
            if self.hamlet(id) && self.mana_mask(id, true) == C { v.push(Opt::new(OT::Mana).card(id).n(31 * 8 + 5)); continue }
            for (k, m) in self.d(id).mana.iter().enumerate() {
                if m.cond.map_or(false, |c| !c(self, id)) { continue }
                for c in 0..6 { if m.mask & (1 << c) != 0 { v.push(Opt::new(OT::Mana).card(id).n((k * 8 + c) as i32)) } }
            }
        } }
        (v, real)
    }
    /// Like Arena without full control: stop only where it usually matters.
    fn stop_here(&self, p: P) -> bool {
        if self.full_control[p as usize] { return true }
        match self.stack.last() {
            Some(t) => t.ctx.you != p,
            None => {
                let m = self.stops[p as usize][(self.active != p) as usize];
                m & (1 << self.step as u16) != 0 && (!matches!(self.step, Step::Attackers | Step::Blockers) || self.attackers().next().is_some())
            }
        }
    }

    // ---------- main loop ----------
    pub fn act(&mut self, i: usize) {
        let d = self.dec.take().expect("no decision is open");
        let o = d.opts[i];
        if d.kind == DK::Priority { self.do_priority(d.player, o) } else { self.ans = Some(o) }
        self.run();
    }
    pub fn run(&mut self) {
        loop {
            self.refresh();
            if self.winner.is_some() { self.dec = None; return }
            if self.dec.is_some() { return }
            if let Some(f) = self.frames.pop() { self.exec(f); continue }
            if self.step != Step::Mulligan && self.sba() { continue }
            if !self.pending.is_empty() && self.step != Step::Mulligan { self.put_trigger(); continue }
            if !self.begun { self.begun = true; self.passes = 0; self.prio = self.active; self.begin_step(); continue }
            if self.passes >= 2 {
                if self.stack.is_empty() { self.next_step() } else { self.resolve_top(); self.passes = 0; self.prio = self.active }
                continue;
            }
            let p = self.prio;
            if self.stop_here(p) {
                let (v, real) = self.priority_opts(p);
                if real { self.ask(p, DK::Priority, "Choose what to do", NONE, v); return }
            }
            self.passes += 1;
            self.prio = 1 - p;
        }
    }
    fn do_priority(&mut self, p: P, o: Opt) {
        match o.ty {
            OT::Pass => { self.passes += 1; self.prio = 1 - p }
            OT::Mana => {
                let (k, c) = (o.n as usize / 8, o.n as usize % 8);
                let (only, n) = self.d(o.card).mana.get(k).map_or((false, 1), |m| (m.creature_only, m.amount));
                self.tap(o.card, true);
                if only { self.pm(p).cpool[c] += n } else { self.pm(p).pool[c] += n }
            }
            OT::PlayLand => {
                self.pm(p).land_plays -= 1;
                self.passes = 0;
                self.say(|g| format!("{} plays {}", g.pname(p), g.d(o.card).name));
                self.frames.push(Frame::PlayLand { id: o.card, p });
            }
            OT::Cast | OT::Activate => {
                self.passes = 0;
                let ctx = Ctx::new(self, o.card, p);
                self.frames.push(Frame::Cast(Box::new(CastF { id: o.card, via: o.via, act: if o.ty == OT::Activate { Some(o.n as usize) } else { None }, stage: 0, slot: 0, ctx, picks: vec![] })));
            }
            _ => unreachable!(),
        }
    }
    fn put_trigger(&mut self) {
        // active player's triggers go on the stack first, so they resolve last
        let a = self.active;
        let i = self.pending.iter().position(|x| x.ctx.you == a).unwrap_or(0);
        let who = self.pending[i].ctx.you;
        let same: Vec<usize> = (0..self.pending.len()).filter(|k| self.pending[*k].ctx.you == who).collect();
        if self.full_control[who as usize] && same.len() > 1 {
            match self.ans.take() {
                Some(o) => { let pend = self.pending.remove(o.n as usize); self.frames.push(Frame::PutTrig { pend, slot: 0 }) }
                None => {
                    let opts = same.iter().map(|k| Opt::new(OT::Card).card(self.pending[*k].ctx.src).n(*k as i32)).collect();
                    self.ask(who, DK::ChooseCard, "Put which trigger on the stack first? It resolves last", NONE, opts);
                }
            }
            return;
        }
        let pend = self.pending.remove(i);
        self.frames.push(Frame::PutTrig { pend, slot: 0 });
    }

    fn next_step(&mut self) {
        use Step::*;
        for p in 0..2 { self.pl[p].pool = [0; 6]; self.pl[p].cpool = [0; 6] }
        let att = self.attackers().next().is_some();
        self.step = match self.step {
            Mulligan => { Untap }
            Untap => Upkeep, Upkeep => Draw, Draw => Main1, Main1 => CombatBegin, CombatBegin => Attackers,
            Attackers => if att { Blockers } else { CombatEnd },
            Blockers => if att { Damage } else { CombatEnd },
            Damage => if self.first_done { Damage } else { CombatEnd },
            CombatEnd => {
                self.first_done = false;
                for p in 0..2 { self.pl[p].fire = 0 }
                for k in 0..self.bf.len() { let i = self.bf[k]; let o = self.om(i); o.attacking = None; o.blocking = NONE; o.blocked = false }
                Main2
            }
            Main2 => End, End => Cleanup,
            Cleanup if self.extra_cleanup => { self.extra_cleanup = false; Cleanup }
            Cleanup => { self.turn += 1; self.active = self.extra_turns.pop().unwrap_or(1 - self.active); Untap }
        };
        self.begun = false;
        self.dirty = true;
        let (s, t, a) = (self.step, self.turn, self.active);
        self.event(|| json!({"t":"step","step":s.name(),"turn":t,"active":a}));
    }
    fn begin_step(&mut self) {
        let a = self.active;
        match self.step {
            Step::Untap => {
                self.nonland_left = false; self.warped = false; self.exiled_now = false;
                for p in 0..2 { let pl = &mut self.pl[p]; pl.gained = 0; pl.lost = 0; pl.descended = false; pl.jace_flash = false; pl.spells = 0; pl.draws = 0; pl.land_plays = (p == a as usize) as i32 }
                self.floats.retain(|f| !(f.dur == Dur::YourNextTurn && f.you == a));
                let turn = self.turn;
                self.say(|g| format!("Turn {turn}: {}", g.pname(a)));
                for k in 0..self.bf.len() {
                    let i = self.bf[k];
                    self.om(i).used = 0;
                    if self.o(i).ctrl == a { self.om(i).sick = false; self.tap(i, false) }
                }
                self.passes = 2;
                self.dirty = true;
            }
            Step::Draw => { if self.turn > 1 { self.draw(a, 1) } self.emit(Ev::Step(Step::Draw, a)) }
            Step::Upkeep | Step::Main1 | Step::CombatBegin | Step::Main2 => { let s = self.step; if s == Step::Main1 { for i in self.bf.clone() { if self.o(i).ctrl == a && !self.d(i).chapters.is_empty() { self.add_lore(i) } } } self.emit(Ev::Step(s, a)) }
            Step::Attackers => if self.creatures(a).any(|i| self.can_attack(i)) { self.frames.push(Frame::Attack) },
            Step::Blockers => {
                let d = 1 - a;
                let any = self.creatures(d).any(|b| self.attackers().any(|x| self.can_block(b, x)));
                if any { self.frames.push(Frame::Block) }
            }
            Step::Damage => {
                let fs = !self.first_done && self.bf.iter().any(|i| (self.o(*i).attacking.is_some() || self.o(*i).blocking != NONE) && self.ch(*i).kw & (FIRST_STRIKE | DOUBLE_STRIKE) != 0);
                let regular_after_first = self.first_done;
                self.first_done = fs;
                let mut lists = vec![];
                for x in self.attackers().collect::<Vec<_>>() {
                    if !self.o(x).blocked || !self.strikes(x, fs, regular_after_first) { continue }
                    let bl: Vec<Id> = self.bf.iter().copied().filter(|b| self.o(*b).blocking == x).collect();
                    lists.push(Split { att: x, left: self.ch(x).p as i32, open: bl, done: vec![] });
                }
                // stash the kind of step in the frame: first strike, or regular
                self.frames.push(Frame::Damage { first: fs, lists });
                if regular_after_first { self.passes = 0 }
                self.regular_after = regular_after_first;
            }
            Step::End => {
                self.emit(Ev::Step(Step::End, a));
                for k in 0..self.bf.len() {
                    let i = self.bf[k];
                    if self.o(i).warped { self.om(i).warped = false; let ctx = Ctx::new(self, i, self.o(i).ctrl); self.pending.push(Pend { ctx, trig: crate::cards::warp_exile() }) }
                }
            }
            Step::Cleanup => { self.passes = 2; self.frames.push(Frame::CleanupDiscard) }
            Step::CombatEnd | Step::Mulligan => {}
        }
    }

    // ---------- combat ----------
    pub fn attackers(&self) -> impl Iterator<Item = Id> + '_ { self.bf.iter().copied().filter(|i| self.o(*i).attacking.is_some()) }
    pub fn can_attack(&self, i: Id) -> bool {
        let (o, c) = (self.o(i), self.ch(i));
        c.is(CREATURE) && !o.tapped && (!o.sick || c.has(HASTE)) && !c.has(DEFENDER)
    }
    pub fn can_block(&self, b: Id, a: Id) -> bool {
        let (bc, ac) = (self.ch(b), self.ch(a));
        if (bc.kw | ac.kw) & SPIRITS_ONLY != 0 { let s = crate::cards::spirit(); if (bc.has(SPIRITS_ONLY) && ac.subs & s == 0) || (ac.has(SPIRITS_ONLY) && bc.subs & s == 0) { return false } }
        bc.is(CREATURE) && !self.o(b).tapped && !bc.has(CANT_BLOCK) && !ac.has(UNBLOCKABLE) && (!ac.has(FLYING) || bc.kw & (FLYING | REACH) != 0)
    }
    fn strikes(&self, i: Id, first: bool, after_first: bool) -> bool {
        let k = self.ch(i).kw;
        if first { k & (FIRST_STRIKE | DOUBLE_STRIKE) != 0 } else if after_first { k & FIRST_STRIKE == 0 || k & DOUBLE_STRIKE != 0 } else { true }
    }
    fn lethal(&self, a: Id, b: Id) -> i32 {
        let need = (self.ch(b).t - self.o(b).damage).max(0) as i32;
        if self.ch(a).has(DEATHTOUCH) { need.min(1) } else { need }
    }
    fn combat_damage(&mut self, first: bool, lists: Vec<Split>) {
        let after = self.regular_after;
        let mut out = vec![];
        for x in self.attackers().collect::<Vec<_>>() {
            if !self.strikes(x, first, after) { continue }
            let def = self.o(x).attacking.unwrap();
            if !self.o(x).blocked { out.push((x, def, self.ch(x).p as i32)); continue }
            let Some(l) = lists.iter().find(|l| l.att == x) else { continue };
            for &(b, n) in &l.done { out.push((x, self.tgt(b), n)) }
            if self.ch(x).has(TRAMPLE) { out.push((x, def, l.left)) }
        }
        for b in self.bf.clone() {
            let x = self.o(b).blocking;
            if x != NONE && self.on_bf(x) && self.o(x).attacking.is_some() && self.strikes(b, first, after) { out.push((b, self.tgt(x), self.ch(b).p as i32)) }
        }
        self.deal(&out, true);
    }

    // ---------- frames: steps of the game that can wait for a choice ----------
    fn exec(&mut self, f: Frame) {
        match f {
            Frame::Mull { p, taken, stage } => self.mulligan(p, taken, stage),
            Frame::Opening { p, mut asked } => {
                if let Some(o) = self.ans.take() { if o.n == 1 { self.say(|g| format!("{} begins with {} on the battlefield", g.pname(p), g.d(o.card).name)); self.enter(o.card, p, NONE, false) } }
                if let Some(c) = self.p(p).hand.iter().copied().find(|c| self.d(*c).leyline && !asked.contains(c)) {
                    asked.push(c);
                    self.ask_l(p, DK::Mode, "Begin the game with this card on the battlefield?", c, vec![Opt::new(OT::Mode).card(c).n(1), Opt::new(OT::Mode).card(c).n(0)], vec!["No", "Yes"]);
                    self.frames.push(Frame::Opening { p, asked });
                }
            }
            Frame::Cast(c) => self.cast_step(*c),
            Frame::PutTrig { mut pend, mut slot } => {
                let t = pend.trig;
                if slot == 0 && self.ans.is_none() && !self.targets_exist(&t.targets, pend.ctx.you, pend.ctx.src) { return }
                if !self.choose_targets(&t.targets, &mut pend.ctx, &mut slot, true) { self.frames.push(Frame::PutTrig { pend, slot }); return }
                self.uid += 1;
                let (uid, src, you) = (self.uid, pend.ctx.src, pend.ctx.you);
                let tg = pend.ctx.tg.clone();
                let tn = self.d(src).name;
                self.stack.push(StackItem { uid, spell: None, via: Via::Normal, ctx: pend.ctx, eff: &t.eff, specs: &t.targets, iff: t.iff, text: t.text });
                self.event(|| json!({"t":"trigger","id":uid,"source":src,"name":tn,"controller":you}));
                self.targeted(&tg, you, uid);
                self.passes = 0; self.prio = self.active;
                if self.step == Step::Cleanup { self.extra_cleanup = true }
                self.say(|_| format!("{tn} triggers: {}", t.text));
            }
            Frame::Res { mut ctx, mut ops, spell, uid } => {
                while let Some(op) = ops.pop() {
                    if let Eff::Seq(v) = op { ops.extend(v.iter().rev()); continue }
                    if !self.effect(op, &mut ctx, &mut ops) { ops.push(op); self.frames.push(Frame::Res { ctx, ops, spell, uid }); return }
                    self.refresh();
                }
                if let Some((id, via)) = spell { self.leave_stack(id, via) }
            }
            Frame::AuraReturn(c) => {
                let you = self.o(c).owner;
                let e = self.d(c).enchant.as_ref().unwrap();
                if let Some(Opt { tgt: Some(Tgt::Obj(h, _)), .. }) = self.ans.take() { self.enter(c, you, h, false); return }
                let v = self.cands(e, you, c);
                if v.is_empty() { return }
                self.ask(you, DK::Target, "Attach the returning Aura to", c, v.iter().map(|t| Opt::new(OT::Target).tgt(*t)).collect());
                self.frames.push(Frame::AuraReturn(c));
            }
            Frame::Legend(p, def) => {
                let v: Vec<Id> = self.bf.iter().copied().filter(|i| self.o(*i).def == def && self.o(*i).ctrl == p).collect();
                match self.ans.take() {
                    Some(o) => { let die: Vec<Id> = v.into_iter().filter(|i| *i != o.card).collect(); self.say(|g| format!("Legend rule: only one {} stays", g.d(o.card).name)); self.move_many(&die, Zone::Graveyard) }
                    None => { self.ask(p, DK::ChooseCard, "Legend rule: choose the one to keep", NONE, v.iter().map(|i| Opt::new(OT::Card).card(*i)).collect()); self.frames.push(Frame::Legend(p, def)) }
                }
            }
            Frame::PlayLand { id, p } => {
                let d = self.d(id);
                let mut tapped = false;
                if let Some(ch) = d.land_choice {
                    let a = self.ans.take();
                    match (ch, a) {
                        (LandChoice::PayLife(n), Some(o)) => if o.n == 1 { self.pay_life(p, n) } else { tapped = true },
                        (LandChoice::BeholdJace, Some(o)) => if o.n == 1 { self.say(|g| format!("{} reveals a Jace card", g.pname(p))) } else { tapped = true },
                        (LandChoice::PayLife(n), None) => if self.can_pay_life(p, n) {
                            self.ask_l(p, DK::Mode, "Pay 2 life, or this land enters tapped", id, vec![Opt::new(OT::Mode).n(1), Opt::new(OT::Mode).n(0)], vec!["Enter tapped", "Pay 2 life"]);
                            self.frames.push(Frame::PlayLand { id, p });
                            return;
                        } else { tapped = true },
                        (LandChoice::BeholdJace, None) => match self.jace_to_behold(p, id) {
                            Some(j) if self.on_bf(j) => {}
                            Some(_) => {
                                self.ask_l(p, DK::Mode, "Reveal a Jace card from your hand, or this land enters tapped", id, vec![Opt::new(OT::Mode).n(1), Opt::new(OT::Mode).n(0)], vec!["Enter tapped", "Reveal Jace"]);
                                self.frames.push(Frame::PlayLand { id, p });
                                return;
                            }
                            None => tapped = true,
                        },
                    }
                }
                self.enter(id, p, NONE, tapped);
            }
            Frame::Attack => self.attack_step(),
            Frame::Block => self.block_step(),
            Frame::Damage { first, mut lists } => {
                if let Some(o) = self.ans.take() {
                    let l = lists.iter_mut().find(|l| !l.open.is_empty()).unwrap();
                    l.open.retain(|b| *b != o.card); l.done.push((o.card, o.n)); l.left -= o.n;
                }
                let mut ask = None;
                for l in lists.iter_mut() {
                    if l.left <= 0 { l.open.clear() }
                    let need: i32 = l.open.iter().map(|b| self.lethal(l.att, *b)).sum();
                    if l.open.len() <= 1 || l.left >= need {
                        // one blocker left, or enough for all of them: nothing to decide
                        let tramp = self.ch(l.att).has(TRAMPLE);
                        let n = l.open.len();
                        for (k, b) in std::mem::take(&mut l.open).into_iter().enumerate() {
                            let x = if k + 1 == n && !tramp { l.left } else { l.left.min(self.lethal(l.att, b)) };
                            l.done.push((b, x)); l.left -= x;
                        }
                    } else { ask = Some(l.clone()); break }
                }
                if let Some(l) = ask {
                    let mut v = vec![];
                    for &b in &l.open {
                        let k = self.lethal(l.att, b);
                        // the amount that kills comes first
                        if k > 0 && k <= l.left { v.push(Opt::new(OT::Card).card(b).n(k)) }
                        for n in (1..=l.left).rev() { if n != k { v.push(Opt::new(OT::Card).card(b).n(n)) } }
                    }
                    self.ask(self.active, DK::ChooseCard, "Divide the combat damage among the blockers", l.att, v);
                    self.frames.push(Frame::Damage { first, lists });
                } else { self.combat_damage(first, lists) }
            }
            Frame::CleanupDiscard => {
                let a = self.active;
                if let Some(o) = self.ans.take() { self.discard(o.card) }
                if self.p(a).hand.len() > 7 {
                    let v = self.p(a).hand.iter().map(|c| Opt::new(OT::Card).card(*c)).collect();
                    self.ask(a, DK::ChooseCard, "Discard down to seven cards", NONE, v);
                    self.frames.push(Frame::CleanupDiscard);
                    return;
                }
                for k in 0..self.bf.len() { let i = self.bf[k]; let o = self.om(i); o.damage = 0; o.dt = false }
                for p in 0..2 { for k in 0..self.pl[p].gy.len() { let i = self.pl[p].gy[k]; self.om(i).fb = false } }
                self.floats.retain(|f| f.dur != Dur::Eot);
                self.dirty = true;
            }
        }
    }
    fn mulligan(&mut self, p: P, mut taken: u8, mut stage: u8) {
        if let Some(o) = self.ans.take() { match o.ty {
            OT::Keep => { stage = 1; self.say(|g| format!("{} keeps {} cards", g.pname(p), 7 - taken)) }
            OT::Mulligan => {
                taken += 1;
                self.say(|g| format!("{} takes a mulligan", g.pname(p)));
                let h = self.p(p).hand.clone();
                self.move_many(&h, Zone::Library);
                self.shuffle(p);
                for _ in 0..7 { let c = *self.p(p).lib.last().unwrap(); self.move_to(c, Zone::Hand) }
            }
            _ => { self.to_library_bottom(o.card); stage += 1 }
        } }
        let fr = Frame::Mull { p, taken, stage };
        if stage == 0 && taken < 7 {
            self.ask(p, DK::Mulligan, "Keep this hand?", NONE, vec![Opt::new(OT::Keep), Opt::new(OT::Mulligan)]);
            self.frames.push(fr);
        } else if stage.max(1) - 1 < taken {
            let v = self.p(p).hand.iter().map(|c| Opt::new(OT::Card).card(*c)).collect();
            self.ask(p, DK::ChooseCard, "Put a card on the bottom of your library", NONE, v);
            self.frames.push(Frame::Mull { p, taken, stage: stage.max(1) });
        }
    }
    fn attack_step(&mut self) {
        let a = self.active;
        match self.ans.take() {
            Some(o) if o.ty == OT::Attack => self.om(o.card).attacking = o.tgt,
            Some(o) if o.ty == OT::Unattack => self.om(o.card).attacking = None,
            Some(_) => {
                let v: Vec<Id> = self.attackers().collect();
                if v.is_empty() { return }
                self.say(|g| format!("{} attacks with {}", g.pname(a), v.iter().map(|i| g.d(*i).name).collect::<Vec<_>>().join(", ")));
                for &i in &v {
                    let t = self.o(i).attacking.unwrap();
                    self.event(|| json!({"t":"attack","id":i,"target":Game::tv(t)}));
                    if !self.ch(i).has(VIGILANCE) { self.tap(i, true) }
                }
                for &i in &v { self.emit(Ev::Attacks(i)) }
                self.emit(Ev::AttackDeclared(a, v.len() as i32));
                return;
            }
            None => {}
        }
        let mut defs = vec![Tgt::Player(1 - a)];
        defs.extend(self.bf.iter().filter(|i| self.ch(**i).is(PLANESWALKER) && self.o(**i).ctrl != a).map(|i| self.tgt(*i)));
        let mut v = vec![Opt::new(OT::Done)];
        for i in self.creatures(a) {
            if self.o(i).attacking.is_some() { v.push(Opt::new(OT::Unattack).card(i)) }
            else if self.can_attack(i) { for t in &defs { v.push(Opt::new(OT::Attack).card(i).tgt(*t)) } }
        }
        self.ask(a, DK::Attackers, "Choose attackers", NONE, v);
        self.frames.push(Frame::Attack);
    }
    fn block_step(&mut self) {
        let d = 1 - self.active;
        match self.ans.take() {
            Some(o) if o.ty == OT::Block => if let Some(Tgt::Obj(x, _)) = o.tgt { self.om(o.card).blocking = x },
            Some(o) if o.ty == OT::Unblock => self.om(o.card).blocking = NONE,
            Some(_) => {
                for b in self.creatures(d).collect::<Vec<_>>() {
                    let x = self.o(b).blocking;
                    if x == NONE { continue }
                    self.om(x).blocked = true;
                    self.event(|| json!({"t":"block","id":b,"target":x}));
                    self.say(|g| format!("{} blocks {}", g.d(b).name, g.d(x).name));
                }
                return;
            }
            None => {}
        }
        let att: Vec<Id> = self.attackers().collect();
        let ok = att.iter().all(|x| !self.ch(*x).has(MENACE) || self.creatures(d).filter(|b| self.o(*b).blocking == *x).count() != 1);
        let mut v = vec![];
        if ok { v.push(Opt::new(OT::Done)) }
        for b in self.creatures(d) {
            if self.o(b).blocking != NONE { v.push(Opt::new(OT::Unblock).card(b)); continue }
            for &x in &att {
                if !self.can_block(b, x) { continue }
                // a lone creature can't block a creature with menace, so don't offer it
                if self.ch(x).has(MENACE) && self.creatures(d).filter(|q| self.o(*q).blocking == x || (self.o(*q).blocking == NONE && self.can_block(*q, x))).count() < 2 { continue }
                v.push(Opt::new(OT::Block).card(b).tgt(self.tgt(x)))
            }
        }
        if v.len() == 1 && ok { return }
        self.ask(d, DK::Blockers, if ok { "Choose blockers" } else { "A creature with menace needs two or more blockers" }, NONE, v);
        self.frames.push(Frame::Block);
    }

    // ---------- casting and activating ----------
    fn cast_step(&mut self, mut c: CastF) {
        let p = c.ctx.you;
        let fdef: &'static CardDef = &db().cards[if c.act.is_some() { self.o(c.id).def } else { self.face(c.id, c.via) } as usize];
        if c.via == Via::PlotAction {
            let plan = self.cast_plan(p, c.id, c.via, Ch::default()).unwrap();
            self.pay(p, &plan);
            self.say(|g| format!("{} plots {}", g.pname(p), g.d(c.id).name));
            self.move_to(c.id, Zone::Exile);
            self.om(c.id).exile_play = Some(Via::Plotted);
            return;
        }
        let act = c.act.map(|k| &self.d(c.id).acts[k]);
        let spell = act.is_none();
        macro_rules! wait { () => {{ self.frames.push(Frame::Cast(Box::new(c))); return }} }
        let ch = |x: &Ctx| Ch { kicked: x.kicked, mode: x.mode, add: x.add, x: x.x };
        // 0: mode, 1: additional cost, 2: kicker, 3: X, 4: targets, 5: choices for costs, then pay
        if c.stage == 0 {
            if spell && fdef.modes.len() > 1 {
                match self.ans.take() {
                    Some(o) => c.ctx.mode = o.n as usize,
                    None => {
                        let ok = |k: usize| (0..fdef.adds.len().max(1)).any(|a| self.choice_ok(p, c.id, c.via, Ch { mode: k, add: a, ..Ch::default() }));
                        let v = (0..fdef.modes.len()).filter(|k| ok(*k)).map(|k| Opt::new(OT::Mode).n(k as i32)).collect();
                        self.ask_l(p, DK::Mode, "Choose what it does", c.id, v, fdef.modes.iter().map(|m| m.label).collect());
                        wait!()
                    }
                }
            }
            c.stage = 1;
        }
        if c.stage == 1 {
            if spell && !fdef.adds.is_empty() {
                match self.ans.take() {
                    Some(o) => c.ctx.add = o.n as usize,
                    None => {
                        let v: Vec<Opt> = (0..fdef.adds.len()).filter(|a| self.choice_ok(p, c.id, c.via, Ch { add: *a, ..ch(&c.ctx) })).map(|a| Opt::new(OT::Mode).n(a as i32)).collect();
                        // with a Jace on the battlefield, beholding it costs nothing
                        let free = fdef.adds[0].cost.behold_jace && v[0].n == 0 && self.jace_to_behold(p, c.id).is_some_and(|j| self.on_bf(j));
                        if v.len() == 1 || free { c.ctx.add = v[0].n as usize }
                        else { self.ask_l(p, DK::Mode, "Choose the additional cost", c.id, v, fdef.adds.iter().map(|a| a.label).collect()); wait!() }
                    }
                }
            }
            c.stage = 2;
        }
        if c.stage == 2 {
            if spell && fdef.kicker.is_some() {
                match self.ans.take() {
                    Some(o) => c.ctx.kicked = o.n == 1,
                    None => if self.cast_plan(p, c.id, c.via, Ch { kicked: true, ..ch(&c.ctx) }).is_some() {
                        self.ask_l(p, DK::Mode, "Pay the kicker cost?", c.id, vec![Opt::new(OT::Mode).n(1), Opt::new(OT::Mode).n(0)], vec!["Cast without kicker", "Cast with kicker"]);
                        wait!()
                    },
                }
            }
            c.stage = 3;
        }
        if c.stage == 3 {
            if spell && fdef.cost.x > 0 && !matches!(c.via, Via::Plotted) {
                match self.ans.take() {
                    Some(o) => c.ctx.x = o.n,
                    None => {
                        let v: Vec<Opt> = (0..30).take_while(|x| self.cast_plan(p, c.id, c.via, Ch { x: *x, ..ch(&c.ctx) }).is_some()).map(|x| Opt::new(OT::Mode).n(x)).collect();
                        self.ask(p, DK::Mode, "Choose X", c.id, v);
                        wait!()
                    }
                }
            }
            c.stage = 4;
        }
        let specs: &'static [TSpec] = match (act, &fdef.enchant) {
            (Some(a), _) => &a.targets,
            (_, Some(e)) => std::slice::from_ref(e),
            _ => fdef.modes.get(c.ctx.mode).map_or(&[], |m| &m.targets),
        };
        if c.stage == 4 {
            if !self.choose_targets(specs, &mut c.ctx, &mut c.slot, false) { wait!() }
            c.stage = 5;
        }
        let costs: Vec<&'static Cost> = match act { Some(a) => vec![&a.cost], None => fdef.extra_cost.iter().chain(fdef.adds.get(c.ctx.add).map(|a| &a.cost)).collect() };
        if let Some(o) = self.ans.take() { if o.ty == OT::Card { c.picks.push((o.n, o.card)) } }
        for e in &costs {
            let n = |k: i32| c.picks.iter().filter(|x| x.0 == k).count();
            let free = |i: &Id| *i != c.id && !c.picks.iter().any(|x| x.1 == *i);
            let q: Option<(&'static str, i32, Vec<Id>)> =
                if let Some((_, f, pr)) = e.sac.filter(|s| n(1) < s.0 as usize) { Some((pr, 1, self.bf.iter().copied().filter(|i| self.o(*i).ctrl == p && !c.picks.contains(&(1, *i)) && f(self, *i, p, c.id)).collect())) }
                else if n(0) < e.discard as usize { Some(("Discard a card as a cost", 0, self.p(p).hand.iter().copied().filter(free).collect())) }
                else if n(2) < e.gy_exile as usize { Some(("Exile cards from your graveyard as a cost", 2, self.p(p).gy.iter().copied().filter(free).collect())) }
                else if e.evidence > 0 && c.picks.iter().filter(|x| x.0 == 2).map(|x| self.mv(x.1)).sum::<i32>() < e.evidence as i32 { Some(("Collect evidence: exile cards with total mana value 6 or more", 2, self.p(p).gy.iter().copied().filter(free).filter(|i| self.mv(*i) > 0).collect())) }
                else if e.blight > 0 && n(3) == 0 { Some(("Put a -1/-1 counter on which creature?", 3, self.creatures(p).collect())) }
                else { None };
            if let Some((pr, k, v)) = q {
                self.ask(p, DK::ChooseCard, pr, c.id, v.into_iter().map(|i| Opt::new(OT::Card).card(i).n(k)).collect());
                wait!()
            }
        }
        // ---- pay ----
        let plan = match c.act { Some(k) => self.act_plan(p, c.id, k), None => self.cast_plan(p, c.id, c.via, ch(&c.ctx)) };
        let Some(plan) = plan else { debug_assert!(false, "cost became unpayable"); return };
        self.pay(p, &plan);
        for e in costs {
            if e.life > 0 { self.pay_life(p, e.life) }
            if e.tap { self.tap(c.id, true) }
            if let Some(l) = e.loyalty { let o = self.om(c.id); o.loyalty += l as i16; o.used |= 0x8000; let id = c.id; self.event(|| json!({"t":"counters","id":id,"kind":"loyalty","amount":l})) }
            if e.behold_jace { if let Some(j) = self.jace_to_behold(p, c.id) { self.say(|g| if g.on_bf(j) { format!("{} beholds their Jace", g.pname(p)) } else { format!("{} reveals {}", g.pname(p), g.d(j).name) }) } }
            if e.sac_self { self.move_to(c.id, Zone::Graveyard) }
            if e.exile_self { self.move_to(c.id, Zone::Exile) }
        }
        let of = |k: i32| c.picks.iter().filter(|x| x.0 == k).map(|x| x.1).collect::<Vec<Id>>();
        if !c.picks.is_empty() {
            self.move_many(&of(1), Zone::Graveyard);
            for d in of(0) { self.discard(d) }
            let ex = of(2);
            if !ex.is_empty() { self.say(|g| format!("{} exiles {} cards from their graveyard", g.pname(p), ex.len())); self.move_many(&ex, Zone::Exile) }
            for b in of(3) { self.add_counters(b, -1) }
        }
        self.uid += 1;
        let uid = self.uid;
        let tg = c.ctx.tg.clone();
        let on = if tg.is_empty() { String::new() } else if self.rec { format!(" on {}", tg.iter().map(|t| self.tname(t.1)).collect::<Vec<_>>().join(", ")) } else { String::new() };
        if let Some(a) = act {
            if let Some(k) = c.act { if a.once_per_turn { self.om(c.id).used |= 1 << (8 + k) } if a.exhaust { self.om(c.id).spent |= 1 << k } }
            self.say(|g| format!("{} activates {}{on}", g.pname(p), g.d(c.id).name));
            let id = c.id;
            self.event(|| json!({"t":"activate","id":uid,"source":id,"name":fdef.name,"controller":p}));
            self.stack.push(StackItem { uid, spell: None, via: Via::Normal, ctx: c.ctx, eff: &a.eff, specs, iff: None, text: a.text });
        } else {
            let sid = if c.via == Via::Prepared {
                self.om(c.id).prepared = false;
                let s = self.new_obj(self.d(c.id).prep_ix.unwrap(), p, Zone::Gone);
                self.om(s).copy = true;
                s
            } else { c.id };
            let from_lib = self.o(c.id).zone == Zone::Library;
            let fix = self.face(c.id, c.via);
            self.move_to(sid, Zone::Stack);
            { let o = self.om(sid); o.def = if c.via == Via::Prepared { o.def } else { fix }; o.ctrl = p; o.x = c.ctx.x; }
            let d = self.d(sid);
            { let o = self.om(sid); o.ch = Chars { types: d.types, colors: d.colors, ward: d.ward, p: d.p, t: d.t, kw: d.kw, subs: d.subs, noabil: false }; }
            c.ctx.src = sid; c.ctx.src_zcc = self.o(sid).zcc;
            let how = match c.via { Via::Flashback => " with flashback", Via::Warp => " for its warp cost", Via::Plotted => " (plotted)", Via::FromExile if from_lib => " from the top of their library", Via::FromExile => " from exile", _ if c.ctx.kicked => " with kicker", _ => "" };
            self.say(|g| format!("{} casts {}{how}{on}", g.pname(p), d.name));
            self.event(|| json!({"t":"cast","id":sid,"name":d.name,"controller":p}));
            if c.via == Via::Warp { self.warped = true }
            let eff = d.modes.get(c.ctx.mode).map_or(&Eff::Nop, |m| &m.eff);
            self.stack.push(StackItem { uid, spell: Some(sid), via: c.via, ctx: c.ctx, eff, specs, iff: None, text: "" });
            self.pm(p).spells += 1;
            self.emit(Ev::Cast(sid, p));
        }
        self.targeted(&tg, p, uid);
        self.passes = 0;
        self.prio = p;
    }
    fn targeted(&mut self, tg: &[(u8, Tgt)], p: P, uid: u32) {
        for (k, t) in tg.iter().enumerate() {
            if tg[..k].iter().any(|x| x.1 == t.1) { continue }
            if let Some(i) = self.same(t.1) { self.emit(Ev::Targeted(i, p, uid)) }
        }
    }
    pub fn resolve_top(&mut self) {
        let mut it = self.stack.pop().unwrap();
        let uid = it.uid;
        let had = it.ctx.tg.len();
        let (you, src) = (it.ctx.you, it.ctx.src);
        it.ctx.tg.retain(|(s, t)| self.legal_target(&it.specs[*s as usize], *t, you, src));
        let name = self.d(src).name;
        let id = it.spell.map(|s| s as u32).unwrap_or(uid);
        if (had > 0 && it.ctx.tg.is_empty()) || it.iff.is_some_and(|c| !c(self, &it.ctx)) {
            self.say(|_| format!("{name} does nothing: its target or condition is gone"));
            self.event(|| json!({"t":"fizzle","id":id,"name":name}));
            if let Some(s) = it.spell { self.leave_stack(s, if it.via == Via::Adventure { Via::Normal } else { it.via }) }
            return;
        }
        self.event(|| json!({"t":"resolve","id":id,"name":name}));
        if let Some(s) = it.spell {
            if self.d(s).is(PERMANENT) {
                let host = it.ctx.tg.iter().find_map(|t| self.same(t.1)).filter(|_| self.d(s).enchant.is_some()).unwrap_or(NONE);
                self.enter(s, you, host, false);
                if it.via == Via::Warp { self.om(s).warped = true }
                return;
            }
        }
        let sp = it.spell.map(|s| (s, it.via));
        self.frames.push(Frame::Res { ctx: it.ctx, ops: vec![it.eff], spell: sp, uid });
    }
    /// Where a finished or countered spell goes.
    pub fn leave_stack(&mut self, id: Id, via: Via) {
        if self.o(id).zone != Zone::Stack { return }
        match via {
            Via::Flashback => self.move_to(id, Zone::Exile),
            Via::Adventure => { self.move_to(id, Zone::Exile); self.om(id).exile_play = Some(Via::Adventure) }
            _ => self.move_to(id, Zone::Graveyard),
        }
    }
}
