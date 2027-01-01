//! JSON for interfaces. Format: ENGINE_FORMAT.md
use crate::defs::*;
use crate::game::*;
use crate::play::Ch;
use serde_json::{json, Map, Value};

const DIGITS: &str = "WUBRGC";
fn names(mask: u16) -> Vec<&'static str> { TYPE_NAMES.iter().filter(|t| mask & t.0 != 0).map(|t| t.1).collect() }
fn colors(m: u8) -> Vec<&'static str> { (0..5).filter(|c| m & (1 << c) != 0).map(|c| COLOR_LETTERS[c]).collect() }
fn subs(m: u64) -> Vec<&'static str> { db().subs.iter().enumerate().filter(|(i, _)| m & (1 << i) != 0).map(|(_, s)| *s).collect() }
fn cstr(m: &Mana) -> String {
    let mut s = String::new();
    if m.gen > 0 || m.pips.is_empty() { s += &format!("{{{}}}", m.gen) }
    for p in &m.pips { s += &format!("{{{}}}", (0..6).filter(|c| p & (1 << c) != 0).map(|c| &DIGITS[c..c + 1]).collect::<Vec<_>>().join("/")) }
    s
}

pub fn cards() -> Value {
    let mut m = Map::new();
    for c in &db().cards {
        let mut v = json!({"name":c.name,"cost":c.cost_str,"types":names(c.types),"subtypes":c.sub_names,"colors":colors(c.colors),"text":"","token":c.token});
        if c.is(CREATURE) { v["power"] = json!(c.p); v["toughness"] = json!(c.t) }
        if c.is(PLANESWALKER) { v["loyalty"] = json!(c.loyalty) }
        if let Some(a) = c.back { v["back"] = json!(a) }
        if let Some(a) = c.adventure { v["adventure"] = json!(a) }
        if let Some(a) = c.prepared_spell { v["preparedSpell"] = json!(a) }
        m.insert(c.name.into(), v);
    }
    Value::Object(m)
}
fn mana(a: &[u8; 6], b: &[u8; 6]) -> Value { let mut m = Map::new(); for c in 0..6 { m.insert(COLOR_LETTERS[c].into(), json!(a[c] + b[c])); } Value::Object(m) }

