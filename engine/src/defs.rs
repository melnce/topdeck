//! Static card definitions: the small language cards are written in.
use crate::game::{Ctx, Ev, Game, Opt, Tgt};
use std::sync::OnceLock;

pub type Id = u16;
pub type P = u8;
pub const NONE: Id = u16::MAX;

// ---- card types (bit mask) ----
pub const LAND: u16 = 1;
pub const CREATURE: u16 = 2;
pub const ARTIFACT: u16 = 4;
pub const ENCHANTMENT: u16 = 8;
pub const PLANESWALKER: u16 = 16;
pub const INSTANT: u16 = 32;
pub const SORCERY: u16 = 64;
pub const LEGENDARY: u16 = 128;
pub const BASIC: u16 = 256;
pub const PERMANENT: u16 = LAND | CREATURE | ARTIFACT | ENCHANTMENT | PLANESWALKER;
pub const TYPE_NAMES: [(u16, &str); 9] = [
    (LEGENDARY, "Legendary"), (BASIC, "Basic"), (LAND, "Land"), (ARTIFACT, "Artifact"), (ENCHANTMENT, "Enchantment"),
    (CREATURE, "Creature"), (PLANESWALKER, "Planeswalker"), (INSTANT, "Instant"), (SORCERY, "Sorcery"),
];

// ---- keywords (bit mask) ----
pub const FLYING: u32 = 1;
pub const REACH: u32 = 1 << 1;
pub const FIRST_STRIKE: u32 = 1 << 2;
pub const DOUBLE_STRIKE: u32 = 1 << 3;
pub const DEATHTOUCH: u32 = 1 << 4;
pub const LIFELINK: u32 = 1 << 5;
pub const TRAMPLE: u32 = 1 << 6;
pub const VIGILANCE: u32 = 1 << 7;
pub const HASTE: u32 = 1 << 8;
pub const HEXPROOF: u32 = 1 << 9;
pub const INDESTRUCTIBLE: u32 = 1 << 10;
pub const MENACE: u32 = 1 << 11;
pub const DEFENDER: u32 = 1 << 12;
pub const FLASH: u32 = 1 << 13;
pub const PROWESS: u32 = 1 << 14;
pub const CANT_BLOCK: u32 = 1 << 15;
pub const UNBLOCKABLE: u32 = 1 << 16;
pub const SPIRITS_ONLY: u32 = 1 << 17;
pub const KW_NAMES: [(u32, &str); 18] = [
    (FLYING, "flying"), (REACH, "reach"), (FIRST_STRIKE, "first strike"), (DOUBLE_STRIKE, "double strike"),
    (DEATHTOUCH, "deathtouch"), (LIFELINK, "lifelink"), (TRAMPLE, "trample"), (VIGILANCE, "vigilance"),
    (HASTE, "haste"), (HEXPROOF, "hexproof"), (INDESTRUCTIBLE, "indestructible"), (MENACE, "menace"),
    (DEFENDER, "defender"), (FLASH, "flash"), (PROWESS, "prowess"), (CANT_BLOCK, "can't block"), (UNBLOCKABLE, "can't be blocked"), (SPIRITS_ONLY, "can't block or be blocked by non-Spirits"),
];

// ---- colours: W U B R G, and C = 32 for colourless mana ----
pub const W: u8 = 1;
pub const U: u8 = 2;
pub const B: u8 = 4;
pub const R: u8 = 8;
pub const G: u8 = 16;
pub const C: u8 = 32;
pub const COLOR_LETTERS: [&str; 6] = ["W", "U", "B", "R", "G", "C"];

/// A mana cost. Each coloured pip is a mask, so a hybrid pip has two bits.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mana { pub gen: i32, pub pips: Vec<u8>, pub x: u8 }
impl Mana {
    pub fn parse(s: &str) -> Mana {
        let mut m = Mana::default();
        for part in s.split('{').filter(|p| !p.is_empty()) {
            let sym = part.trim_end_matches('}');
            if let Ok(n) = sym.parse::<i32>() { m.gen += n; continue }
            if sym == "X" { m.x += 1; continue }
            let mask = sym.split('/').map(|c| match c { "W" => W, "U" => U, "B" => B, "R" => R, "G" => G, "C" => C, o => panic!("mana symbol {o} in {s}") }).fold(0, |a, b| a | b);
            m.pips.push(mask);
        }
        m
    }
    pub fn mv(&self) -> i32 { self.gen + self.pips.len() as i32 }
    pub fn plus(&self, o: &Mana) -> Mana {
        let mut r = self.clone(); r.gen += o.gen; r.pips.extend(&o.pips); r
    }
    pub fn colors(&self) -> u8 { self.pips.iter().fold(0, |a, b| a | b) & 31 }
}

