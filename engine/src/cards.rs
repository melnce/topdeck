//! The cards. Everything about one card sits in one entry, apart from the engine.
use crate::defs::*;
use crate::game::*;
use std::sync::OnceLock;
use Eff::*;

// ---------- filters ----------
fn any_target(g: &Game, t: Tgt, _: P, _: Id) -> bool { match t { Tgt::Player(_) => true, Tgt::Obj(i, _) => g.ch(i).is(CREATURE | PLANESWALKER) } }
fn opponent(_: &Game, t: Tgt, you: P, _: Id) -> bool { t == Tgt::Player(1 - you) }
fn your_creature(g: &Game, t: Tgt, you: P, _: Id) -> bool { matches!(t, Tgt::Obj(i, _) if g.ch(i).is(CREATURE) && g.o(i).ctrl == you) }
fn opp_nonland(g: &Game, t: Tgt, you: P, _: Id) -> bool { matches!(t, Tgt::Obj(i, _) if !g.ch(i).is(LAND) && g.o(i).ctrl != you) }
fn your_gy_spell(g: &Game, t: Tgt, you: P, _: Id) -> bool { matches!(t, Tgt::Obj(i, _) if g.d(i).is(INSTANT | SORCERY) && g.o(i).owner == you) }
fn village_target(g: &Game, t: Tgt, you: P, _: Id) -> bool {
    static S: OnceLock<u64> = OnceLock::new();
    let m = *S.get_or_init(|| sub_bit("Lizard") | sub_bit("Mouse") | sub_bit("Otter") | sub_bit("Raccoon"));
    matches!(t, Tgt::Obj(i, _) if g.ch(i).is(CREATURE) && g.o(i).ctrl == you && g.ch(i).subs & m != 0)
}
fn lizard() -> u64 { static S: OnceLock<u64> = OnceLock::new(); *S.get_or_init(|| sub_bit("Lizard")) }
fn yours(g: &Game, i: Id, you: P, _: Id) -> bool { g.ch(i).is(CREATURE) && g.o(i).ctrl == you }
fn itself(_: &Game, i: Id, _: P, src: Id) -> bool { i == src }
fn host(g: &Game, i: Id, _: P, src: Id) -> bool { g.o(src).attached == i }