impl Game {
    fn card_json(&self, id: Id, seat: i32) -> Value {
        let o = self.o(id);
        if o.facedown && seat >= 0 && o.may_play != Some(seat as P) { return json!({"id":id,"name":"Face-down card","owner":o.owner,"cost":"","facedown":true}) }
        let d = self.d(id);
        let mut v = json!({"id":id,"name":d.name,"owner":o.owner,"cost":d.cost_str});
        let note = match o.exile_play { Some(Via::Plotted) => "plotted", Some(Via::Warp) => "warp: can be cast from exile", Some(Via::Adventure) => "on an adventure", _ if o.fb => "flashback", _ if o.may_play.is_some() => "face down: can be played", _ => "" };
        if !note.is_empty() { v["note"] = json!(note) }
        if let Some(l) = self.links.iter().find(|l| l.2 == id && l.3 == o.zcc) { v["exiledBy"] = json!(l.0) }
        v
    }
    pub fn view(&self, seat: i32) -> Value {
        let sees = |p: P| seat < 0 || seat == p as i32;
        let castable: Vec<Id> = self.dec.iter().filter(|d| d.kind == DK::Priority && sees(d.player)).flat_map(|d| d.opts.iter()).filter(|o| !matches!(o.ty, OT::Mana | OT::Pass)).map(|o| o.card).collect();
        let cj = |id: &Id| { let mut v = self.card_json(*id, seat); if castable.contains(id) { v["castable"] = json!(true) } v };
        let players: Vec<Value> = (0..2u8).map(|p| {
            let x = self.p(p);
            json!({"life":x.life,"poison":x.poison,"library":x.lib.len(),"handCount":x.hand.len(),
                "libraryTop": if sees(p) && self.sees_top(p) { json!(x.lib.last().map(cj)) } else { Value::Null },
                "hand": if sees(p) { json!(x.hand.iter().map(cj).collect::<Vec<_>>()) } else { Value::Null },
                "graveyard":x.gy.iter().map(cj).collect::<Vec<_>>(),"exile":x.exile.iter().map(cj).collect::<Vec<_>>(),
                "mana":mana(&x.pool, &x.cpool),"landPlays":x.land_plays,"gainedThisTurn":x.gained,"lostThisTurn":x.lost})
        }).collect();
        let bf: Vec<Value> = self.bf.iter().map(|&i| {
            let (o, c, d) = (self.o(i), self.ch(i), self.d(i));
            let mut v = cj(&i);
            let mut cnt = Map::new();
            if o.plus > 0 { cnt.insert("+1/+1".into(), json!(o.plus)); }
            if o.plus < 0 { cnt.insert("-1/-1".into(), json!(-o.plus)); }
            if o.lore > 0 { cnt.insert("lore".into(), json!(o.lore)); }
            if o.quest > 0 { cnt.insert("quest".into(), json!(o.quest)); }
            if o.named != u16::MAX { v["note"] = json!(format!("chosen name: {}", db().cards[o.named as usize].name)) }
            if c.is(PLANESWALKER) { cnt.insert("loyalty".into(), json!(o.loyalty)); v["loyalty"] = json!(o.loyalty) }
            let mut kw: Vec<String> = KW_NAMES.iter().filter(|k| c.has(k.0)).map(|k| k.1.to_string()).collect();
            if c.ward > 0 { kw.push(format!("ward {}", c.ward)) }
            let m = v.as_object_mut().unwrap();
            m.extend(json!({"controller":o.ctrl,"types":names(c.types),"subtypes":subs(c.subs),"colors":colors(c.colors),"damage":o.damage,"counters":cnt,"keywords":kw,
                "tapped":o.tapped,"sick":o.sick && c.is(CREATURE) && !c.has(HASTE),"token":o.tok,"attacking":o.attacking.is_some(),"text":""}).as_object().unwrap().clone());
            if c.is(CREATURE) { m.extend(json!({"power":c.p,"toughness":c.t,"basePower":d.p,"baseToughness":d.t}).as_object().unwrap().clone()) }
            let fx = self.effects_on(i);
            if !fx.is_empty() { v["effects"] = json!(fx) }
            if o.attached != NONE { v["attachedTo"] = json!(o.attached) }
            if o.blocking != NONE { v["blocking"] = json!(o.blocking) }
            if d.prep_ix.is_some() { v["prepared"] = json!(o.prepared); v["preparedSpell"] = json!(d.prepared_spell) }
            v
        }).collect();
        let stack: Vec<Value> = self.stack.iter().map(|s| json!({
            "id": s.spell.map(|i| i as u32).unwrap_or(s.uid), "kind": if s.spell.is_some() { "spell" } else { "ability" }, "name": self.d(s.ctx.src).name, "controller": s.ctx.you,
            "source": s.ctx.src, "text": s.text, "kicked": s.ctx.kicked,
            "targets": s.ctx.tg.iter().map(|t| Game::tv(t.1)).collect::<Vec<_>>()})).collect();
        let combat: Vec<Value> = self.attackers().map(|x| json!({"attacker":x,
            "defending": match self.o(x).attacking { Some(Tgt::Obj(i, _)) => json!(i), _ => json!("player") },
            "blockers": self.bf.iter().filter(|b| self.o(**b).blocking == x).collect::<Vec<_>>()})).collect();
        json!({"turn":self.turn,"active":self.active,"step":self.step.name(),"players":players,"battlefield":bf,"stack":stack,"combat":combat,
            "stops": if seat < 0 { Value::Null } else { let n = |m: u16| Step::ALL.iter().filter(|s| m & (1 << **s as u16) != 0).map(|s| s.name()).collect::<Vec<_>>(); let m = self.stops[(seat & 1) as usize]; json!({"own":n(m[0]),"other":n(m[1]),"fullControl":self.full_control[(seat & 1) as usize]}) },
            "decision": self.dec.as_ref().map(|d| self.dec_json(d, sees(d.player))),
            "winner": match self.winner { None => Value::Null, Some(2) => json!("draw"), Some(w) => json!(w) }, "log": self.log_for(seat)})
    }
    fn log_for(&self, _seat: i32) -> Value { json!(self.log) }
    fn dec_json(&self, d: &Decision, full: bool) -> Value {
        let kind = match d.kind { DK::Mulligan => "mulligan", DK::Priority => "priority", DK::Target => "target", DK::ChooseCard => "choose_card", DK::Mode => "mode", DK::Attackers => "attackers", DK::Blockers => "blockers" };
        let mut v = json!({"player":d.player,"kind":kind,"prompt":d.prompt,"options":null});
        if d.src != NONE && (full || !matches!(self.o(d.src).zone, Zone::Hand | Zone::Library)) { v["source"] = json!(d.src) }
        if full { v["options"] = json!(d.opts.iter().enumerate().map(|(i, o)| self.opt_json(d, i, o)).collect::<Vec<_>>()) }
        v
    }
    pub fn label(&self, d: &Decision, o: &Opt) -> String {
        let n = |i: Id| self.d(i).name;
        match o.ty {
            OT::Keep => "Keep".into(), OT::Mulligan => "Mulligan".into(),
            OT::PlayLand => format!("Play {}", n(o.card)),
            OT::Cast => {
                let face = db().cards[self.face(o.card, o.via) as usize].name;
                let c = cstr(&self.cast_cost(o.card, o.via, self.first_choice(d.player, o.card, o.via).unwrap_or_default(), d.player));
                match o.via {
                    Via::PlotAction => format!("Plot {face} {c}"), Via::Plotted => format!("Cast {face} (plotted, free)"), Via::Warp => format!("Warp {face} {c}"),
                    Via::Flashback => format!("Flashback {face} {c}"), _ => format!("Cast {face} {c}"),
                }
            }
            OT::Activate => { let a = &self.d(o.card).acts[o.n as usize]; let m = match a.cost.loyalty { Some(l) => format!("[{l:+}]"), None => cstr(&a.cost.mana) + if a.cost.tap { ", tap" } else { "" } }; format!("{} {m}: {}", n(o.card), a.text) }
            OT::Mana => format!("Tap {} for {{{}}}", n(o.card), COLOR_LETTERS[(o.n % 8) as usize]),
            OT::Pass => if self.stack.is_empty() { match self.step { Step::Main1 if self.active == d.player => "To combat", Step::Main2 if self.active == d.player => "End turn", _ => "Pass" } } else { "Let it resolve" }.into(),
            OT::Target => o.tgt.map_or(String::new(), |t| if t == Tgt::Player(d.player) { "You".into() } else if matches!(t, Tgt::Player(_)) { "Opponent".into() } else { self.tname(t) }),
            OT::Done => match d.kind { DK::Attackers => if self.attackers().next().is_none() { "No attack" } else { "Attack" }, DK::Blockers => if self.bf.iter().any(|b| self.o(*b).blocking != NONE) { "Block" } else { "No blocks" }, _ => "Done" }.into(),
            OT::Mode if d.prompt == "Choose X" => format!("X = {}", o.n),
            OT::Mode if d.prompt.ends_with("name") => db().cards[o.n as usize].name.into(),
            OT::Mode => d.labels.get(o.n as usize).copied().unwrap_or("").into(),
            OT::Card if d.prompt.starts_with("Divide") => { let k = (self.ch(o.card).t - self.o(o.card).damage) as i32; format!("{} damage to {}{}", o.n, n(o.card), if o.n >= k || self.ch(d.src).has(DEATHTOUCH) { " (lethal)" } else { "" }) }
            OT::Card => n(o.card).into(),
            OT::Attack => match o.tgt { Some(Tgt::Obj(w, _)) => format!("{} attacks {}", n(o.card), n(w)), _ => format!("Attack with {}", n(o.card)) },
            OT::Unattack => format!("Don't attack with {}", n(o.card)),
            OT::Block => format!("{} blocks {}", n(o.card), o.tgt.map_or(String::new(), |t| self.tname(t))),
            OT::Unblock => format!("Don't block with {}", n(o.card)),
        }
    }
    fn opt_json(&self, d: &Decision, i: usize, o: &Opt) -> Value {
        let ty = match o.ty { OT::Keep => "keep", OT::Mulligan => "mulligan", OT::PlayLand => "play_land", OT::Cast => "cast", OT::Activate => "activate", OT::Mana => "mana", OT::Pass => "pass", OT::Target => "target", OT::Done => "done", OT::Card => "card", OT::Mode => "mode", OT::Attack => "attack", OT::Unattack => "unattack", OT::Block => "block", OT::Unblock => "unblock" };
        let mut v = json!({"i":i,"type":ty,"label":self.label(d, o)});
        if o.card != NONE { v["card"] = json!(o.card); v["name"] = json!(self.d(o.card).name) }
        if let Some(t) = self.taps(d, o) { v["taps"] = json!(t) }
        if let Some(t) = o.tgt { v["target"] = Game::tv(t) }
        if d.prompt.starts_with("Divide") { v["amount"] = json!(o.n) }
        if matches!(o.ty, OT::Unattack | OT::Unblock) { v["undo"] = json!(true) }
        v
    }
    /// The permanents automatic payment would tap for this option.
    fn taps(&self, d: &Decision, o: &Opt) -> Option<Vec<Id>> {
        let plan = match (o.ty, self.frames.last()) {
            (OT::Cast, _) => self.cast_plan(d.player, o.card, o.via, self.first_choice(d.player, o.card, o.via).unwrap_or_default()),
            (OT::Activate, _) => self.act_plan(d.player, o.card, o.n as usize),
            // choices that change the cost: mode, additional cost, kicker, X
            (OT::Mode, Some(Frame::Cast(c))) if c.act.is_none() => {
                let mut h = Ch { kicked: c.ctx.kicked, mode: c.ctx.mode, add: c.ctx.add, x: c.ctx.x };
                match c.stage { 0 => h.mode = o.n as usize, 1 => h.add = o.n as usize, 2 => h.kicked = o.n == 1, _ => h.x = o.n }
                self.cast_plan(d.player, c.id, c.via, h)
            }
            _ => return None,
        };
        let mut v: Vec<Id> = plan?.iter().filter_map(|x| match x { crate::play::Pay::Src(i, _) => Some(*i), _ => None }).collect();
        v.dedup();
        Some(v)
    }
    /// Events since `from`, without what `seat` may not know.
    pub fn events(&self, from: usize, seat: i32) -> Value {
        json!(self.evs[from.min(self.evs.len())..].iter().map(|e| {
            let mut e = e.clone();
            if let Some(h) = e.as_object_mut().unwrap().remove("hid") {
                let h = h.as_u64().unwrap();
                if seat >= 0 && h & (1 << seat) != 0 { let m = e.as_object_mut().unwrap(); m.remove("name"); }
            }
            e
        }).collect::<Vec<_>>())
    }
}