pub type CtxCond = fn(&Game, &Ctx) -> bool;
pub type ObjCond = fn(&Game, Id) -> bool;
/// (game, candidate, controller of the source, source)
pub type Filter = fn(&Game, Id, P, Id) -> bool;
pub type TgtFilter = fn(&Game, Tgt, P, Id) -> bool;

pub enum Amt { N(i32), F(fn(&Game, &Ctx) -> i32) }
#[derive(Clone, Copy, PartialEq)]
pub enum Who { You, Opp, EvPlayer, EachOpp }
pub enum Sel {
    /// the source, if it is still the same object
    This,
    /// targets chosen for slot n
    T(u8),
    /// the object or player of the trigger event
    Ev,
    Player(Who),
    /// objects remembered by an earlier step
    Mem,
    /// permanents matching a filter
    All(Filter),
    /// the permanent the source is attached to
    Host,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Dur { Eot, Forever, YourNextTurn }

#[derive(Clone, Copy, PartialEq)]
pub enum Rest { BottomRandom, BottomAny, Exile }
pub struct AddCost { pub label: &'static str, pub cost: Cost }
/// As a land enters: pay life or show a card so that it enters untapped
#[derive(Clone, Copy, PartialEq)]
pub enum LandChoice { PayLife(i32), BeholdJace }
/// How the bot should use a spell
#[derive(Clone, Copy, Default, PartialEq)]
pub enum Ai { #[default] None, Burn(i32), Face(i32), Kill, Counter, Draw, Sweep, Edict, Protect, Never }

pub enum Eff {
    Seq(Vec<Eff>),
    If(CtxCond, Box<Eff>, Box<Eff>),
    Nop,
    Damage(Amt, Sel),
    Draw(Who, Amt),
    Gain(Who, Amt),
    Lose(Who, Amt),
    Mill(Who, Amt),
    /// the player chooses what to discard
    Discard(Who, Amt),
    Destroy(Sel),
    Exile(Sel),
    /// exile until the source leaves the battlefield
    ExileUntilLeaves(Sel),
    Bounce(Sel),
    Sacrifice(Sel),
    CounterSpell(Sel),
    Pump(Sel, Amt, Amt, u32, Dur),
    Counters(Sel, Amt),
    Token(Who, &'static str, Amt),
    Tap(Sel),
    Untap(Sel),
    Scry(Amt),
    Surveil(Amt),
    /// yes/no question; runs the effect on yes
    May(&'static str, Box<Eff>),
    /// "you may pay {..}. If you do, ..., otherwise ..."
    MayPay(&'static str, Cost, Box<Eff>, Box<Eff>),
    /// the source's prepared state
    Prepare(Sel, bool),
    /// instant/sorcery cards in a graveyard gain flashback until end of turn
    GiveFlashback(Sel),
    /// ward: counter the event spell or ability unless its controller pays
    Ward,
    /// look at the top cards, put some into your hand and the rest elsewhere
    Dig { look: Amt, take: Amt, rest: Rest },
    /// the player sacrifices one permanent of theirs out of those the function returns
    Edict(Who, fn(&Game, P) -> Vec<Id>),
    /// may search for a basic land and put it onto the battlefield
    /// 0: untapped, 1: tapped, 2: tapped, then untapped if you control four or more lands
    FetchBasic(Who, u8),
    /// any effect with choices: gets the answer, and returns false after asking a question
    Ask(fn(&mut Game, &mut Ctx, Option<Opt>) -> bool),
    /// anything without a choice
    Do(fn(&mut Game, &mut Ctx)),
}

#[derive(Clone, Copy)]
pub struct TSpec { pub prompt: &'static str, pub min: u8, pub max: u8, pub zones: u8, pub ok: TgtFilter }
pub const Z_BF: u8 = 1;
pub const Z_PL: u8 = 2;
pub const Z_ST: u8 = 4;
pub const Z_GY: u8 = 8;

/// `cost` is paid on top (spree)
pub struct Mode { pub cost: Option<Mana>, pub label: &'static str, pub targets: Vec<TSpec>, pub eff: Eff }

#[derive(Default)]
pub struct Cost {
    pub mana: Mana,
    pub tap: bool,
    pub sac_self: bool,
    pub life: i32,
    /// loyalty change for planeswalker abilities
    pub loyalty: Option<i32>,
    /// sacrifice N permanents matching the filter
    pub sac: Option<(u8, Filter, &'static str)>,
    pub discard: u8,
    /// exile this many cards from your graveyard (forage)
    pub gy_exile: u8,
    /// exile cards with total mana value N or more from your graveyard (collect evidence)
    pub evidence: u8,
    /// put N -1/-1 counters on a creature you control
    pub blight: u8,
    /// choose a Jace you control or reveal a Jace card from your hand
    pub behold_jace: bool,
    /// artifacts and creatures can be tapped to pay (waterbend)
    pub waterbend: bool,
    /// put the source on the bottom of / exile it from the graveyard etc.
    pub exile_self: bool,
}

pub struct Trig {
    pub text: &'static str,
    pub on: fn(&Game, &Ev, Id) -> bool,
    /// "if" clause, checked when it triggers and again on resolution
    pub iff: Option<CtxCond>,
    pub once_per_turn: bool,
    pub targets: Vec<TSpec>,
    pub eff: Eff,
}
pub struct Act {
    pub text: &'static str,
    pub cost: Cost,
    pub sorcery: bool,
    pub once_per_turn: bool,
    /// exhaust: once per object
    pub exhaust: bool,
    /// the bot's interest in using it: on its own turn, and on the other player's
    pub ai: (i16, i16),
    pub cond: Option<ObjCond>,
    pub targets: Vec<TSpec>,
    pub eff: Eff,
}
pub struct ManaAb { pub amount: u8, pub mask: u8, pub cond: Option<ObjCond>, pub creature_only: bool }

pub enum SEff {
    Pump(i16, i16),
    PumpBy(fn(&Game, Id) -> (i16, i16)),
    Kw(u32),
    Ward(u8),
    AddType(u16),
    LoseAbilities,
    SetPT(i16, i16),
}
pub struct Static { pub affects: Filter, pub cond: Option<ObjCond>, pub eff: SEff }

#[derive(Default)]
pub struct CardDef {
    pub name: &'static str,
    pub cost_str: String,
    pub cost: Mana,
    pub types: u16,
    pub subs: u64,
    pub sub_names: Vec<&'static str>,
    pub colors: u8,
    pub p: i16,
    pub t: i16,
    pub loyalty: i16,
    pub kw: u32,
    pub ward: u8,
    pub token: bool,
    /// one entry for a plain spell; more for "choose one"
    pub modes: Vec<Mode>,
    /// what an Aura can be attached to
    pub enchant: Option<TSpec>,
    pub trigs: Vec<Trig>,
    pub acts: Vec<Act>,
    pub mana: Vec<ManaAb>,
    pub statics: Vec<Static>,
    pub extra_cost: Option<Cost>,
    /// additional costs to choose between; an optional one has an empty first entry
    pub adds: Vec<AddCost>,
    pub land_choice: Option<LandChoice>,
    pub ai: Ai,
    /// Saga chapters, in order; the last one is the final chapter
    pub chapters: Vec<Trig>,
    pub back: Option<&'static str>,
    pub back_ix: Option<u16>,
    /// set on a back face: the mana value of the front
    pub back_mv: Option<i32>,
    /// opponents' creatures lose the protection of hexproof and ward
    pub no_hexproof: bool,
    /// paying life exiles cards from your library instead
    pub life_from_library: bool,
    /// you may cast cards exiled with this during your turn
    pub cast_exiled: bool,
    /// enters with this many +1/+1 counters
    pub enters_counters: i16,
    /// play lands and cast Birds from the top of your library; lands and Birds entering trigger your abilities twice
    pub top_birds: bool,
    /// has a landfall ability (a hint for the bot)
    pub landfall: bool,
    pub kicker: Option<Mana>,
    pub flashback: Option<Mana>,
    pub plot: Option<Mana>,
    pub warp: Option<Mana>,
    pub harmonize: Option<Mana>,
    /// second face castable from hand, then exiled (Adventure)
    pub adventure: Option<&'static str>,
    /// spell a prepared permanent can cast a copy of
    pub prepared_spell: Option<&'static str>,
    /// filled in by the database builder
    pub adv_ix: Option<u16>,
    pub prep_ix: Option<u16>,
    pub enters_prepared: bool,
    pub enters_tapped: Option<ObjCond>,
    pub leyline: bool,
    /// extra life whenever you gain life
    pub gain_bonus: i32,
    /// cost change for spells (game, this permanent, spell, caster)
    pub cost_mod: Option<fn(&Game, Id, Id, P) -> i32>,
    /// cost change of this spell itself
    pub self_cost: Option<fn(&Game, Id, P) -> i32>,
    /// extra damage dealt (game, this permanent, source, target, combat)
    pub dmg_mod: Option<fn(&Game, Id, Id, Tgt, bool) -> i32>,
}
impl CardDef { pub fn is(&self, t: u16) -> bool { self.types & t != 0 } }

pub struct Db { pub cards: Vec<CardDef>, pub subs: Vec<&'static str> }
impl Db {
    pub fn find(&self, name: &str) -> Option<u16> { self.cards.iter().position(|c| c.name == name).map(|i| i as u16) }
}
static DB: OnceLock<Db> = OnceLock::new();
pub fn db() -> &'static Db { DB.get_or_init(crate::cards::build) }
pub fn sub_bit(name: &str) -> u64 { db().subs.iter().position(|s| *s == name).map(|i| 1u64 << i).unwrap_or(0) }