fn t1(prompt: &'static str, zones: u8, ok: TgtFilter) -> Vec<TSpec> { vec![TSpec { prompt, min: 1, max: 1, zones, ok }] }
fn any() -> Vec<TSpec> { t1("Choose any target", Z_BF | Z_PL, any_target) }

// ---------- trigger conditions ----------
fn enters(_: &Game, e: &Ev, me: Id) -> bool { matches!(e, Ev::Enter(i) if *i == me) }
fn dies(_: &Game, e: &Ev, me: Id) -> bool { matches!(e, Ev::Dies(i) if *i == me) }
fn you_gain(g: &Game, e: &Ev, me: Id) -> bool { matches!(e, Ev::Gain(p, _) if *p == g.o(me).ctrl) }
fn your_step(g: &Game, e: &Ev, me: Id, s: Step) -> bool { matches!(e, Ev::Step(x, p) if *x == s && *p == g.o(me).ctrl) }
fn your_noncreature_spell(g: &Game, e: &Ev, me: Id) -> bool { matches!(e, Ev::Cast(s, p) if *p == g.o(me).ctrl && !g.d(*s).is(CREATURE)) }

fn trig(text: &'static str, on: fn(&Game, &Ev, Id) -> bool, eff: Eff) -> Trig { Trig { text, on, iff: None, once_per_turn: false, targets: vec![], eff } }
fn spell(targets: Vec<TSpec>, eff: Eff) -> Vec<Mode> { vec![Mode { cost: None, label: "", targets, eff }] }
fn act(text: &'static str, cost: Cost, eff: Eff) -> Act { Act { text, cost, sorcery: false, once_per_turn: false, exhaust: false, ai: (35, 35), cond: None, targets: vec![], eff } }
fn tap_for(mask: u8) -> Vec<ManaAb> { vec![mana(mask)] }
const fn n(x: i32) -> Amt { Amt::N(x) }

// ---------- shared triggers ----------
pub fn prowess() -> &'static Trig { static T: OnceLock<Trig> = OnceLock::new(); T.get_or_init(|| trig("Prowess: +1/+1 until end of turn", |_, _, _| false, Pump(Sel::This, n(1), n(1), 0, Dur::Eot))) }
pub fn ward() -> &'static Trig { static T: OnceLock<Trig> = OnceLock::new(); T.get_or_init(|| trig("Ward", |_, _, _| false, Ward)) }
pub fn warp_exile() -> &'static Trig {
    static T: OnceLock<Trig> = OnceLock::new();
    T.get_or_init(|| trig("Warp: exile this. Its owner may cast it on a later turn", |_, _, _| false, Do(|g, c| {
        if g.same(Tgt::Obj(c.src, c.src_zcc)).is_some() && g.on_bf(c.src) {
            g.say(|g| format!("{} is exiled (warp)", g.d(c.src).name));
            g.move_to(c.src, Zone::Exile);
            if g.o(c.src).zone == Zone::Exile { g.om(c.src).exile_play = Some(Via::Warp) }
        }
    })))
}

/// Printed rules texts are not part of the code: interfaces can load them from mtg/local/card-texts.json.
/// Type line as printed, e.g. "Legendary Creature — Human Wizard".
fn card(name: &'static str, cost: &str, line: &'static str, pt: (i16, i16)) -> CardDef {
    let mut d = CardDef { name, cost_str: cost.into(), cost: Mana::parse(cost), p: pt.0, t: pt.1, ..Default::default() };
    let (l, r) = line.split_once(" — ").unwrap_or((line, ""));
    for w in l.split(' ') { d.types |= TYPE_NAMES.iter().find(|x| x.1 == w).unwrap_or_else(|| panic!("type {w}")).0 }
    d.sub_names = r.split(' ').filter(|s| !s.is_empty()).collect();
    d.colors = d.cost.colors();
    d
}

fn list() -> Vec<CardDef> {
    vec![
        // ===== lands =====
        CardDef { mana: tap_for(R), ..card("Mountain", "", "Basic Land — Mountain", (0, 0)) },
        CardDef { mana: tap_for(W), ..card("Plains", "", "Basic Land — Plains", (0, 0)) },
        CardDef {
            mana: vec![mana(C), ManaAb { creature_only: true, ..mana(R) }],
            acts: vec![Act {
                sorcery: true, targets: t1("Choose a Lizard, Mouse, Otter, or Raccoon you control", Z_BF, village_target),
                ..act("+1/+0 and haste until end of turn", Cost { mana: Mana::parse("{R}"), tap: true, ..Default::default() }, Pump(Sel::T(0), n(1), n(0), HASTE, Dur::Eot))
            }],
            ..card("Rockface Village", "", "Land", (0, 0))
        },
        CardDef {
            mana: tap_for(R), enters_tapped: Some(|_, _| true), adventure: Some("Mage Siege"),
            ..card("Lindblum, Industrial Regency", "", "Land — Town", (0, 0))
        },
        // ===== red =====
        CardDef { modes: spell(vec![], Token(Who::You, "Wizard", n(1))), ..card("Mage Siege", "{2}{R}", "Instant — Adventure", (0, 0)) },
        CardDef {
            token: true, trigs: vec![trig("1 damage to each opponent", your_noncreature_spell, Damage(n(1), Sel::Player(Who::EachOpp)))], colors: B,
            ..card("Wizard", "", "Creature — Wizard", (0, 1))
        },
        CardDef { modes: spell(t1("Choose an instant or sorcery card in your graveyard", Z_GY, your_gy_spell), GiveFlashback(Sel::T(0))), ..card("Flashback", "{R}", "Instant", (0, 0)) },
        CardDef { ai: Ai::Burn(2), kicker: Some(Mana::parse("{4}")), modes: spell(any(), Damage(Amt::F(|_, c| if c.kicked { 4 } else { 2 }), Sel::T(0))), ..card("Burst Lightning", "{R}", "Instant", (0, 0)) },
        CardDef { ai: Ai::Burn(3), modes: spell(any(), Damage(n(3), Sel::T(0))), ..card("Lightning Strike", "{1}{R}", "Instant", (0, 0)) },
        CardDef { ai: Ai::Face(3), modes: spell(vec![], Damage(n(3), Sel::Player(Who::EachOpp))), ..card("Boltwave", "{R}", "Sorcery", (0, 0)) },
        CardDef { ai: Ai::Burn(2), modes: spell(any(), Damage(Amt::F(|g, _| if g.nonland_left || g.warped { 3 } else { 2 }), Sel::T(0))), ..card("Plasma Bolt", "{R}", "Sorcery", (0, 0)) },
        CardDef { ai: Ai::Burn(3), modes: spell(any(), Seq(vec![Damage(n(3), Sel::T(0)), Do(|g, c| empower_jace(g, c.you, 1))])), ..card("No Admittance", "{1}{R}", "Sorcery", (0, 0)) },
        CardDef {
            token: true, colors: U,
            acts: vec![Act { ai: (24, 24), ..act("Surveil 1", Cost { loyalty: Some(-1), ..Default::default() }, Surveil(n(1))) }, Act { ai: (66, 66), ..act("Draw a card", Cost { loyalty: Some(-3), ..Default::default() }, Draw(Who::You, n(1))) }],
            ..card("Jace", "", "Planeswalker — Jace", (0, 0))
        },
        CardDef {
            trigs: vec![Trig {
                targets: t1("Choose target opponent", Z_PL, opponent),
                ..trig("1 damage to target opponent", |g, e, me| matches!(e, Ev::AttackDeclared(p, _) if *p == g.o(me).ctrl) && g.attackers().any(|i| g.ch(i).subs & lizard() != 0), Damage(n(1), Sel::T(0)))
            }],
            acts: vec![Act { once_per_turn: true, cond: Some(|g, me| g.p(1 - g.o(me).ctrl).lost > 0), ..act("Put a +1/+1 counter on this creature", Cost { mana: Mana::parse("{1}{R}"), ..Default::default() }, Counters(Sel::This, n(1))) }],
            ..card("Hired Claw", "{R}", "Creature — Lizard Mercenary", (1, 2))
        },
        CardDef {
            kw: MENACE,
            trigs: vec![trig("Creatures you control get +1/+0 until end of turn", |g, e, me| matches!(e, Ev::Damage { tgt: Tgt::Player(p), combat: false, .. } if *p != g.o(me).ctrl), Pump(Sel::All(yours), n(1), n(0), 0, Dur::Eot))],
            ..card("Master of Barbs", "{1}{R}", "Creature — Lizard Bard", (2, 1))
        },
        CardDef {
            kw: HASTE,
            trigs: vec![Trig { targets: t1("Choose an instant or sorcery card in your graveyard", Z_GY, your_gy_spell), ..trig("Target instant or sorcery card in your graveyard gains flashback", enters, GiveFlashback(Sel::T(0))) }],
            ..card("Stingcaster Mage", "{1}{R}", "Creature — Human Wizard", (2, 1))
        },
        CardDef {
            prepared_spell: Some("Vicious Verse"),
            trigs: vec![Trig { iff: Some(|g, c| !g.o(c.src).prepared), ..trig("Becomes prepared", |g, e, me| your_step(g, e, me, Step::Upkeep), Prepare(Sel::This, true)) }],
            ..card("Stingerquill Voxmancer", "{B/R}", "Creature — Goblin Sorcerer", (1, 2))
        },
        CardDef { ai: Ai::Face(1), modes: spell(t1("Choose target opponent", Z_PL, opponent), Damage(n(1), Sel::T(0))), ..card("Vicious Verse", "{B/R}", "Sorcery", (0, 0)) },
        CardDef { statics: vec![Static { affects: yours, cond: None, eff: SEff::Kw(HASTE) }], ..card("Samut, Hazoret's Champion", "{1}{R}", "Legendary Creature — Human Warrior Cleric", (2, 2)) },
        CardDef {
            kw: PROWESS,
            dmg_mod: Some(|g, me, src, t, combat| { let you = g.o(me).ctrl; (!combat && g.o(src).ctrl == you && match t { Tgt::Player(p) => p != you, Tgt::Obj(i, _) => g.o(i).ctrl != you }) as i32 }),
            ..card("Tomik, Izzet Sparkmage", "{1}{R}", "Legendary Creature — Human Wizard", (1, 2))
        },
        CardDef {
            kw: FLYING | HASTE, plot: Some(Mana::parse("{1}{R}")),
            trigs: vec![trig("+2/+0 until end of turn", your_noncreature_spell, Pump(Sel::This, n(2), n(0), 0, Dur::Eot))],
            ..card("Slickshot Show-Off", "{1}{R}", "Creature — Bird Wizard", (1, 2))
        },
        // ===== white =====
        CardDef { trigs: vec![exile_until()], ..card("Banishing Light", "{2}{W}", "Enchantment", (0, 0)) },
        CardDef {
            leyline: true, gain_bonus: 1,
            statics: vec![Static { affects: yours, cond: Some(|g, me| g.p(g.o(me).ctrl).life >= 27), eff: SEff::Pump(2, 2) }],
            ..card("Leyline of Hope", "{2}{W}{W}", "Enchantment", (0, 0))
        },
        CardDef {
            enchant: Some(TSpec { prompt: "Choose a creature you control to enchant", min: 1, max: 1, zones: Z_BF, ok: your_creature }),
            trigs: vec![exile_until()],
            statics: vec![Static { affects: host, cond: None, eff: SEff::Pump(1, 0) }, Static { affects: host, cond: None, eff: SEff::Kw(LIFELINK) }, Static { affects: host, cond: None, eff: SEff::Ward(2) }],
            ..card("Sheltered by Ghosts", "{1}{W}", "Enchantment — Aura", (0, 0))
        },
        CardDef { trigs: vec![trig("Put a +1/+1 counter on this creature", you_gain, Counters(Sel::This, n(1)))], ..card("Ajani's Pridemate", "{1}{W}", "Creature — Cat Soldier", (2, 2)) },
        CardDef {
            trigs: vec![Trig { iff: Some(|g, c| g.creatures(c.you).count() >= 3), ..trig("+1/+1 until end of turn and you gain 1 life", |g, e, me| your_step(g, e, me, Step::CombatBegin), Seq(vec![Pump(Sel::This, n(1), n(1), 0, Dur::Eot), Gain(Who::You, n(1))])) }],
            ..card("Leonin Vanguard", "{W}", "Creature — Cat Soldier", (1, 1))
        },
        CardDef { kw: FLYING | LIFELINK, ..card("Healer's Hawk", "{W}", "Creature — Bird", (1, 1)) },
        CardDef {
            kw: FLYING | LIFELINK,
            trigs: vec![Trig { iff: Some(|g, c| g.p(c.you).descended), ..trig("Scry 1", |g, e, me| your_step(g, e, me, Step::End), Scry(n(1))) }],
            ..card("Ruin-Lurker Bat", "{W}", "Creature — Bat", (1, 1))
        },
        CardDef {
            trigs: vec![
                trig("Put a +1/+1 counter on this creature", you_gain, Counters(Sel::This, n(1))),
                Trig { targets: t1("Choose a creature you control to get the counters", Z_BF, your_creature), ..trig("Put its counters on target creature you control", dies, Counters(Sel::T(0), Amt::F(|g, c| g.o(c.src).lki_plus as i32))) },
            ],
            statics: vec![Static { affects: itself, cond: Some(|g, me| g.p(g.o(me).ctrl).lost > 0), eff: SEff::Kw(FLYING | VIGILANCE) }],
            ..card("Essence Channeler", "{1}{W}", "Creature — Bat Cleric", (2, 1))
        },
        CardDef {
            trigs: vec![trig("You gain 1 life", |g, e, me| matches!(e, Ev::Enter(i) if *i != me && g.ch(*i).is(CREATURE) && g.o(*i).ctrl == g.o(me).ctrl), Gain(Who::You, n(1)))],
            ..card("Hinterland Sanctifier", "{W}", "Creature — Rabbit Cleric", (1, 2))
        },
        CardDef {
            kw: FLYING,
            trigs: vec![
                trig("Put a +1/+1 counter on this creature", you_gain, Counters(Sel::This, n(1))),
                Trig { once_per_turn: true, ..trig("Draw a card", |_, e, me| matches!(e, Ev::Counters(i, _) if *i == me), Draw(Who::You, n(1))) },
            ],
            ..card("Exemplar of Light", "{2}{W}{W}", "Creature — Angel", (3, 3))
        },
        CardDef {
            warp: Some(Mana::parse("{W}")),
            trigs: vec![
                trig("You gain 1 life", |g, e, me| matches!(e, Ev::Enter(i) if g.ch(*i).is(CREATURE | ARTIFACT) && g.o(*i).ctrl == g.o(me).ctrl), Gain(Who::You, n(1))),
                trig("Draw a card if you've gained 3 or more life this turn", |g, e, me| your_step(g, e, me, Step::End), If(|g, c| g.p(c.you).gained >= 3, Box::new(Draw(Who::You, n(1))), Box::new(Nop))),
            ],
            ..card("Haliya, Guided by Light", "{2}{W}", "Legendary Creature — Human Soldier", (3, 3))
        },
        // ===== blue and black: lands =====
        CardDef { mana: tap_for(U), ..card("Island", "", "Basic Land — Island", (0, 0)) },
        CardDef { mana: tap_for(B), ..card("Swamp", "", "Basic Land — Swamp", (0, 0)) },
        CardDef {
            mana: tap_for(U), land_choice: Some(LandChoice::BeholdJace),
            acts: vec![Act { ai: (19, 45), ..act("Empower Jace 2", Cost { mana: Mana::parse("{2}{U}"), tap: true, ..Default::default() }, Do(|g, c| empower_jace(g, c.you, 2))) }],
            ..card("Theorist's Sanctum", "", "Land — Island", (0, 0))
        },
        CardDef {
            mana: vec![mana(U), ManaAb { cond: Some(|g, me| { let m = sub_bit("Island") | sub_bit("Swamp"); let p = g.o(me).ctrl; g.bf.iter().any(|i| g.o(*i).ctrl == p && g.ch(*i).subs & m != 0) }), ..mana(B) }],
            ..card("Gloomlake Verge", "", "Land", (0, 0))
        },
        CardDef {
            mana: tap_for(U | B), enters_tapped: Some(|_, _| true),
            acts: vec![Act { ai: (19, -50), ..act("Becomes a 4/4 Shark with deathtouch until end of turn", Cost { mana: Mana::parse("{2}{U}{B}"), ..Default::default() }, Do(|g, c| {
                if g.same(Tgt::Obj(c.src, c.src_zcc)).is_none() { return }
                let f = Float { from: g.o(c.src).def, id: c.src, zcc: c.src_zcc, p: 0, t: 0, kw: DEATHTOUCH, dur: Dur::Eot, you: c.you, lose: false, animate: Some(Animate { types: CREATURE, colors: U | B, subs: sub_bit("Shark"), p: 4, t: 4 }) };
                g.floats.push(f); g.dirty = true;
            })) }],
            trigs: vec![Trig { targets: t1("Choose who mills four cards", Z_PL, |_, _, _, _| true), ..trig("Target player mills four cards", attacks, Do(|g, c| if let Some((_, Tgt::Player(p))) = c.tg.first().copied() { let v: Vec<Id> = g.p(p).lib.iter().rev().take(4).copied().collect(); g.say(|g| format!("{} mills {} cards", g.pname(p), v.len())); g.move_many(&v, Zone::Graveyard) })) }],
            ..card("Restless Reef", "", "Land", (0, 0))
        },
        CardDef {
            mana: tap_for(U | B), enters_tapped: Some(|g, me| { let p = g.o(me).ctrl; g.bf.iter().filter(|i| **i != me && g.o(**i).ctrl == p && g.ch(**i).is(LAND)).count() < 2 }),
            ..card("Shipwreck Marsh", "", "Land", (0, 0))
        },
        CardDef { mana: tap_for(U | B), enters_tapped: Some(|_, _| true), trigs: vec![trig("Surveil 1", enters, Surveil(n(1)))], ..card("Undercity Sewers", "", "Land — Island Swamp", (0, 0)) },
        CardDef { mana: tap_for(U | B), land_choice: Some(LandChoice::PayLife(2)), ..card("Watery Grave", "", "Land — Island Swamp", (0, 0)) },
        CardDef {
            mana: tap_for(C),
            acts: vec![Act {
                targets: t1("Choose a nonbasic land an opponent controls", Z_BF, |g, t, you, _| matches!(t, Tgt::Obj(i, _) if g.ch(i).is(LAND) && !g.ch(i).is(BASIC) && g.o(i).ctrl != you)),
                ai: (-50, 2), ..act("Destroy target nonbasic land an opponent controls; each of you may fetch a basic land", Cost { mana: Mana::parse("{2}"), tap: true, sac_self: true, ..Default::default() }, Seq(vec![Destroy(Sel::T(0)), FetchBasic(Who::Opp, 0), FetchBasic(Who::You, 0)]))
            }],
            ..card("Demolition Field", "", "Land", (0, 0))
        },
        CardDef {
            mana: tap_for(C),
            trigs: vec![trig("Choose a land card name", enters, Ask(|g, c, a| match a {
                Some(o) => { if g.same(Tgt::Obj(c.src, c.src_zcc)).is_some() { g.om(c.src).named = o.n as u16; g.dirty = true; g.say(|g| format!("{} names {}", g.pname(c.you), db().cards[o.n as usize].name)) } true }
                None => { let v = names(|d| d.is(LAND)); g.ask(c.you, DK::Mode, "Choose a land card name", c.src, v); false }
            }))],
            ..card("Petrified Hamlet", "", "Land", (0, 0))
        },
        CardDef {
            mana: tap_for(U | B), enters_tapped: Some(|_, _| true),
            trigs: vec![Trig { targets: t1("Choose target opponent", Z_PL, opponent), ..trig("1 damage to target opponent", enters, Damage(n(1), Sel::T(0))) }],
            ..card("Soured Springs", "", "Land — Desert", (0, 0))
        },
        CardDef {
            mana: tap_for(U | B), enters_tapped: Some(|_, _| true),
            acts: vec![Act { ai: (5, 21), ..act("Draw a card", Cost { mana: Mana::parse("{4}"), tap: true, sac_self: true, ..Default::default() }, Draw(Who::You, n(1))) }],
            ..card("Serpent's Pass", "", "Land", (0, 0))
        },
        // ===== blue =====
        CardDef { ai: Ai::Counter, modes: spell(t1("Choose a spell with mana value 2", Z_ST, |g, t, _, _| matches!(t, Tgt::Obj(i, _) if g.mv(i) == 2)), CounterSpell(Sel::T(0))), ..card("Spell Snare", "{U}", "Instant", (0, 0)) },
        CardDef { ai: Ai::Counter, modes: spell(t1("Choose a noncreature spell", Z_ST, |g, t, _, _| matches!(t, Tgt::Obj(i, _) if !g.d(i).is(CREATURE))), CounterSpell(Sel::T(0))), ..card("Negate", "{1}{U}", "Instant", (0, 0)) },
        CardDef {
            ai: Ai::Counter,
            adds: vec![AddCost { label: "Behold a Jace", cost: Cost { behold_jace: true, ..Default::default() } }, AddCost { label: "Pay {1}", cost: Cost { mana: Mana::parse("{1}"), ..Default::default() } }],
            modes: spell(t1("Choose a spell to counter", Z_ST, |_, _, _, _| true), Seq(vec![CounterSpell(Sel::T(0)), Do(|g, c| empower_jace(g, c.you, 1))])),
            ..card("Countersculpt", "{U}{U}", "Instant", (0, 0))
        },
        CardDef { ai: Ai::Counter, modes: three_steps(), ..card("Three Steps Ahead", "{U}", "Instant", (0, 0)) },
        CardDef {
            ai: Ai::Draw, kicker: Some(Mana::parse("{1}{U}")),
            modes: spell(vec![], Dig { look: Amt::F(|g, c| g.count(|g, i| g.ch(i).is(LAND) && g.o(i).ctrl == c.you)), take: Amt::F(|_, c| 1 + c.kicked as i32), rest: Rest::BottomRandom }),
            ..card("Consult the Star Charts", "{1}{U}", "Instant", (0, 0))
        },
        CardDef {
            ai: Ai::Draw,
            modes: spell(vec![], Dig { look: n(3), take: Amt::F(|g, c| { let l = sub_bit("Lesson"); if g.p(c.you).gy.iter().filter(|i| g.d(**i).subs & l != 0).count() >= 3 { 3 } else { 1 } }), rest: Rest::BottomAny }),
            ..card("Accumulate Wisdom", "{1}{U}", "Instant — Lesson", (0, 0))
        },
        CardDef { ai: Ai::Draw, modes: spell(vec![], Do(|g, c| { g.pm(c.you).jace_flash = true; empower_jace(g, c.you, 8) })), ..card("Jace's Machinations", "{2}{U}", "Instant", (0, 0)) },
        CardDef {
            kw: FLASH | FLYING,
            trigs: vec![
                trig("Draw a card, then discard a card", attacks, Seq(vec![Draw(Who::You, n(1)), Discard(Who::You, n(1))])),
                Trig { iff: Some(|g, c| !g.o(c.src).tok), ..trig("Create a token that's a copy of it", dies, Do(|g, c| { let b = g.o(c.src).base; g.token_copy(b, c.you); })) },
            ],
            ..card("Sphinx of False Conclusions", "{2}{U}{U}", "Creature — Sphinx Illusion", (4, 2))
        },
        CardDef { token: true, colors: U, ..card("Illusion", "", "Creature — Illusion", (1, 1)) },
        CardDef {
            loyalty: 3,
            trigs: vec![trig("You draw a card", |g, e, me| matches!(e, Ev::Step(Step::Draw, p) if *p != g.o(me).ctrl), Draw(Who::You, n(1)))],
            acts: vec![
                Act { ai: (72, 30), ..act("Create a 1/1 blue Illusion", loy(1), Token(Who::You, "Illusion", n(1))) },
                Act { targets: vec![TSpec { prompt: "Choose up to one artifact or creature an opponent controls", min: 0, max: 1, zones: Z_BF, ok: |g, t, you, _| matches!(t, Tgt::Obj(i, _) if g.ch(i).is(ARTIFACT | CREATURE) && g.o(i).ctrl != you) }], ai: (50, 50), ..act("Return up to one target artifact or creature an opponent controls to its owner's hand", loy(-2), Bounce(Sel::T(0))) },
                Act { ai: (80, 80), ..act("Draw three cards, then put X +1/+1 counters on each of your creatures, X being your hand size", loy(-6), Seq(vec![Draw(Who::You, n(3)), Counters(Sel::All(yours), Amt::F(|g, c| g.p(c.you).hand.len() as i32))])) },
            ],
            ..card("The Theorist, Jace Beleren", "{2}{U}{U}", "Legendary Planeswalker — Jace", (0, 0))
        },
        CardDef {
            chapters: vec![
                trig("Scry 2, then draw a card", never, Seq(vec![Scry(n(2)), Draw(Who::You, n(1))])),
                trig("Scry 2, then draw a card", never, Seq(vec![Scry(n(2)), Draw(Who::You, n(1))])),
                trig("Exile this Saga, then return it transformed", never, Do(transform)),
            ],
            back: Some("Avatar Kuruk"),
            ..card("The Legend of Kuruk", "{2}{U}{U}", "Enchantment — Saga", (0, 0))
        },
        CardDef {
            colors: U,
            trigs: vec![trig("Create a 1/1 Spirit", |g, e, me| matches!(e, Ev::Cast(_, p) if *p == g.o(me).ctrl), Token(Who::You, "Spirit", n(1)))],
            acts: vec![Act { exhaust: true, ..act("Take an extra turn after this one", Cost { mana: Mana::parse("{20}"), waterbend: true, ..Default::default() }, Do(|g, c| { g.extra_turns.push(c.you); g.say(|g| format!("{} takes an extra turn after this one", g.pname(c.you))) })) }],
            ..card("Avatar Kuruk", "", "Legendary Creature — Avatar", (4, 3))
        },
        CardDef { token: true, kw: SPIRITS_ONLY, ..card("Spirit", "", "Creature — Spirit", (1, 1)) },
        // ===== black =====
        CardDef {
            ai: Ai::Kill,
            adds: vec![AddCost { label: "Cast it normally", cost: Cost::default() }, AddCost { label: "Blight 1, to gain 2 life", cost: Cost { blight: 1, ..Default::default() } }],
            modes: spell(t1("Choose a creature with mana value 2 or less", Z_BF, |g, t, _, _| matches!(t, Tgt::Obj(i, _) if g.ch(i).is(CREATURE) && g.mv(i) <= 2)), Seq(vec![Destroy(Sel::T(0)), If(|_, c| c.add == 1, Box::new(Gain(Who::You, n(2))), Box::new(Nop))])),
            ..card("Requiting Hex", "{B}", "Instant", (0, 0))
        },
        CardDef {
            ai: Ai::Kill,
            adds: vec![AddCost { label: "Discard a card", cost: Cost { discard: 1, ..Default::default() } }, AddCost { label: "Pay 3 life", cost: Cost { life: 3, ..Default::default() } }],
            modes: spell(t1("Choose a creature or planeswalker to destroy", Z_BF, creature_or_walker), Destroy(Sel::T(0))),
            ..card("Bitter Triumph", "{1}{B}", "Instant", (0, 0))
        },
        CardDef {
            ai: Ai::Kill,
            adds: vec![AddCost { label: "Forage: exile three cards from your graveyard", cost: Cost { gy_exile: 3, ..Default::default() } }, AddCost { label: "Pay {B}", cost: Cost { mana: Mana::parse("{B}"), ..Default::default() } }],
            modes: spell(t1("Choose a creature or planeswalker to destroy", Z_BF, creature_or_walker), Destroy(Sel::T(0))),
            ..card("Feed the Cycle", "{1}{B}", "Instant", (0, 0))
        },
        CardDef {
            ai: Ai::Kill, kw: FLASH, no_hexproof: true,
            trigs: vec![Trig { targets: t1("Choose a creature an opponent controls", Z_BF, opp_creature), ..trig("-3/-3 until end of turn", enters, Pump(Sel::T(0), n(-3), n(-3), 0, Dur::Eot)) }],
            ..card("Nowhere to Run", "{1}{B}", "Enchantment", (0, 0))
        },
        CardDef {
            ai: Ai::Edict,
            modes: spell(t1("Choose target opponent", Z_PL, opponent), Seq(vec![Edict(Who::Opp, |g, p| {
                let v: Vec<Id> = g.bf.iter().copied().filter(|i| g.o(*i).ctrl == p && g.ch(*i).is(CREATURE | PLANESWALKER)).collect();
                let m = v.iter().map(|i| g.mv(*i)).max().unwrap_or(0);
                v.into_iter().filter(|i| g.mv(*i) == m).collect()
            }), Gain(Who::You, n(2))])),
            ..card("Break Under Pressure", "{2}{B}", "Instant", (0, 0))
        },
        CardDef {
            ai: Ai::Sweep,
            adds: vec![AddCost { label: "Cast it normally", cost: Cost::default() }, AddCost { label: "Collect evidence 6", cost: Cost { evidence: 6, ..Default::default() } }],
            modes: spell(vec![], Seq(vec![Destroy(Sel::All(creature)), If(|_, c| c.add == 1, Box::new(Ask(|g, c, a| {
                let p = 1 - c.you;
                if c.stage == 0 {
                    match a {
                        None => { if g.p(p).gy.is_empty() { return true } let v = g.p(p).gy.iter().map(|i| Opt::new(OT::Card).card(*i)).collect(); g.ask(c.you, DK::ChooseCard, "Exile which card, and all others with its name?", c.src, v); return false }
                        Some(o) => { c.x = g.o(o.card).base as i32; g.say(|g| format!("{} exiles {}", g.pname(c.you), g.d(o.card).name)); g.move_to(o.card, Zone::Exile); c.stage = 1; c.evn = 99 }
                    }
                    return purge(g, c, None, p, true);
                }
                purge(g, c, a, p, true)
            })), Box::new(Nop))])),
            ..card("Deadly Cover-Up", "{3}{B}{B}", "Sorcery", (0, 0))
        },
        CardDef {
            ai: Ai::Kill,
            modes: vec![
                Mode { cost: None, label: "Destroy target creature with no counters on it", targets: t1("Choose a creature with no counters", Z_BF, |g, t, _, _| matches!(t, Tgt::Obj(i, _) if g.ch(i).is(CREATURE) && g.o(i).plus == 0 && !(g.ch(i).is(PLANESWALKER) && g.o(i).loyalty > 0))), eff: Destroy(Sel::T(0)) },
                Mode { cost: None, label: "Remove up to three counters from target creature", targets: t1("Choose a creature", Z_BF, |g, t, _, _| matches!(t, Tgt::Obj(i, _) if g.ch(i).is(CREATURE))), eff: Ask(|g, c, a| {
                    let Some(i) = c.tg.first().and_then(|t| g.same(t.1)) else { return true };
                    let k = g.o(i).plus;
                    match a {
                        Some(o) => { g.om(i).plus -= k.signum() * o.n as i16; g.dirty = true; g.say(|g| format!("{} counters are removed from {}", o.n, g.d(i).name)); true }
                        None if k == 0 => true,
                        None => { let v = (0..=k.abs().min(3) as i32).rev().map(|x| Opt::new(OT::Mode).n(x)).collect(); g.ask_l(c.you, DK::Mode, "Remove how many counters?", i, v, vec!["None", "One", "Two", "Three"]); false }
                    }
                }) },
            ],
            ..card("Heartless Act", "{1}{B}", "Instant", (0, 0))
        },
        CardDef {
            ai: Ai::Kill, self_cost: Some(|g, _, p| if g.p(p).life <= 5 { -2 } else { 0 }),
            modes: spell(t1("Choose a creature or planeswalker to exile", Z_BF, creature_or_walker), Ask(|g, c, a| {
                if c.stage == 0 {
                    let Some(i) = c.tg.first().and_then(|t| g.same(t.1)) else { return true };
                    c.x = g.o(i).def as i32; c.evp = g.o(i).ctrl; c.stage = 1; c.evn = 99;
                    g.say(|g| format!("{} is exiled", g.d(i).name));
                    g.move_to(i, Zone::Exile);
                }
                let p = c.evp;
                purge(g, c, a, p, true)
            })),
            ..card("The End", "{2}{B}{B}", "Instant", (0, 0))
        },
        CardDef {
            mana: vec![ManaAb { amount: 2, ..mana(C) }],
            acts: vec![Act { ai: (21, 25), ..act("Draw two cards", Cost { mana: Mana::parse("{2}"), tap: true, sac_self: true, ..Default::default() }, Draw(Who::You, n(2))) }],
            ..card("Hedron Archive", "{4}", "Artifact", (0, 0))
        },
        CardDef {
            ai: Ai::Sweep,
            chapters: vec![
                trig("Destroy all creatures", never, Destroy(Sel::All(creature))),
                Trig { targets: t1("Choose target opponent", Z_PL, opponent), ..trig("Choose a card name; search target opponent's graveyard, hand, and library for up to four cards with that name and exile them", never, Ask(|g, c, a| {
                    let p = 1 - c.you;
                    if c.stage == 0 {
                        match a {
                            None => { let v = names(|d| !d.token && d.back_mv.is_none()); g.ask(c.you, DK::Mode, "Choose a card name", c.src, v); return false }
                            Some(o) => { c.x = o.n; c.stage = 1; c.evn = 4; g.say(|g| format!("{} names {}", g.pname(c.you), db().cards[o.n as usize].name)) }
                        }
                        return purge(g, c, None, p, false);
                    }
                    purge(g, c, a, p, false)
                })) },
                trig("Exile this Saga, then return it transformed", never, Do(transform)),
            ],
            back: Some("Fire Lord Sozin"),
            ..card("The Rise of Sozin", "{4}{B}{B}", "Enchantment — Saga", (0, 0))
        },
        CardDef {
            colors: B, kw: MENACE,
            trigs: vec![
                trig("Add {R}{R}{R} until end of combat", attacks, Do(|g, c| g.pm(c.you).fire += 3)),
                trig("You may pay {X} to put creature cards with total mana value X or less from that player's graveyard onto the battlefield", |_, e, me| matches!(e, Ev::Damage { src, tgt: Tgt::Player(_), combat: true, .. } if *src == me), Ask(|g, c, a| {
                    // c.n: mana value left to spend
                    let p = c.evp;
                    if c.stage == 0 { match a {
                        None => {
                            let m = g.p(p).gy.iter().filter(|i| g.d(**i).is(CREATURE)).map(|i| g.mv(*i)).sum::<i32>();
                            if !g.p(p).gy.iter().any(|i| g.d(*i).is(CREATURE)) { return true }
                            let v = (0..=m).take_while(|x| g.plan(c.you, &Mana { gen: *x, ..Default::default() }, false, NONE).is_some()).map(|x| Opt::new(OT::Mode).n(x)).collect();
                            g.ask(c.you, DK::Mode, "Choose X", c.src, v); return false
                        }
                        Some(o) => { g.pay_mana(c.you, &Mana { gen: o.n, ..Default::default() }); c.n = o.n; c.stage = 1; c.mem.clear() }
                    } } else if let Some(o) = a {
                        if o.ty == OT::Done { for t in std::mem::take(&mut c.mem) { if let Some(i) = g.same(t) { g.enter(i, c.you, NONE, false) } } return true }
                        c.n -= g.mv(o.card); let t = g.tgt(o.card); c.mem.push(t);
                    }
                    let mut v: Vec<Opt> = g.p(p).gy.iter().copied().filter(|i| g.d(*i).is(CREATURE) && g.mv(*i) <= c.n && !c.mem.contains(&g.tgt(*i))).map(|i| Opt::new(OT::Card).card(i)).collect();
                    v.push(Opt::new(OT::Done));
                    g.ask(c.you, DK::ChooseCard, "Choose creature cards to put onto the battlefield, then Done", c.src, v);
                    false
                })),
            ],
            ..card("Fire Lord Sozin", "", "Legendary Creature — Human Noble", (5, 5))
        },
        CardDef {
            ai: Ai::Sweep,
            modes: spell(vec![], Do(|g, c| {
                let v: Vec<Id> = g.bf.iter().copied().filter(|i| g.ch(*i).is(CREATURE) && g.mv(*i) <= c.x).collect();
                let from = g.o(c.src).def;
                for &i in &v { let z = g.o(i).zcc; g.floats.push(Float { from, id: i, zcc: z, p: 0, t: 0, kw: 0, dur: Dur::Eot, you: c.you, lose: true, animate: None }) }
                g.dirty = true; g.refresh();
                let v: Vec<Id> = v.into_iter().filter(|i| !g.ch(*i).has(INDESTRUCTIBLE)).collect();
                for &i in &v { g.say(|g| format!("{} is destroyed", g.d(i).name)) }
                g.move_many(&v, Zone::Graveyard);
            })),
            ..card("Day of Black Sun", "{X}{B}{B}", "Sorcery", (0, 0))
        },
        CardDef {
            adventure: Some("Locthwain Scorn"),
            trigs: vec![Trig { targets: t1("Choose a creature card in a graveyard", Z_GY, |g, t, _, _| matches!(t, Tgt::Obj(i, _) if g.d(i).is(CREATURE))), ..trig("Put target creature card from a graveyard onto the battlefield under your control", |g, e, me| your_step(g, e, me, Step::Upkeep), Do(|g, c| if let Some(i) = c.tg.first().and_then(|t| g.same(t.1)) { g.say(|g| format!("{} returns under {}'s control", g.d(i).name, g.pname(c.you))); g.enter(i, c.you, NONE, false) })) }],
            ..card("Virtue of Persistence", "{5}{B}{B}", "Enchantment", (0, 0))
        },
        CardDef { ai: Ai::Kill, modes: spell(t1("Choose a creature", Z_BF, |g, t, _, _| matches!(t, Tgt::Obj(i, _) if g.ch(i).is(CREATURE))), Seq(vec![Pump(Sel::T(0), n(-3), n(-3), 0, Dur::Eot), Gain(Who::You, n(2))])), ..card("Locthwain Scorn", "{1}{B}", "Sorcery — Adventure", (0, 0)) },
        CardDef {
            trigs: vec![Trig { targets: t1("Choose target opponent", Z_PL, opponent), ..trig("Exile two of the top nine cards of target opponent's library face down; you may play them", enters, Ask(|g, c, a| {
                let p = 1 - c.you;
                if c.stage == 0 { c.stage = 1; c.n = 2; c.mem = g.p(p).lib.iter().rev().take(9).map(|i| g.tgt(*i)).collect() }
                if let Some(o) = a { c.n -= 1; c.mem.retain(|t| *t != g.tgt(o.card)); g.exile_face_down(o.card, c.you) }
                if c.n > 0 && !c.mem.is_empty() {
                    let v = c.mem.iter().filter_map(|t| g.same(*t)).map(|i| Opt::new(OT::Card).card(i)).collect();
                    g.ask(c.you, DK::ChooseCard, "Exile a card face down; you may play it later", c.src, v);
                    return false;
                }
                let mut v: Vec<Id> = c.mem.iter().filter_map(|t| g.same(*t)).collect();
                g.shuffle_vec(&mut v);
                for i in v { g.to_library_bottom(i) }
                true
            })) }],
            ..card("Black Cat, Cunning Thief", "{3}{B}{B}", "Legendary Creature — Human Rogue Villain", (2, 3))
        },
        CardDef {
            cast_exiled: true,
            trigs: vec![
                trig("Add {R}{R} until end of combat", attacks, Do(|g, c| g.pm(c.you).fire += 2)),
                Trig { targets: t1("Choose target opponent", Z_PL, opponent), ..trig("Target opponent exiles a nontoken creature they control, then a nonland card from their graveyard", enters, Ask(|g, c, a| {
                    let p = 1 - c.you;
                    if let Some(o) = a {
                        g.say(|g| format!("{} exiles {}", g.pname(p), g.d(o.card).name));
                        g.move_to(o.card, Zone::Exile);
                        let z = g.o(o.card).zcc; g.with.push((c.src, c.src_zcc, o.card, z));
                        c.stage += 1;
                    }
                    while c.stage < 2 {
                        let v: Vec<Id> = if c.stage == 0 { g.creatures(p).filter(|i| !g.o(*i).tok).collect() } else { g.p(p).gy.iter().copied().filter(|i| !g.d(*i).is(LAND)).collect() };
                        if v.is_empty() { c.stage += 1; continue }
                        g.ask(p, DK::ChooseCard, if c.stage == 0 { "Exile a nontoken creature you control" } else { "Exile a nonland card from your graveyard" }, c.src, v.into_iter().map(|i| Opt::new(OT::Card).card(i)).collect());
                        return false;
                    }
                    true
                })) },
            ],
            ..card("Azula, Cunning Usurper", "{2}{U}{B}{B}", "Legendary Creature — Human Noble Rogue", (4, 4))
        },
        CardDef {
            loyalty: 5, life_from_library: true,
            acts: vec![
                Act { ai: (72, 30), ..act("Look at your top two cards: exile one and put the other into your hand", loy(1), Dig { look: n(2), take: n(1), rest: Rest::Exile }) },
                Act { ai: (74, 30), ..act("Create two 1/1 Nightmares", loy(-2), Token(Who::You, "Nightmare", n(2))) },
                Act { targets: t1("Choose target player", Z_PL, |_, _, _, _| true), ai: (10, 10), ..act("Target player exiles the top X cards of their library, X being the total mana value of your exiled cards", loy(-7), Do(|g, c| if let Some((_, Tgt::Player(p))) = c.tg.first().copied() { let x: i32 = g.p(c.you).exile.iter().map(|i| g.mv(*i)).sum(); let v: Vec<Id> = g.p(p).lib.iter().rev().take(x as usize).copied().collect(); g.say(|g| format!("{} exiles {} cards from the top of their library", g.pname(p), v.len())); g.move_many(&v, Zone::Exile) })) },
            ],
            ..card("Ashiok, Wicked Manipulator", "{3}{B}{B}", "Legendary Planeswalker — Ashiok", (0, 0))
        },
        CardDef {
            token: true, colors: B,
            trigs: vec![Trig { iff: Some(|g, _| g.exiled_now), ..trig("Put a +1/+1 counter on this token", |g, e, me| your_step(g, e, me, Step::CombatBegin), Counters(Sel::This, n(1))) }],
            ..card("Nightmare", "", "Creature — Nightmare", (1, 1))
        },
        // ===== green =====
        CardDef { mana: tap_for(G), ..card("Forest", "", "Basic Land — Forest", (0, 0)) },
        CardDef { acts: vec![fetch(1)], ..card("Evolving Wilds", "", "Land", (0, 0)) },
        CardDef { acts: vec![fetch(1)], ..card("Terramorphic Expanse", "", "Land", (0, 0)) },
        CardDef { acts: vec![fetch(2)], ..card("Fabled Passage", "", "Land", (0, 0)) },
        CardDef {
            acts: vec![fetch(1), Act {
                ai: (1, -50), targets: t1("Choose a creature with power 2 or less", Z_BF, |g, t, _, _| matches!(t, Tgt::Obj(i, _) if g.ch(i).is(CREATURE) && g.ch(i).p <= 2)),
                ..act("A creature with power 2 or less can't be blocked this turn", Cost { tap: true, sac_self: true, ..Default::default() }, Pump(Sel::T(0), n(0), n(0), UNBLOCKABLE, Dur::Eot))
            }],
            ..card("Escape Tunnel", "", "Land", (0, 0))
        },
        CardDef { ai: Ai::Protect, modes: spell(t1("Choose a creature you control", Z_BF, your_creature), Seq(vec![Counters(Sel::T(0), n(1)), Pump(Sel::T(0), n(0), n(0), HEXPROOF, Dur::Eot)])), ..card("Snakeskin Veil", "{G}", "Instant", (0, 0)) },
        CardDef {
            ai: Ai::Protect,
            modes: vec![
                Mode { cost: None, label: "A permanent you control gains hexproof and indestructible", targets: t1("Choose a permanent you control", Z_BF, |g, t, you, _| matches!(t, Tgt::Obj(i, _) if g.o(i).ctrl == you)), eff: Pump(Sel::T(0), n(0), n(0), HEXPROOF | INDESTRUCTIBLE, Dur::Eot) },
                Mode { cost: None, label: "Create a 1/1 Pilot", targets: vec![], eff: Token(Who::You, "Pilot", n(1)) },
            ],
            ..card("Defend the Rider", "{G}", "Instant", (0, 0))
        },
        CardDef { token: true, ..card("Pilot", "", "Creature — Pilot", (1, 1)) },
        CardDef {
            trigs: vec![Trig { targets: t1("Choose a creature you control to get a +1/+1 counter", Z_BF, your_creature), ..trig("Put a +1/+1 counter on target creature you control", landfall, Counters(Sel::T(0), n(1))) }],
            acts: vec![Act { ai: (40, 30), cond: Some(|g, me| !g.ch(me).is(CREATURE)), ..act("Becomes a 7/7 Beast creature as well", Cost { mana: Mana::parse("{5}{G}{G}"), ..Default::default() }, Do(|g, c| {
                if g.same(Tgt::Obj(c.src, c.src_zcc)).is_none() { return }
                let f = Float { from: g.o(c.src).def, id: c.src, zcc: c.src_zcc, p: 0, t: 0, kw: 0, dur: Dur::Forever, you: c.you, lose: false, animate: Some(Animate { types: CREATURE, colors: G, subs: sub_bit("Beast"), p: 7, t: 7 }) };
                g.floats.push(f); g.dirty = true;
            })) }],
            landfall: true, ..card("Ride the Shoopuf", "{1}{G}", "Enchantment", (0, 0))
        },
        CardDef {
            trigs: vec![
                Trig { targets: t1("Choose a land you control to earthbend", Z_BF, |g, t, you, _| matches!(t, Tgt::Obj(i, _) if g.ch(i).is(LAND) && g.o(i).ctrl == you)), ..trig("Earthbend 2, then put a basic land from your library onto the battlefield tapped", enters, Seq(vec![Do(|g, c| earthbend(g, c, 2)), FetchBasic(Who::You, 1)])) },
                trig("Put a quest counter on this enchantment", landfall, Do(|g, c| {
                    if g.same(Tgt::Obj(c.src, c.src_zcc)).is_none() { return }
                    g.om(c.src).quest += 1;
                    let id = c.src;
                    g.event(|| serde_json::json!({"t":"counters","id":id,"kind":"quest","amount":1}));
                    if g.o(c.src).quest >= 4 { let ctx = Ctx::new(g, c.src, c.you); g.pending.push(Pend { ctx, trig: ascension() }) }
                })),
            ],
            landfall: true, ..card("Earthbender Ascension", "{2}{G}", "Enchantment", (0, 0))
        },
        CardDef { modes: spell(vec![], FetchBasic(Who::You, 1)), ..card("Shared Roots", "{1}{G}", "Sorcery — Lesson", (0, 0)) },
        CardDef { mana: tap_for(G), ..card("Llanowar Elves", "{G}", "Creature — Elf Druid", (1, 1)) },
        CardDef {
            trigs: vec![Trig { targets: t1("Choose a creature to get a +1/+1 counter", Z_BF, |g, t, _, _| matches!(t, Tgt::Obj(i, _) if g.ch(i).is(CREATURE))), ..trig("Put a +1/+1 counter on target creature", landfall, Counters(Sel::T(0), n(1))) }],
            acts: vec![Act { ai: (62, 40), cond: Some(|g, me| { let p = g.o(me).ctrl; g.creatures(p).any(|i| g.o(i).plus > 0) }), ..act("Double the +1/+1 counters on each creature you control", Cost { mana: Mana::parse("{3}{G}{G}"), ..Default::default() }, Do(|g, c| for i in g.creatures(c.you).collect::<Vec<_>>() { let k = g.o(i).plus.max(0) as i32; g.add_counters(i, k) })) }],
            landfall: true, ..card("Bristly Bill, Spine Sower", "{1}{G}", "Legendary Creature — Plant Druid", (2, 2))
        },
        CardDef {
            kw: TRAMPLE, enters_counters: 1,
            trigs: vec![trig("Double the +1/+1 counters on this creature", landfall, Counters(Sel::This, Amt::F(|g, c| g.o(c.src).plus.max(0) as i32)))],
            landfall: true, ..card("Mossborn Hydra", "{2}{G}", "Creature — Elemental Hydra", (0, 0))
        },
        CardDef { trigs: vec![trig("Put a +1/+1 counter on this creature", landfall, Counters(Sel::This, n(1)))], landfall: true, ..card("Sazh's Chocobo", "{G}", "Creature — Bird", (0, 1)) },
        CardDef { kw: TRAMPLE, trigs: vec![trig("Double its power until end of turn", landfall, Pump(Sel::This, Amt::F(|g, c| g.ch(c.src).p as i32), n(0), 0, Dur::Eot))], landfall: true, ..card("Tifa Lockhart", "{1}{G}", "Legendary Creature — Human Monk", (1, 2)) },
        CardDef { top_birds: true, ..card("Traveling Chocobo", "{2}{G}", "Creature — Bird", (3, 2)) },
    ]
}
fn landfall(g: &Game, e: &Ev, me: Id) -> bool { matches!(e, Ev::Enter(i) if g.ch(*i).is(LAND) && g.o(*i).ctrl == g.o(me).ctrl) }
/// Sacrifice the land for a basic. 1: it enters tapped, 2: and is untapped again with four or more lands.
fn fetch(how: u8) -> Act { Act { ai: (30, 30), ..act("Put a basic land from your library onto the battlefield tapped", Cost { tap: true, sac_self: true, ..Default::default() }, FetchBasic(Who::You, how)) } }
fn ascension() -> &'static Trig {
    static T: OnceLock<Trig> = OnceLock::new();
    T.get_or_init(|| Trig { targets: t1("Choose a creature you control", Z_BF, your_creature), ..trig("+1/+1 counter and trample until end of turn", never, Seq(vec![Counters(Sel::T(0), n(1)), Pump(Sel::T(0), n(0), n(0), TRAMPLE, Dur::Eot)])) })
}
/// Earthbend N: target land becomes a 0/0 creature with haste and gets N counters. It comes back tapped if it dies or is exiled.
fn earthbend(g: &mut Game, c: &mut Ctx, n: i32) {
    let Some(i) = c.tg.first().and_then(|t| g.same(t.1)) else { return };
    let (from, zcc) = (g.o(c.src).def, g.o(i).zcc);
    g.floats.push(Float { from, id: i, zcc, p: 0, t: 0, kw: HASTE, dur: Dur::Forever, you: c.you, lose: false, animate: Some(Animate { types: CREATURE, colors: 0, subs: 0, p: 0, t: 0 }) });
    g.dirty = true;
    g.add_counters(i, n);
    g.earth.push((i, zcc, c.you));
}
pub fn earth_return() -> &'static Trig {
    static T: OnceLock<Trig> = OnceLock::new();
    T.get_or_init(|| trig("Return this land to the battlefield tapped", never, Do(|g, c| if let Some(i) = g.same(Tgt::Obj(c.src, c.src_zcc)) { if matches!(g.o(i).zone, Zone::Graveyard | Zone::Exile) { g.enter(i, c.you, NONE, true) } })))
}
fn loy(n: i32) -> Cost { Cost { loyalty: Some(n), ..Default::default() } }
const fn mana(mask: u8) -> ManaAb { ManaAb { amount: 1, mask, cond: None, creature_only: false } }
fn never(_: &Game, _: &Ev, _: Id) -> bool { false }
fn attacks(_: &Game, e: &Ev, me: Id) -> bool { matches!(e, Ev::Attacks(i) if *i == me) }
fn creature(g: &Game, i: Id, _: P, _: Id) -> bool { g.ch(i).is(CREATURE) }
fn creature_or_walker(g: &Game, t: Tgt, _: P, _: Id) -> bool { matches!(t, Tgt::Obj(i, _) if g.ch(i).is(CREATURE | PLANESWALKER)) }
fn opp_creature(g: &Game, t: Tgt, you: P, _: Id) -> bool { matches!(t, Tgt::Obj(i, _) if g.ch(i).is(CREATURE) && g.o(i).ctrl != you) }
pub fn jace() -> u64 { static S: OnceLock<u64> = OnceLock::new(); *S.get_or_init(|| sub_bit("Jace")) }
pub fn bird() -> u64 { static S: OnceLock<u64> = OnceLock::new(); *S.get_or_init(|| sub_bit("Bird")) }
pub fn spirit() -> u64 { static S: OnceLock<u64> = OnceLock::new(); *S.get_or_init(|| sub_bit("Spirit")) }
/// One option per card name, in alphabetical order.
fn names(f: fn(&CardDef) -> bool) -> Vec<Opt> {
    let mut v: Vec<(&str, usize)> = db().cards.iter().enumerate().filter(|(_, d)| f(d)).map(|(i, d)| (d.name, i)).collect();
    v.sort();
    v.into_iter().map(|x| Opt::new(OT::Mode).n(x.1 as i32)).collect()
}
/// Spree: every combination of the three parts is one option with its own total cost.
fn three_steps() -> Vec<Mode> {
    let labels = ["", "Counter a spell {1}{U}", "Copy your artifact or creature {3}", "Counter a spell and copy {4}{U}", "Draw two, discard one {2}", "Counter a spell, draw two, discard one {3}{U}", "Copy, draw two, discard one {5}", "All three {6}{U}"];
    (1..8usize).map(|m| {
        let (mut cost, mut targets, mut eff) = (Mana::default(), vec![], vec![]);
        if m & 1 != 0 { cost = cost.plus(&Mana::parse("{1}{U}")); eff.push(CounterSpell(Sel::T(0))); targets.extend(t1("Choose a spell to counter", Z_ST, |_, _, _, _| true)) }
        if m & 2 != 0 {
            cost = cost.plus(&Mana::parse("{3}"));
            targets.extend(t1("Choose an artifact or creature you control to copy", Z_BF, |g, t, you, _| matches!(t, Tgt::Obj(i, _) if g.ch(i).is(ARTIFACT | CREATURE) && g.o(i).ctrl == you)));
            // the copied permanent is always the last target
            eff.push(Do(|g, c| if let Some(i) = c.tg.iter().filter_map(|t| g.same(t.1)).find(|i| g.on_bf(*i)) { let d = g.o(i).def; g.token_copy(d, c.you); }));
        }
        if m & 4 != 0 { cost = cost.plus(&Mana::parse("{2}")); eff.push(Draw(Who::You, n(2))); eff.push(Discard(Who::You, n(1))) }
        Mode { cost: Some(cost), label: labels[m], targets, eff: Seq(eff) }
    }).collect()
}
fn transform(g: &mut Game, c: &mut Ctx) {
    if g.same(Tgt::Obj(c.src, c.src_zcc)).is_none() { return }
    let back = g.d(c.src).back_ix;
    g.move_to(c.src, Zone::Exile);
    if g.o(c.src).zone != Zone::Exile { return }
    g.say(|g| format!("{} returns transformed", g.d(c.src).name));
    g.enter_as(c.src, c.you, NONE, false, back);
}
/// Second half of "exile all cards with that name": c.x is the name, c.evn the most that may be exiled,
/// c.n counts cards taken from the hand. The stage must be 1 at the start.
fn purge(g: &mut Game, c: &mut Ctx, a: Option<Opt>, p: P, draws: bool) -> bool {
    let found = |g: &Game| -> Vec<Id> { let x = g.p(p); x.gy.iter().chain(&x.hand).chain(&x.lib).copied().filter(|i| g.o(*i).base as i32 == c.x).collect() };
    let v = found(g);
    let take = |g: &mut Game, i: Id| { let h = g.o(i).zone == Zone::Hand; g.move_to(i, Zone::Exile); h as i32 };
    match (c.stage, a) {
        (1, None) => {
            c.n = 0;
            let h: Vec<&str> = g.p(p).hand.iter().map(|i| g.d(*i).name).collect();
            g.say(|g| format!("{}'s hand is shown: {}", g.pname(p), if h.is_empty() { "empty".into() } else { h.join(", ") }));
            if !v.is_empty() {
                g.ask_l(c.you, DK::Mode, "Exile every copy found?", c.src, vec![Opt::new(OT::Mode).n(1), Opt::new(OT::Mode).n(0)], vec!["Choose one by one", "Exile all of them"]);
                return false;
            }
        }
        (1, Some(o)) if o.n == 1 => for i in v.into_iter().take(c.evn as usize) { c.n += take(g, i); g.say(|g| format!("{} is exiled", g.d(i).name)) },
        (_, o) => {
            c.stage = 2;
            let mut done = false;
            if let Some(o) = o { if o.ty == OT::Card { c.n += take(g, o.card); c.evn -= 1 } else if o.ty == OT::Done { done = true } }
            let v = found(g);
            if !done && c.evn > 0 && !v.is_empty() {
                let mut o: Vec<Opt> = v.iter().map(|i| Opt::new(OT::Card).card(*i)).collect();
                o.push(Opt::new(OT::Done));
                g.ask(c.you, DK::ChooseCard, "Exile which copies?", c.src, o);
                return false;
            }
        }
    }
    g.shuffle(p);
    if draws { let n = c.n; g.draw(p, n) }
    c.stage = 0;
    true
}
fn exile_until() -> Trig {
    Trig { targets: t1("Choose a nonland permanent an opponent controls to exile", Z_BF, opp_nonland), ..trig("Exile target nonland permanent an opponent controls until this leaves the battlefield", enters, ExileUntilLeaves(Sel::T(0))) }
}
/// Empower Jace N: make a Jace token with no loyalty if you have none, then add N loyalty.
fn empower_jace(g: &mut Game, p: P, n: i16) {
    static J: OnceLock<u16> = OnceLock::new();
    let def = *J.get_or_init(|| db().find("Jace").unwrap());
    let id = match g.bf.iter().copied().find(|i| g.o(*i).def == def && g.o(*i).ctrl == p) { Some(i) => i, None => g.token("Jace", p) };
    g.om(id).loyalty += n;
    g.say(|g| format!("{} empowers Jace ({} loyalty)", g.pname(p), g.o(id).loyalty));
    g.event(|| serde_json::json!({"t":"counters","id":id,"kind":"loyalty","amount":n}));
}

pub fn build() -> Db {
    let mut cards = list();
    let mut subs: Vec<&'static str> = vec![];
    for c in &mut cards {
        for s in &c.sub_names {
            let k = subs.iter().position(|x| x == s).unwrap_or_else(|| { subs.push(s); subs.len() - 1 });
            assert!(k < 64, "too many subtypes");
            c.subs |= 1 << k;
        }
    }
    let all: Vec<&'static str> = cards.iter().map(|c| c.name).collect();
    let ix = |n: Option<&'static str>| n.map(|n| all.iter().position(|x| *x == n).unwrap_or_else(|| panic!("no face {n}")) as u16);
    for c in &mut cards { c.adv_ix = ix(c.adventure); c.prep_ix = ix(c.prepared_spell); c.back_ix = ix(c.back) }
    for i in 0..cards.len() { if let Some(b) = cards[i].back_ix { cards[b as usize].back_mv = Some(cards[i].cost.mv()) } }
    Db { cards, subs }
}
