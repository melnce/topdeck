//! Game state, zones, continuous effects, events and state-based actions.
use crate::defs::*;
use serde_json::{json, Value};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tgt { Obj(Id, u16), Player(P) }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Zone { Library, Hand, Battlefield, Graveyard, Exile, Stack, Gone }
impl Zone {
    pub fn name(self) -> &'static str {
        match self { Zone::Library => "library", Zone::Hand => "hand", Zone::Battlefield => "battlefield", Zone::Graveyard => "graveyard", Zone::Exile => "exile", Zone::Stack => "stack", Zone::Gone => "gone" }
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Via { Normal, Flashback, Plotted, PlotAction, Warp, FromExile, Adventure, Prepared }

/// Current characteristics, after continuous effects.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Chars { pub types: u16, pub colors: u8, pub ward: u8, pub p: i16, pub t: i16, pub kw: u32, pub subs: u64, pub noabil: bool }
impl Chars { pub fn is(&self, t: u16) -> bool { self.types & t != 0 } pub fn has(&self, k: u32) -> bool { self.kw & k != 0 } }

#[derive(Clone, Copy, Debug)]
pub struct Obj {
    /// current face
    pub def: u16,
    /// printed front face
    pub base: u16,
    pub owner: P,
    pub ctrl: P,
    pub zone: Zone,
    /// goes up each time the object changes zone: a card that moved is a new object
    pub zcc: u16,
    pub ch: Chars,
    pub lki: Chars,
    pub lki_plus: i16,
    pub tapped: bool,
    pub sick: bool,
    pub damage: i16,
    pub dt: bool,
    pub plus: i16,
    pub loyalty: i16,
    /// bit i: once-per-turn ability i was used this turn (triggers 0-7, activated 8-15)
    pub used: u16,
    pub attached: Id,
    pub attacking: Option<Tgt>,
    pub blocking: Id,
    pub blocked: bool,
    pub prepared: bool,
    pub copy: bool,
    /// a token, also when it is a copy of a card
    pub tok: bool,
    pub lore: u8,
    pub quest: u8,
    /// exhaust abilities already used
    pub spent: u8,
    /// X of the spell on the stack
    pub x: i32,
    /// chosen card name
    pub named: u16,
    pub facedown: bool,
    /// may play this card from exile, with mana of any type
    pub may_play: Option<P>,
    /// has flashback until end of turn
    pub fb: bool,
    /// may be cast from exile: plotted, warped, or on an adventure
    pub exile_play: Option<Via>,
    pub exile_turn: u16,
    pub warped: bool,
    pub ts: u32,
}

#[derive(Clone, Debug)]
pub struct Ctx {
    pub src: Id,
    pub src_zcc: u16,
    pub you: P,
    pub tg: Vec<(u8, Tgt)>,
    pub x: i32,
    pub kicked: bool,
    /// which additional cost was chosen
    pub add: usize,
    pub ev: Option<Tgt>,
    pub evp: P,
    pub evn: i32,
    pub mem: Vec<Tgt>,
    pub mode: usize,
    pub stage: u8,
    pub n: i32,
}
impl Ctx {
    pub fn new(g: &Game, src: Id, you: P) -> Ctx {
        Ctx { src, src_zcc: g.o(src).zcc, you, tg: vec![], x: 0, kicked: false, add: 0, ev: None, evp: you, evn: 0, mem: vec![], mode: 0, stage: 0, n: 0 }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Ev {
    Enter(Id),
    /// to zone; lki on the object
    Leave(Id, Zone),
    Dies(Id),
    Cast(Id, P),
    Attacks(Id),
    /// player, number of attackers
    AttackDeclared(P, i32),
    Damage { src: Id, sp: P, tgt: Tgt, n: i32, combat: bool },
    Gain(P, i32),
    Lose(P, i32),
    Draw(P),
    Discard(P, Id),
    Step(Step, P),
    Counters(Id, i32),
    /// object, chooser, stack item
    Targeted(Id, P, u32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd)]
pub enum Step { Mulligan, Untap, Upkeep, Draw, Main1, CombatBegin, Attackers, Blockers, Damage, CombatEnd, Main2, End, Cleanup }
const fn bit(s: Step) -> u16 { 1 << s as u16 }
/// Own turn: main phases and combat. Other player's turn: attacks, blocks and the end step.
pub const DEFAULT_STOPS: [u16; 2] = [bit(Step::Main1) | bit(Step::Main2) | bit(Step::Attackers) | bit(Step::Blockers), bit(Step::Attackers) | bit(Step::Blockers) | bit(Step::End)];
impl Step {
    pub const ALL: [Step; 13] = [Step::Mulligan, Step::Untap, Step::Upkeep, Step::Draw, Step::Main1, Step::CombatBegin, Step::Attackers, Step::Blockers, Step::Damage, Step::CombatEnd, Step::Main2, Step::End, Step::Cleanup];
    pub fn name(self) -> &'static str {
        use Step::*;
        match self { Mulligan => "mulligan", Untap => "untap", Upkeep => "upkeep", Draw => "draw", Main1 => "main1", CombatBegin => "combat_begin", Attackers => "attackers", Blockers => "blockers", Damage => "damage", CombatEnd => "combat_end", Main2 => "main2", End => "end", Cleanup => "cleanup" }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OT { Keep, Mulligan, PlayLand, Cast, Activate, Mana, Pass, Target, Done, Card, Mode, Attack, Unattack, Block, Unblock }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Opt { pub ty: OT, pub card: Id, pub tgt: Option<Tgt>, pub n: i32, pub via: Via }
impl Opt {
    pub fn new(ty: OT) -> Opt { Opt { ty, card: NONE, tgt: None, n: 0, via: Via::Normal } }
    pub fn card(mut self, c: Id) -> Opt { self.card = c; self }
    pub fn tgt(mut self, t: Tgt) -> Opt { self.tgt = Some(t); self }
    pub fn n(mut self, n: i32) -> Opt { self.n = n; self }
    pub fn via(mut self, v: Via) -> Opt { self.via = v; self }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DK { Mulligan, Priority, Target, ChooseCard, Mode, Attackers, Blockers }
#[derive(Clone, Debug)]
pub struct Decision { pub player: P, pub kind: DK, pub prompt: &'static str, pub src: Id, pub opts: Vec<Opt>, pub labels: Vec<&'static str> }

#[derive(Clone)]
pub struct StackItem {
    pub uid: u32,
    pub spell: Option<Id>,
    pub via: Via,
    pub ctx: Ctx,
    pub eff: &'static Eff,
    pub specs: &'static [TSpec],
    pub iff: Option<CtxCond>,
    pub text: &'static str,
}
#[derive(Clone)]
pub struct Pend { pub ctx: Ctx, pub trig: &'static Trig }

#[derive(Clone)]
pub enum Frame {
    Mull { p: P, taken: u8, stage: u8 },
    Opening { p: P, asked: Vec<Id> },
    Cast(Box<CastF>),
    PutTrig { pend: Pend, slot: usize },
    Res { ctx: Ctx, ops: Vec<&'static Eff>, spell: Option<(Id, Via)>, uid: u32 },
    AuraReturn(Id),
    Legend(P, u16),
    PlayLand { id: Id, p: P },
    Attack,
    Block,
    Damage { first: bool, /// attacker, damage left, blockers without damage yet, damage assigned
        lists: Vec<Split> },
    CleanupDiscard,
}
#[derive(Clone)]
pub struct Split { pub att: Id, pub left: i32, pub open: Vec<Id>, pub done: Vec<(Id, i32)> }
#[derive(Clone)]
pub struct CastF { pub id: Id, pub via: Via, pub act: Option<usize>, pub stage: u8, pub slot: usize, pub ctx: Ctx, /// (kind, card): 0 discard, 1 sacrifice, 2 exile from graveyard, 3 -1/-1 counter
    pub picks: Vec<(i32, Id)> }

#[derive(Clone)]
pub struct Float { /// card that made the effect
    pub from: u16, pub id: Id, pub zcc: u16, pub p: i16, pub t: i16, pub kw: u32, pub dur: Dur, pub you: P, pub lose: bool, pub animate: Option<Animate> }
/// "becomes a 4/4 creature" effects
#[derive(Clone, Copy)]
pub struct Animate { pub types: u16, pub colors: u8, pub subs: u64, pub p: i16, pub t: i16 }

#[derive(Clone, Default)]
pub struct Player {
    pub life: i32, pub poison: i32,
    pub lib: Vec<Id>, pub hand: Vec<Id>, pub gy: Vec<Id>, pub exile: Vec<Id>,
    pub pool: [u8; 6], pub cpool: [u8; 6],
    pub land_plays: i32,
    /// mana that lasts until end of combat (firebending)
    pub fire: u8,
    /// this turn, Jace loyalty abilities work at instant speed
    pub jace_flash: bool,
    // this turn
    pub gained: i32, pub lost: i32, pub descended: bool, pub spells: i32, pub draws: i32,
    pub decked: bool,
}

#[derive(Clone)]
pub struct Game {
    pub objs: Vec<Obj>,
    pub pl: [Player; 2],
    pub bf: Vec<Id>,
    pub stack: Vec<StackItem>,
    pub turn: u16,
    pub active: P,
    pub step: Step,
    pub begun: bool,
    pub prio: P,
    pub passes: u8,
    pub first_done: bool,
    pub regular_after: bool,
    pub extra_cleanup: bool,
    pub frames: Vec<Frame>,
    pub pending: Vec<Pend>,
    pub floats: Vec<Float>,
    /// (source, its zcc, exiled card, its zcc)
    pub links: Vec<(Id, u16, Id, u16)>,
    pub returns: Vec<Id>,
    /// earthbent lands: (land, its zcc, who bent it)
    pub earth: Vec<(Id, u16, P)>,
    pub dec: Option<Decision>,
    pub ans: Option<Opt>,
    pub winner: Option<u8>, // 2 = draw
    pub nonland_left: bool,
    pub warped: bool,
    /// a card was put into exile this turn
    pub exiled_now: bool,
    pub extra_turns: Vec<P>,
    /// cards a permanent exiled for good: (source, its zcc, card, its zcc)
    pub with: Vec<(Id, u16, Id, u16)>,
    pub first: P,
    pub full_control: [bool; 2],
    /// stops[seat][0: own turn, 1: other player's turn]: bit n = stop in step n when nothing waits to resolve
    pub stops: [[u16; 2]; 2],
    pub rng: u64,
    pub ts: u32,
    pub uid: u32,
    pub dirty: bool,
    pub rec: bool,
    pub log: Vec<String>,
    pub evs: Vec<Value>,
}

impl Game {
    pub fn new(decks: [&[u16]; 2], seed: u64, first: Option<P>, rec: bool) -> Game {
        let mut g = Self::setup(decks, seed, first, rec);
        g.run();
        g
    }
    /// Shuffled up with opening hands drawn, before the first choice.
    pub fn setup(decks: [&[u16]; 2], seed: u64, first: Option<P>, rec: bool) -> Game { Self::setup_with(decks, seed, first, rec, 1) }
    /// `hands` above 1: each player looks at that many opening hands and gets the one whose number of lands
    /// is closest to the deck's share, as Arena is reported to do in best-of-one. Mulligans are plain draws.
    pub fn setup_with(decks: [&[u16]; 2], seed: u64, first: Option<P>, rec: bool, hands: usize) -> Game {
        let mut g = Game {
            objs: Vec::with_capacity(160), pl: [Player::default(), Player::default()], bf: vec![], stack: vec![], turn: 1, active: 0,
            step: Step::Mulligan, begun: true, prio: 0, passes: 0, first_done: false, regular_after: false, extra_cleanup: false, frames: vec![], pending: vec![], floats: vec![], links: vec![],
            returns: vec![], earth: vec![], dec: None, ans: None, winner: None, nonland_left: false, warped: false, exiled_now: false, extra_turns: vec![], with: vec![], first: 0, full_control: [false; 2], stops: [DEFAULT_STOPS; 2],
            rng: seed.wrapping_mul(0x9E3779B97F4A7C15) ^ 0xD1B54A32D192ED03, ts: 0, uid: 10000, dirty: true, rec, log: vec![], evs: vec![],
        };
        if g.rng == 0 { g.rng = 1 }
        for _ in 0..8 { g.rand(); }
        // ids are given out in shuffled order, so an id says nothing about the card
        let mut all: Vec<(P, u16)> = decks.iter().enumerate().flat_map(|(p, d)| d.iter().map(move |c| (p as P, *c))).collect();
        g.shuffle_vec(&mut all);
        for (p, c) in all {
            let id = g.new_obj(c, p, Zone::Library);
            g.pl[p as usize].lib.push(id);
        }
        g.first = match first { Some(f) => f & 1, None => (g.rand() & 1) as P };
        g.active = g.first;
        for p in 0..2 {
            g.pl[p].life = 20;
            g.shuffle(p as P);
            if hands > 1 {
                let lands = |g: &Game, v: &[Id]| v.iter().filter(|i| g.d(**i).is(LAND)).count() as f32;
                let lib = g.pl[p].lib.clone();
                let want = lands(&g, &lib) / lib.len().max(1) as f32 * 7.0;
                let mut best = (f32::MAX, lib);
                for _ in 0..hands {
                    g.shuffle(p as P);
                    let l = &g.pl[p].lib;
                    let off = (lands(&g, &l[l.len().saturating_sub(7)..]) - want).abs();
                    if off < best.0 { best = (off, l.clone()) }
                }
                g.pl[p].lib = best.1;
            }
            for _ in 0..7 { g.draw_raw(p as P) }
        }
        let f = g.first;
        g.say(|g| format!("{} goes first", g.pname(f)));
        g.frames.push(Frame::Opening { p: 1 - f, asked: vec![] });
        g.frames.push(Frame::Opening { p: f, asked: vec![] });
        g.frames.push(Frame::Mull { p: 1 - f, taken: 0, stage: 0 });
        g.frames.push(Frame::Mull { p: f, taken: 0, stage: 0 });
        g.begun = true;
        g.passes = 2;
        g
    }

    // ---------- small helpers ----------
    pub fn o(&self, id: Id) -> &Obj { &self.objs[id as usize] }
    pub fn om(&mut self, id: Id) -> &mut Obj { &mut self.objs[id as usize] }
    pub fn d(&self, id: Id) -> &'static CardDef { &db().cards[self.o(id).def as usize] }
    pub fn ch(&self, id: Id) -> &Chars { &self.objs[id as usize].ch }
    pub fn p(&self, p: P) -> &Player { &self.pl[p as usize] }
    pub fn pm(&mut self, p: P) -> &mut Player { &mut self.pl[p as usize] }
    pub fn on_bf(&self, id: Id) -> bool { self.o(id).zone == Zone::Battlefield }
    pub fn tgt(&self, id: Id) -> Tgt { Tgt::Obj(id, self.o(id).zcc) }
    /// still the same object?
    pub fn same(&self, t: Tgt) -> Option<Id> { match t { Tgt::Obj(i, z) if self.o(i).zcc == z => Some(i), _ => None } }
    pub fn count(&self, f: impl Fn(&Game, Id) -> bool) -> i32 { self.bf.iter().filter(|i| f(self, **i)).count() as i32 }
    pub fn creatures(&self, p: P) -> impl Iterator<Item = Id> + '_ { self.bf.iter().copied().filter(move |i| self.o(*i).ctrl == p && self.ch(*i).is(CREATURE)) }
    pub fn rand(&mut self) -> u64 {
        self.rng ^= self.rng << 13; self.rng ^= self.rng >> 7; self.rng ^= self.rng << 17; self.rng
    }
    pub fn below(&mut self, n: usize) -> usize { ((self.rand() >> 32) * n as u64 >> 32) as usize }
    pub fn shuffle_vec<T>(&mut self, v: &mut [T]) { for i in (1..v.len()).rev() { let j = self.below(i + 1); v.swap(i, j) } }
    pub fn shuffle(&mut self, p: P) {
        let mut v = std::mem::take(&mut self.pm(p).lib);
        self.shuffle_vec(&mut v);
        self.pm(p).lib = v;
        if self.rec { self.evs.push(json!({"t":"shuffle","player":p})) }
    }
    pub fn pname(&self, p: P) -> String { format!("Player {}", p + 1) }
    pub fn tname(&self, t: Tgt) -> String { match t { Tgt::Obj(i, _) => self.d(i).name.to_string(), Tgt::Player(p) => self.pname(p) } }
    pub fn say(&mut self, f: impl Fn(&Game) -> String) { if self.rec { let s = f(self); self.log.push(s) } }
    pub fn event(&mut self, v: impl Fn() -> Value) { if self.rec { self.evs.push(v()) } }
    pub fn tv(t: Tgt) -> Value { match t { Tgt::Obj(i, _) => json!(i), Tgt::Player(p) => json!(format!("p{p}")) } }

    fn base_chars(def: &CardDef) -> Chars { Chars { types: def.types, colors: def.colors, ward: def.ward, p: def.p, t: def.t, kw: def.kw, subs: def.subs, noabil: false } }
    pub fn new_obj(&mut self, def: u16, owner: P, zone: Zone) -> Id {
        let id = self.objs.len() as Id;
        let ch = Self::base_chars(&db().cards[def as usize]);
        self.objs.push(Obj {
            def, base: def, owner, ctrl: owner, zone, zcc: 0, ch, lki: ch, lki_plus: 0, tapped: false, sick: false, damage: 0, dt: false, plus: 0, loyalty: 0, used: 0,
            attached: NONE, attacking: None, blocking: NONE, blocked: false, prepared: false, copy: false, tok: db().cards[def as usize].token, lore: 0, quest: 0, spent: 0, x: 0, named: u16::MAX, facedown: false, may_play: None, fb: false, exile_play: None, exile_turn: 0, warped: false, ts: 0,
        });
        id
    }

    // ---------- continuous effects ----------
    /// Recomputes current characteristics, in layer order.
    pub fn refresh(&mut self) {
        if !self.dirty { return }
        self.dirty = false;
        let mut stat: Vec<(Id, &'static Static)> = vec![];
        for k in 0..self.bf.len() {
            let id = self.bf[k];
            let def = self.d(id);
            self.om(id).ch = Self::base_chars(def);
            for s in &def.statics { stat.push((id, s)) }
        }
        for f in &self.floats {
            let o = &mut self.objs[f.id as usize];
            if o.zcc != f.zcc { continue }
            if let Some(a) = f.animate { let c = &mut o.ch; c.types |= a.types; if a.colors != 0 { c.colors = a.colors } c.subs |= a.subs; c.p = a.p; c.t = a.t }
            if f.lose { o.ch.noabil = true; o.ch.kw = 0; o.ch.ward = 0 }
        }
        if stat.len() > 1 { stat.sort_by_key(|(i, _)| self.o(*i).ts) }
        for layer in 0..4 {
            for &(src, s) in &stat {
                let l = match s.eff { SEff::AddType(_) => 0, SEff::LoseAbilities | SEff::Kw(_) | SEff::Ward(_) => 1, SEff::SetPT(..) => 2, SEff::Pump(..) | SEff::PumpBy(_) => 3 };
                if l != layer || (self.ch(src).noabil && !matches!(s.eff, SEff::LoseAbilities)) { continue }
                if let Some(c) = s.cond { if !c(self, src) { continue } }
                let you = self.o(src).ctrl;
                for k in 0..self.bf.len() {
                    let id = self.bf[k];
                    if !(s.affects)(self, id, you, src) { continue }
                    let by = if let SEff::PumpBy(f) = s.eff { f(self, src) } else { (0, 0) };
                    let c = &mut self.om(id).ch;
                    match s.eff {
                        SEff::AddType(t) => c.types |= t,
                        SEff::LoseAbilities => { c.noabil = true; c.kw = 0; c.ward = 0 }
                        SEff::Kw(kw) => c.kw |= kw,
                        SEff::Ward(n) => c.ward += n,
                        SEff::SetPT(p, t) => { c.p = p; c.t = t }
                        SEff::Pump(p, t) => { c.p += p; c.t += t }
                        SEff::PumpBy(_) => { c.p += by.0; c.t += by.1 }
                    }
                }
            }
            if layer == 1 {
                for f in &self.floats { let o = &mut self.objs[f.id as usize]; if o.zcc == f.zcc { o.ch.kw |= f.kw } }
            }
        }
        for f in &self.floats { let o = &mut self.objs[f.id as usize]; if o.zcc == f.zcc { o.ch.p += f.p; o.ch.t += f.t } }
        for k in 0..self.bf.len() { let id = self.bf[k]; let o = self.om(id); o.ch.p += o.plus; o.ch.t += o.plus }
    }

    // ---------- events and triggers ----------
    pub fn emit(&mut self, ev: Ev) { let w = self.bf.clone(); self.emit_to(ev, &w) }
    /// `watchers`: the permanents that can see the event (for simultaneous deaths, everything that was there before)
    pub fn emit_to(&mut self, ev: Ev, watchers: &[Id]) {
        for &w in watchers {
            let def = self.d(w);
            let noab = if self.on_bf(w) { self.ch(w).noabil } else { self.o(w).lki.noabil };
            if !noab { for (i, t) in def.trigs.iter().enumerate() {
                if !(t.on)(self, &ev, w) { continue }
                if t.once_per_turn && self.o(w).used & (1 << i) != 0 { continue }
                let ctx = self.ev_ctx(&ev, w);
                if let Some(c) = t.iff { if !c(self, &ctx) { continue } }
                if t.once_per_turn { self.om(w).used |= 1 << i }
                for _ in 0..1 + self.birds(&ev, w) { self.pending.push(Pend { ctx: ctx.clone(), trig: t }) }
            } }
            match ev {
                Ev::Cast(s, p) if self.ch(w).has(PROWESS) && self.o(w).ctrl == p && !self.d(s).is(CREATURE) => {
                    let ctx = self.ev_ctx(&ev, w); self.pending.push(Pend { ctx, trig: crate::cards::prowess() })
                }
                Ev::Targeted(t, p, uid) if t == w && self.on_bf(w) && self.ch(w).ward > 0 && self.o(w).ctrl != p && !self.exposed(w) => {
                    let mut ctx = self.ev_ctx(&ev, w); ctx.n = uid as i32; ctx.x = self.ch(w).ward as i32;
                    self.pending.push(Pend { ctx, trig: crate::cards::ward() })
                }
                _ => {}
            }
        }
    }
    /// An opponent of its controller makes this creature targetable through hexproof and ward.
    pub fn exposed(&self, id: Id) -> bool { self.ch(id).is(CREATURE) && self.bf.iter().any(|i| self.d(*i).no_hexproof && !self.ch(*i).noabil && self.o(*i).ctrl != self.o(id).ctrl) }
    /// Mana value; X counts only on the stack, and a back face has the front's.
    pub fn mv(&self, id: Id) -> i32 { let d = self.d(id); d.back_mv.unwrap_or_else(|| d.cost.mv() + if self.o(id).zone == Zone::Stack { self.o(id).x * d.cost.x as i32 } else { 0 }) }
    /// Traveling Chocobo: how many extra times this event triggers abilities of w.
    fn birds(&self, ev: &Ev, w: Id) -> usize {
        let Ev::Enter(x) = *ev else { return 0 };
        let (you, c) = (self.o(w).ctrl, self.ch(x));
        if self.o(x).ctrl != you || !(c.is(LAND) || c.subs & crate::cards::bird() != 0) { return 0 }
        self.bf.iter().filter(|i| self.o(**i).ctrl == you && self.d(**i).top_birds && !self.ch(**i).noabil).count()
    }
    /// Does p see and play the top card of their library?
    pub fn sees_top(&self, p: P) -> bool { self.bf.iter().any(|i| self.o(*i).ctrl == p && self.d(*i).top_birds && !self.ch(*i).noabil) }
    fn ev_ctx(&self, ev: &Ev, w: Id) -> Ctx {
        let mut c = Ctx::new(self, w, self.o(w).ctrl);
        match *ev {
            Ev::Enter(i) | Ev::Dies(i) | Ev::Leave(i, _) | Ev::Attacks(i) => { c.ev = Some(self.tgt(i)); c.evp = self.o(i).ctrl }
            Ev::Cast(i, p) | Ev::Discard(p, i) | Ev::Targeted(i, p, _) => { c.ev = Some(self.tgt(i)); c.evp = p }
            Ev::Damage { src, tgt, n, .. } => { c.ev = Some(tgt); c.evn = n; c.mem = vec![self.tgt(src)]; if let Tgt::Player(p) = tgt { c.evp = p } }
            Ev::Gain(p, n) | Ev::Lose(p, n) | Ev::AttackDeclared(p, n) => { c.evp = p; c.evn = n }
            Ev::Counters(i, n) => { c.ev = Some(self.tgt(i)); c.evn = n }
            Ev::Draw(p) | Ev::Step(_, p) => c.evp = p,
        }
        c
    }

    // ---------- zones ----------
    fn list(&mut self, id: Id, z: Zone) -> Option<&mut Vec<Id>> {
        let ow = self.o(id).owner as usize;
        Some(match z { Zone::Library => &mut self.pl[ow].lib, Zone::Hand => &mut self.pl[ow].hand, Zone::Graveyard => &mut self.pl[ow].gy, Zone::Exile => &mut self.pl[ow].exile, Zone::Battlefield => &mut self.bf, _ => return None })
    }
    /// Moves one card without triggers. Returns false if it was not moved.
    fn raw_move(&mut self, id: Id, to: Zone) {
        let from = self.o(id).zone;
        if let Some(l) = self.list(id, from) { if let Some(i) = l.iter().rposition(|x| *x == id) { l.remove(i); } }
        if from == Zone::Battlefield {
            let ch = self.o(id).ch;
            let o = self.om(id);
            o.lki = ch; o.lki_plus = o.plus;
            if !ch.is(LAND) { self.nonland_left = true }
            let z = self.o(id).zcc;
            let mut k = 0;
            while k < self.links.len() {
                if self.links[k].0 == id && self.links[k].1 == z {
                    let (_, _, c, cz) = self.links.swap_remove(k);
                    if self.o(c).zcc == cz && self.o(c).zone == Zone::Exile { self.returns.push(c) }
                } else { k += 1 }
            }
        }
        let gone = (self.o(id).tok || self.o(id).copy) && !matches!(to, Zone::Battlefield | Zone::Stack);
        let to2 = if gone { Zone::Gone } else { to };
        let (ts, turn) = (self.ts, self.turn);
        self.ts += 1;
        let o = self.om(id);
        o.zone = to2; o.zcc += 1;
        o.tapped = false; o.sick = true; o.damage = 0; o.dt = false; o.plus = 0; o.used = 0; o.attached = NONE; o.attacking = None; o.blocking = NONE; o.blocked = false;
        o.lore = 0; o.quest = 0; o.spent = 0; o.x = 0; o.named = u16::MAX; o.facedown = false; o.may_play = None;
        o.prepared = false; o.fb = false; o.exile_play = None; o.warped = false; o.ts = ts; o.exile_turn = turn;
        if to != Zone::Stack && !gone { o.def = o.base }
        o.ch = Self::base_chars(&db().cards[o.def as usize]);
        if matches!(to, Zone::Hand | Zone::Library) { o.ctrl = o.owner }
        if to == Zone::Battlefield { o.loyalty = db().cards[o.def as usize].loyalty }
        if let Some(l) = self.list(id, to2) { l.push(id) }
        let ow = self.o(id).owner;
        if to2 == Zone::Graveyard && self.d(id).is(PERMANENT) { self.pm(ow).descended = true }
        if to2 == Zone::Exile && !self.o(id).tok { self.exiled_now = true }
        self.dirty = true;
        if self.rec && from != Zone::Gone {
            // bit p: player p must not see which card moved
            let secret = |z: Zone| matches!(z, Zone::Library | Zone::Hand);
            let hid = if secret(from) && secret(to) { if to == Zone::Library && from == Zone::Library { 3 } else { 1 << (1 - ow) } } else { 0 };
            self.evs.push(json!({"t":"move","id":id,"from":from.name(),"to":to.name(),"owner":ow,"name":self.d(id).name,"hid":hid}));
        }
    }
    pub fn move_many(&mut self, ids: &[Id], to: Zone) {
        let before = self.bf.clone();
        let from: Vec<Zone> = ids.iter().map(|i| self.o(*i).zone).collect();
        let zs: Vec<u16> = ids.iter().map(|i| self.o(*i).zcc).collect();
        for &i in ids { self.raw_move(i, to) }
        if !self.earth.is_empty() && matches!(to, Zone::Graveyard | Zone::Exile) {
            for (k, &i) in ids.iter().enumerate() {
                if let Some(&(_, _, you)) = self.earth.iter().find(|e| e.0 == i && e.1 == zs[k]) { let ctx = Ctx::new(self, i, you); self.pending.push(Pend { ctx, trig: crate::cards::earth_return() }) }
            }
        }
        if from.iter().any(|z| *z == Zone::Battlefield) {
            self.refresh();
            for (k, &i) in ids.iter().enumerate() {
                if from[k] != Zone::Battlefield { continue }
                self.emit_to(Ev::Leave(i, to), &before);
                if to == Zone::Graveyard && self.o(i).lki.is(CREATURE) { self.emit_to(Ev::Dies(i), &before) }
            }
        }
    }
    pub fn move_to(&mut self, id: Id, to: Zone) { self.move_many(&[id], to) }
    pub fn to_library_bottom(&mut self, id: Id) {
        self.move_to(id, Zone::Library);
        let ow = self.o(id).owner as usize;
        if self.pl[ow].lib.last() == Some(&id) { self.pl[ow].lib.pop(); self.pl[ow].lib.insert(0, id) }
    }
    /// Puts a card onto the battlefield and sees to its enters effects.
    pub fn enter(&mut self, id: Id, ctrl: P, attach: Id, tapped: bool) { self.enter_as(id, ctrl, attach, tapped, None) }
    /// `face`: another face to enter with (transformed).
    pub fn enter_as(&mut self, id: Id, ctrl: P, attach: Id, tapped: bool, face: Option<u16>) {
        self.raw_move(id, Zone::Battlefield);
        if let Some(f) = face { let d = &db().cards[f as usize]; let o = self.om(id); o.def = f; o.ch = Self::base_chars(d); o.loyalty = d.loyalty }
        let def = self.d(id);
        let o = self.om(id);
        o.ctrl = ctrl; o.attached = attach; o.tapped = tapped; o.prepared = def.enters_prepared; o.plus = def.enters_counters;
        if let Some(c) = def.enters_tapped { if c(self, id) { self.om(id).tapped = true } }
        self.refresh();
        self.emit(Ev::Enter(id));
        if !def.chapters.is_empty() { self.add_lore(id) }
    }
    /// Adds a lore counter to a Saga and triggers that chapter.
    pub fn add_lore(&mut self, id: Id) {
        self.om(id).lore += 1;
        let n = self.o(id).lore;
        self.event(|| json!({"t":"counters","id":id,"kind":"lore","amount":1}));
        if let Some(t) = self.d(id).chapters.get(n as usize - 1) { if !self.ch(id).noabil { let ctx = Ctx::new(self, id, self.o(id).ctrl); self.pending.push(Pend { ctx, trig: t }) } }
    }
    /// Exiles a card face down; only `p` may look at it and play it.
    pub fn exile_face_down(&mut self, id: Id, p: P) {
        self.move_to(id, Zone::Exile);
        if self.o(id).zone != Zone::Exile { return }
        let o = self.om(id); o.facedown = true; o.may_play = Some(p);
        if self.rec { if let Some(e) = self.evs.last_mut() { if e["t"] == "move" { e["hid"] = json!(1 << (1 - p)) } } }
    }
    /// A token that is a copy of a permanent.
    pub fn token_copy(&mut self, def: u16, p: P) -> Id {
        let id = self.new_obj(def, p, Zone::Gone);
        self.om(id).tok = true;
        let name = db().cards[def as usize].name;
        self.say(|g| format!("{} creates a token copy of {name}", g.pname(p)));
        self.event(|| json!({"t":"token","id":id,"name":name}));
        self.enter(id, p, NONE, false);
        id
    }
    /// Pays life, or exiles cards instead while Ashiok is there.
    pub fn pay_life(&mut self, p: P, n: i32) {
        if self.life_from_library(p, n) {
            let v: Vec<Id> = self.p(p).lib.iter().rev().take(n as usize).copied().collect();
            self.say(|g| format!("{} exiles {n} cards from the top of their library instead of paying life", g.pname(p)));
            self.move_many(&v, Zone::Exile);
        } else { self.lose(p, n) }
    }
    fn life_from_library(&self, p: P, n: i32) -> bool { self.p(p).lib.len() as i32 >= n && self.bf.iter().any(|i| self.d(*i).life_from_library && self.o(*i).ctrl == p && !self.ch(*i).noabil) }
    pub fn can_pay_life(&self, p: P, n: i32) -> bool { self.p(p).life >= n || self.life_from_library(p, n) }
    pub fn token(&mut self, name: &str, p: P) -> Id {
        let def = db().find(name).unwrap_or_else(|| panic!("no token {name}"));
        let id = self.new_obj(def, p, Zone::Gone);
        self.event(|| json!({"t":"token","id":id,"name":name}));
        self.enter(id, p, NONE, false);
        id
    }

    // ---------- basic actions ----------
    fn draw_raw(&mut self, p: P) {
        match self.p(p).lib.last().copied() {
            Some(c) => self.raw_move(c, Zone::Hand),
            None => self.pm(p).decked = true,
        }
    }
    pub fn draw(&mut self, p: P, n: i32) {
        for _ in 0..n { if self.p(p).lib.is_empty() { self.pm(p).decked = true; return } self.draw_raw(p); self.pm(p).draws += 1; self.emit(Ev::Draw(p)) }
        if n > 0 { self.say(|g| format!("{} draws {}", g.pname(p), if n == 1 { "a card".into() } else { format!("{n} cards") })) }
    }
    pub fn gain(&mut self, p: P, n: i32) {
        if n <= 0 { return }
        let bonus: i32 = self.bf.iter().filter(|i| self.o(**i).ctrl == p && !self.ch(**i).noabil).map(|i| self.d(*i).gain_bonus).sum();
        let n = n + bonus;
        let why = if bonus > 0 { format!(", {bonus} of it extra") } else { String::new() };
        let pl = self.pm(p); pl.life += n; pl.gained += n;
        let total = pl.life;
        self.dirty = true;
        self.event(|| json!({"t":"life","player":p,"amount":n,"total":total}));
        self.say(|g| format!("{} gains {n} life{why} ({total})", g.pname(p)));
        self.emit(Ev::Gain(p, n));
    }
    pub fn lose(&mut self, p: P, n: i32) {
        if n <= 0 { return }
        let pl = self.pm(p); pl.life -= n; pl.lost += n;
        let total = pl.life;
        self.dirty = true;
        self.event(|| json!({"t":"life","player":p,"amount":-n,"total":total}));
        self.say(|g| format!("{} loses {n} life ({total})", g.pname(p)));
        self.emit(Ev::Lose(p, n));
    }
    pub fn add_counters(&mut self, id: Id, n: i32) {
        if n == 0 || !self.on_bf(id) { return }
        self.om(id).plus += n as i16;
        self.dirty = true;
        self.event(|| json!({"t":"counters","id":id,"kind":"+1/+1","amount":n}));
        self.say(|g| format!("{} gets {n} +1/+1 counter{}", g.d(id).name, if n == 1 { "" } else { "s" }));
        if n > 0 { self.emit(Ev::Counters(id, n)) }
    }
    pub fn tap(&mut self, id: Id, v: bool) {
        if self.o(id).tapped != v { self.om(id).tapped = v; self.dirty = true; self.event(|| json!({"t": if v {"tap"} else {"untap"}, "id":id})) }
    }
    pub fn discard(&mut self, id: Id) {
        let p = self.o(id).owner;
        self.say(|g| format!("{} discards {}", g.pname(p), g.d(id).name));
        self.move_to(id, Zone::Graveyard);
        self.emit(Ev::Discard(p, id));
    }
    /// Deals damage from several sources at the same time.
    pub fn deal(&mut self, list: &[(Id, Tgt, i32)], combat: bool) {
        let watchers = self.bf.clone();
        let mut evs = vec![];
        for &(src, tgt, n) in list {
            if n <= 0 { continue }
            let bf = self.on_bf(src);
            let (sch, sp) = if bf || self.o(src).zone == Zone::Stack || self.o(src).zcc == 0 { (*self.ch(src), self.o(src).ctrl) } else { (self.o(src).lki, self.o(src).ctrl) };
            let mut n = n;
            let mut why = String::new();
            for &m in &watchers { if let Some(f) = self.d(m).dmg_mod { if !self.ch(m).noabil { let x = f(self, m, src, tgt, combat); n += x; if x != 0 && self.rec { why += &format!(" ({x:+} from {})", self.d(m).name) } } } }
            if n <= 0 { continue }
            match tgt {
                Tgt::Player(p) => {
                    self.event(|| json!({"t":"damage","source":src,"target":format!("p{p}"),"amount":n,"combat":combat}));
                    self.say(|g| format!("{} deals {n} damage to {}{why}", g.d(src).name, g.pname(p)));
                    self.lose(p, n);
                }
                Tgt::Obj(i, z) => {
                    if self.o(i).zcc != z || !self.on_bf(i) { continue }
                    self.event(|| json!({"t":"damage","source":src,"target":i,"amount":n,"combat":combat}));
                    self.say(|g| format!("{} deals {n} damage to {}{why}", g.d(src).name, g.d(i).name));
                    let c = *self.ch(i);
                    let o = self.om(i);
                    if c.is(CREATURE) { o.damage += n as i16; if sch.has(DEATHTOUCH) { o.dt = true } }
                    if c.is(PLANESWALKER) { o.loyalty -= n as i16 }
                }
            }
            if sch.has(LIFELINK) { self.gain(sp, n) }
            evs.push(Ev::Damage { src, sp, tgt, n, combat });
        }
        for e in evs { self.emit_to(e, &watchers) }
    }

    // ---------- state-based actions ----------
    /// Returns true if anything happened.
    pub fn sba(&mut self) -> bool {
        let dead = [0, 1].map(|p: usize| self.pl[p].life <= 0 || self.pl[p].poison >= 10 || self.pl[p].decked);
        if dead[0] || dead[1] {
            let w = match dead { [true, true] => 2, [true, false] => 1, _ => 0 };
            self.winner = Some(w);
            self.say(|g| if w == 2 { "The game is a draw".into() } else { format!("{} wins", g.pname(w)) });
            self.event(|| json!({"t":"win","player": if w == 2 { json!("draw") } else { json!(w) }}));
            return true;
        }
        if !self.returns.is_empty() {
            for c in std::mem::take(&mut self.returns) {
                if self.d(c).enchant.is_some() { self.frames.push(Frame::AuraReturn(c)) } else { let ow = self.o(c).owner; self.say(|g| format!("{} returns to the battlefield", g.d(c).name)); self.enter(c, ow, NONE, false) }
            }
            return true;
        }
        // a Saga is sacrificed after its last chapter has left the stack
        if let Some(i) = self.bf.iter().copied().find(|i| { let n = self.d(*i).chapters.len(); n > 0 && self.o(*i).lore as usize >= n && !self.stack.iter().any(|s| s.ctx.src == *i) && !self.pending.iter().any(|s| s.ctx.src == *i) }) { self.move_to(i, Zone::Graveyard); return true }
        let mut die: Vec<Id> = vec![];
        for &i in &self.bf {
            let (o, c) = (self.o(i), self.ch(i));
            if c.is(CREATURE) && (c.t <= 0 || ((o.damage >= c.t || (o.dt && o.damage > 0)) && !c.has(INDESTRUCTIBLE))) { die.push(i) }
            else if c.is(PLANESWALKER) && o.loyalty <= 0 { die.push(i) }
            else if let Some(e) = &self.d(i).enchant {
                let h = o.attached;
                if h == NONE || !self.on_bf(h) || !(e.ok)(self, self.tgt(h), o.ctrl, i) { die.push(i) }
            }
        }
        if !die.is_empty() {
            for &i in &die { self.say(|g| format!("{} {}", g.d(i).name, if g.ch(i).is(CREATURE) { "dies" } else { "goes to the graveyard" })) }
            self.move_many(&die, Zone::Graveyard);
            return true;
        }
        for &i in &self.bf {
            if self.ch(i).types & LEGENDARY != 0 && self.bf.iter().any(|j| *j > i && self.o(*j).def == self.o(i).def && self.o(*j).ctrl == self.o(i).ctrl) {
                let f = Frame::Legend(self.o(i).ctrl, self.o(i).def);
                self.frames.push(f);
                return true;
            }
        }
        false
    }
}
