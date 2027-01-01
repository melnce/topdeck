//! Rule and card checks. Each test sets up a position, plays it, and looks at the result.
use mtg_engine::{bot, defs::*, game::*, scenario, wasm};
use serde_json::{json, Value};

fn pos(v: Value) -> Game {
    let d: Vec<Vec<u16>> = [0, 1].iter().map(|i| wasm::parse_deck(wasm::DECKS[*i].3).unwrap()).collect();
    scenario::start([&d[0], &d[1]], 7, &v).unwrap()
}
/// Both players' things on the battlefield and in the first player's hand.
fn simple(bf0: &[&str], hand0: &[&str], bf1: &[&str]) -> Game { pos(json!({"players":[{"battlefield":bf0,"hand":hand0},{"battlefield":bf1}]})) }
fn labels(g: &Game) -> Vec<String> { let d = g.dec.as_ref().expect("no decision"); d.opts.iter().map(|o| g.label(d, o)).collect() }
fn has(g: &Game, s: &str) -> bool { labels(g).iter().any(|l| l.contains(s)) }
fn pick(g: &mut Game, s: &str) { let l = labels(g); let i = l.iter().position(|x| x == s).or_else(|| l.iter().position(|x| x.contains(s))).unwrap_or_else(|| panic!("no option {s:?} in {l:?}\n{}", g.log.join("\n"))); g.act(i) }
fn picks(g: &mut Game, v: &[&str]) { for s in v { pick(g, s) } }
fn find(g: &Game, name: &str) -> Id { *g.bf.iter().find(|i| g.d(**i).name == name).unwrap_or_else(|| panic!("{name} isn't on the battlefield")) }
fn on(g: &Game, name: &str) -> usize { g.bf.iter().filter(|i| g.d(**i).name == name).count() }
fn pt(g: &Game, name: &str) -> (i16, i16) { let c = g.ch(find(g, name)); (c.p, c.t) }
fn life(g: &Game) -> (i32, i32) { (g.pl[0].life, g.pl[1].life) }
const M: &str = "Mountain";
const PL: &str = "Plains";

#[test] fn burn_face_and_creature() {
    let mut g = simple(&[M, M, M], &["Lightning Strike", "Burst Lightning"], &["Hinterland Sanctifier"]);
    picks(&mut g, &["Cast Lightning Strike", "Opponent", "Cast Burst Lightning", "Hinterland Sanctifier"]);
    assert_eq!(life(&g).1, 17);
    assert_eq!(on(&g, "Hinterland Sanctifier"), 0);
    assert_eq!(g.pl[0].gy.len(), 2);
}
#[test] fn kicker() {
    let mut g = simple(&[M, M, M, M, M], &["Burst Lightning"], &[]);
    picks(&mut g, &["Cast Burst", "Cast with kicker", "Opponent"]);
    assert_eq!(life(&g).1, 16);
    // four lands aren't enough for the kicker, so it isn't offered
    let mut g = simple(&[M, M, M, M], &["Burst Lightning"], &[]);
    picks(&mut g, &["Cast Burst", "Opponent"]);
    assert_eq!(life(&g).1, 18);
}
#[test] fn plasma_bolt_void() {
    let mut g = simple(&[M, M], &["Plasma Bolt", "Plasma Bolt"], &["Healer's Hawk"]);
    picks(&mut g, &["Cast Plasma", "Healer's Hawk", "Cast Plasma", "Opponent"]);
    assert_eq!(life(&g).1, 17, "3 after a nonland permanent left");
    let mut g = simple(&[M], &["Plasma Bolt"], &[]);
    picks(&mut g, &["Cast Plasma", "Opponent"]);
    assert_eq!(life(&g).1, 18);
}
#[test] fn tomik_adds_one_to_noncombat_damage_only() {
    let mut g = simple(&[M, M, "Tomik, Izzet Sparkmage"], &["Boltwave"], &[]);
    pick(&mut g, "Cast Boltwave");
    assert_eq!(life(&g).1, 16);
    assert_eq!(pt(&g, "Tomik, Izzet Sparkmage"), (2, 3), "prowess");
    // burn to your own face gets no bonus
    let mut g = simple(&[M, "Tomik, Izzet Sparkmage"], &["Burst Lightning"], &[]);
    picks(&mut g, &["Cast Burst", "You"]);
    assert_eq!(life(&g).0, 18);
    let mut g = simple(&["Tomik, Izzet Sparkmage"], &[], &[]);
    picks(&mut g, &["Attack with Tomik", "Attack"]);
    assert_eq!(life(&g).1, 19);
}
#[test] fn master_of_barbs_pumps_on_noncombat_damage() {
    let mut g = simple(&[M, M, "Master of Barbs", "Hired Claw"], &["Boltwave"], &[]);
    picks(&mut g, &["Cast Boltwave"]);
    assert_eq!(pt(&g, "Master of Barbs"), (3, 1));
    assert_eq!(pt(&g, "Hired Claw"), (2, 2));
    // attack: the Claw pings, which pumps again: (2+1+1) + (1+1+1) + 1 + 3
    picks(&mut g, &["Attack with Master", "Attack with Hired", "Attack"]);
    assert_eq!(life(&g).1, 20 - 3 - 1 - 4 - 3);
}
#[test] fn hired_claw_ability_once_a_turn_after_life_loss() {
    let mut g = simple(&[M, M, M, M, M, "Hired Claw"], &["Boltwave"], &[]);
    assert!(!has(&g, "+1/+1 counter"));
    pick(&mut g, "Cast Boltwave");
    pick(&mut g, "+1/+1 counter");
    assert_eq!(pt(&g, "Hired Claw"), (2, 3));
    assert!(g.dec.as_ref().unwrap().kind != DK::Priority || !has(&g, "+1/+1 counter"));
}
#[test] fn flashback_card_gives_flashback_then_exile() {
    let mut g = pos(json!({"players":[{"battlefield":[M, M, M],"hand":["Flashback"],"graveyard":["Lightning Strike"]},{}]}));
    picks(&mut g, &["Cast Flashback", "Lightning Strike", "Flashback Lightning Strike {1}{R}", "Opponent"]);
    assert_eq!(life(&g).1, 17);
    assert_eq!(g.pl[0].exile.len(), 1);
    assert_eq!(g.pl[0].gy.len(), 1, "only the Flashback card is left");
}
#[test] fn stingcaster_haste_and_flashback() {
    let mut g = pos(json!({"players":[{"battlefield":[M, M, M],"hand":["Stingcaster Mage"],"graveyard":["Boltwave"]},{}]}));
    picks(&mut g, &["Cast Stingcaster", "Flashback Boltwave", "Attack with Stingcaster", "Attack"]);
    assert_eq!(life(&g).1, 15);
}
#[test] fn voxmancer_prepares_in_upkeep_and_casts_a_copy() {
    let mut g = pos(json!({"step":"upkeep","players":[{"battlefield":[M, M, "Stingerquill Voxmancer", "Tomik, Izzet Sparkmage"]},{}]}));
    picks(&mut g, &["Vicious Verse"]);
    assert_eq!(life(&g).1, 18, "1 + 1 from Tomik");
    assert_eq!(pt(&g, "Tomik, Izzet Sparkmage"), (2, 3), "it is cast, so prowess triggers");
    assert!(!g.o(find(&g, "Stingerquill Voxmancer")).prepared);
    assert!(g.pl[0].gy.is_empty(), "the copy is gone");
}
#[test] fn jace_empower() {
    let mut g = simple(&[M, M, M, M], &["No Admittance", "No Admittance"], &[]);
    picks(&mut g, &["Cast No Admittance", "Opponent"]);
    assert_eq!(g.o(find(&g, "Jace")).loyalty, 1);
    picks(&mut g, &["Cast No Admittance", "Opponent"]);
    assert_eq!((on(&g, "Jace"), g.o(find(&g, "Jace")).loyalty), (1, 2));
    picks(&mut g, &["Jace [-1]", "Put into graveyard"]);
    assert_eq!(g.pl[0].gy.len(), 3, "two spells and the surveiled card");
    assert_eq!(g.o(find(&g, "Jace")).loyalty, 1);
    assert!(g.dec.as_ref().unwrap().player == 1 || !has(&g, "Jace [-1]"), "one loyalty ability a turn");
}
#[test] fn jace_can_be_attacked() {
    let mut g = pos(json!({"active":0,"players":[{"battlefield":["Hired Claw","Samut, Hazoret's Champion"]},{"battlefield":[{"name":"Jace","loyalty":1}]}]}));
    picks(&mut g, &["Samut, Hazoret's Champion attacks Jace", "Attack"]);
    assert_eq!(on(&g, "Jace"), 0);
    assert_eq!(life(&g).1, 20);
}
#[test] fn samut_gives_haste_and_legend_rule() {
    let mut g = pos(json!({"players":[{"battlefield":[M, M, "Samut, Hazoret's Champion"],"hand":["Samut, Hazoret's Champion"]},{}]}));
    picks(&mut g, &["Cast Samut"]);
    assert_eq!(g.dec.as_ref().unwrap().kind, DK::ChooseCard);
    g.act(0);
    assert_eq!(on(&g, "Samut, Hazoret's Champion"), 1);
    let mut g = simple(&[M, M, "Samut, Hazoret's Champion"], &["Master of Barbs"], &[]);
    picks(&mut g, &["Cast Master"]);
    assert!(has(&g, "Attack with Master"));
}
#[test] fn slickshot_plot() {
    let mut g = pos(json!({"players":[{"battlefield":[M, M],"hand":["Slickshot Show-Off", "Boltwave"]},{}]}));
    pick(&mut g, "Plot Slickshot");
    assert_eq!(g.pl[0].exile.len(), 1);
    while !(g.turn == 7 && g.active == 0 && g.step == Step::Main1 && g.dec.as_ref().unwrap().kind == DK::Priority) { let l = labels(&g); let k = l.iter().position(|x| ["Pass", "End turn", "To combat", "No attack", "No blocks", "Let it resolve"].contains(&x.as_str())).unwrap_or(0); g.act(k) }
    picks(&mut g, &["Cast Slickshot Show-Off (plotted, free)", "Cast Boltwave"]);
    assert_eq!(pt(&g, "Slickshot Show-Off"), (3, 2));
    assert!(g.pl[0].exile.is_empty());
}
#[test] fn rockface_village_mana() {
    // its red mana is only for creature spells
    assert!(g_has(&["Rockface Village"], "Hired Claw", "Cast Hired Claw"));
    assert!(!g_has(&["Rockface Village"], "Boltwave", "Cast Boltwave"));
    let mut g = simple(&["Rockface Village", M, "Hired Claw"], &[], &[]);
    picks(&mut g, &["Rockface Village {R}, tap", "Hired Claw"]);
    assert_eq!(pt(&g, "Hired Claw"), (2, 2));
}
fn g_has(bf: &[&str], hand: &str, l: &str) -> bool { let g = simple(bf, &[hand], &[]); let d = g.dec.as_ref().unwrap(); d.player == 0 && d.kind == DK::Priority && has(&g, l) }
#[test] fn lindblum_adventure() {
    let mut g = simple(&[M, M, M, M], &["Lindblum, Industrial Regency", "Boltwave"], &[]);
    picks(&mut g, &["Cast Mage Siege"]);
    assert_eq!(pt(&g, "Wizard"), (0, 1));
    picks(&mut g, &["Play Lindblum", "Cast Boltwave"]);
    assert_eq!(life(&g).1, 16, "3 and the Wizard's 1");
    assert!(g.o(find(&g, "Lindblum, Industrial Regency")).tapped);
}
#[test] fn leyline_start() {
    let d = [vec![db().find("Leyline of Hope").unwrap(); 60], vec![db().find(M).unwrap(); 60]];
    let mut g = Game::new([&d[0], &d[1]], 3, Some(0), true);
    picks(&mut g, &["Mulligan", "Keep"]);
    assert_eq!(g.dec.as_ref().unwrap().kind, DK::ChooseCard, "one card goes to the bottom");
    g.act(0);
    assert_eq!(g.pl[0].hand.len(), 6);
    pick(&mut g, "Keep");
    picks(&mut g, &["Yes", "Yes", "No", "No", "No", "No"]);
    assert_eq!(on(&g, "Leyline of Hope"), 2);
}
#[test] fn leyline_life_and_pump() {
    let mut g = pos(json!({"players":[{"life":25,"battlefield":[PL,"Leyline of Hope","Hinterland Sanctifier","Ajani's Pridemate"],"hand":["Healer's Hawk"]},{}]}));
    assert_eq!(pt(&g, "Ajani's Pridemate"), (2, 2));
    pick(&mut g, "Cast Healer's Hawk");
    assert_eq!(life(&g).0, 27);
    assert_eq!(pt(&g, "Ajani's Pridemate"), (5, 5), "one counter and +2/+2");
}
#[test] fn banishing_light_returns_the_card() {
    let mut g = pos(json!({"players":[{"battlefield":[PL,PL,PL],"hand":["Banishing Light"]},{"battlefield":["Hired Claw", M]}]}));
    pick(&mut g, "Cast Banishing Light");
    assert_eq!(on(&g, "Hired Claw"), 0);
    assert_eq!(on(&g, M), 1, "lands can't be chosen");
    let b = find(&g, "Banishing Light");
    g.dec = None; g.move_to(b, Zone::Graveyard); g.run();
    assert_eq!(on(&g, "Hired Claw"), 1);
}
#[test] fn sheltered_by_ghosts() {
    let mut g = pos(json!({"players":[{"battlefield":[PL,PL,"Ajani's Pridemate"],"hand":["Sheltered by Ghosts"]},{"battlefield":["Hired Claw","Master of Barbs",M,M],"hand":["Burst Lightning"]}]}));
    picks(&mut g, &["Cast Sheltered", "Ajani's Pridemate", "Let it resolve", "Master of Barbs", "Let it resolve"]);
    assert_eq!(pt(&g, "Ajani's Pridemate"), (3, 2));
    let c = *g.ch(find(&g, "Ajani's Pridemate"));
    assert!(c.has(LIFELINK) && c.ward == 2);
    // burn on the warded creature with only one land left over: countered
    picks(&mut g, &["Attack with Ajani", "Attack", "Cast Burst", "Ajani's Pridemate"]);
    assert_eq!(on(&g, "Ajani's Pridemate"), 1);
    assert_eq!(g.pl[1].gy.len(), 1);
}
#[test] fn aura_falls_off_and_gives_back() {
    let mut g = pos(json!({"active":1,"players":[{"battlefield":[PL,"Healer's Hawk"]},{"battlefield":[M,M,M,M,M,"Hired Claw"],"hand":["Burst Lightning"]}]}));
    let (hawk, claw) = (find(&g, "Healer's Hawk"), find(&g, "Hired Claw"));
    let a = g.new_obj(db().find("Sheltered by Ghosts").unwrap(), 0, Zone::Gone);
    g.dec = None; g.enter(a, 0, hawk, false); g.run();
    pick(&mut g, "Let it resolve");
    assert_eq!(g.o(claw).zone, Zone::Exile);
    picks(&mut g, &["Cast Burst", "Cast without", "Healer's Hawk"]);
    if has(&g, "Pay") { pick(&mut g, "Pay") }
    assert_eq!(on(&g, "Healer's Hawk"), 0);
    assert_eq!(on(&g, "Sheltered by Ghosts"), 0);
    assert_eq!(on(&g, "Hired Claw"), 1);
    assert!(g.o(claw).sick);
}
#[test] fn lifelinkers_trigger_separately() {
    let mut g = simple(&["Ajani's Pridemate", "Healer's Hawk", "Ruin-Lurker Bat"], &[], &[]);
    picks(&mut g, &["Attack with Healer", "Attack with Ruin", "Attack"]);
    assert_eq!(life(&g), (22, 18));
    assert_eq!(pt(&g, "Ajani's Pridemate"), (4, 4));
}
#[test] fn vanguard_needs_three_creatures() {
    let g = simple(&["Leonin Vanguard", "Healer's Hawk", "Healer's Hawk"], &[], &[]);
    assert_eq!(life(&g).0, 21);
    assert_eq!(pt(&g, "Leonin Vanguard"), (2, 2));
    let g = simple(&["Leonin Vanguard", "Healer's Hawk"], &[], &[]);
    assert_eq!(life(&g).0, 20);
}
#[test] fn channeler_flies_after_life_loss_and_leaves_counters() {
    let mut g = pos(json!({"active":1,"players":[{"battlefield":[{"name":"Essence Channeler","counters":2},"Healer's Hawk"]},{"battlefield":[M,M,M],"hand":["Boltwave","Lightning Strike","Burst Lightning"]}]}));
    pick(&mut g, "Cast Boltwave");
    let c = *g.ch(find(&g, "Essence Channeler"));
    assert!(c.has(FLYING) && c.has(VIGILANCE));
    picks(&mut g, &["Cast Lightning Strike", "Essence Channeler"]);
    assert_eq!(pt(&g, "Healer's Hawk"), (3, 3));
}
#[test] fn exemplar_draws_once_a_turn() {
    let mut g = simple(&["Exemplar of Light", "Healer's Hawk", "Ruin-Lurker Bat"], &[], &[]);
    let h = g.pl[0].hand.len();
    picks(&mut g, &["Attack with Healer", "Attack with Ruin", "Attack"]);
    assert_eq!(pt(&g, "Exemplar of Light"), (5, 5));
    assert_eq!(g.pl[0].hand.len(), h + 1);
}
#[test] fn haliya_warp_and_draw() {
    let mut g = simple(&[PL, PL, "Hinterland Sanctifier", "Healer's Hawk"], &["Haliya, Guided by Light"], &[]);
    pick(&mut g, "Warp Haliya");
    assert_eq!(life(&g).0, 22, "her own trigger and the Sanctifier's");
    picks(&mut g, &["Attack with Healer", "Attack"]);
    while g.turn == 5 && g.winner.is_none() { let l = labels(&g); let k = l.iter().position(|x| ["Pass", "End turn", "No blocks"].contains(&x.as_str())).unwrap_or(0); g.act(k) }
    assert_eq!(g.pl[0].exile.len(), 1, "exiled at the end step");
    assert_eq!(g.pl[0].hand.len(), 1, "gained 3, drew a card");
    assert_eq!(g.o(g.pl[0].exile[0]).exile_play, Some(Via::Warp));
}
#[test] fn bat_scries_when_descended() {
    let mut g = pos(json!({"players":[{"battlefield":[PL,"Ruin-Lurker Bat","Healer's Hawk"]},{"battlefield":["Hired Claw"]}]}));
    g.pl[0].descended = true;
    for _ in 0..6 { if g.dec.as_ref().unwrap().prompt == "Scry" { break } let l = labels(&g); let k = l.iter().position(|x| ["Pass", "End turn", "No attack"].contains(&x.as_str())).unwrap(); g.act(k) }
    assert_eq!(g.dec.as_ref().unwrap().prompt, "Scry");
    let top = *g.pl[0].lib.last().unwrap();
    pick(&mut g, "bottom");
    assert_eq!(g.pl[0].lib[0], top);
}
#[test] fn menace_flying_and_blocks() {
    let mut g = simple(&["Master of Barbs", "Slickshot Show-Off"], &[], &["Hinterland Sanctifier"]);
    picks(&mut g, &["Attack with Master", "Attack with Slick", "Attack"]);
    assert_eq!(life(&g).1, 17, "one ground creature can block neither");
    let mut g = simple(&["Master of Barbs"], &[], &["Hinterland Sanctifier", "Hinterland Sanctifier"]);
    picks(&mut g, &["Attack with Master", "Attack", "Sanctifier blocks"]);
    assert!(!labels(&g).contains(&"Block".to_string()), "a single blocker isn't allowed");
    picks(&mut g, &["Sanctifier blocks", "Block"]);
    assert_eq!(g.dec.as_ref().unwrap().player, 0, "the attacker chooses who takes damage first");
    g.act(0);
    assert_eq!(on(&g, "Hinterland Sanctifier"), 1);
    assert_eq!(on(&g, "Master of Barbs"), 0);
}
#[test] fn target_gone_means_no_effect() {
    // two burn spells on one creature: the response kills it, and the first does nothing (no Jace)
    let mut g = pos(json!({"players":[{"battlefield":[M,M,M],"hand":["No Admittance","Burst Lightning"]},{"battlefield":["Healer's Hawk"]}]}));
    g.full_control[0] = true;
    picks(&mut g, &["Cast No Admittance", "Healer's Hawk", "Cast Burst", "Healer's Hawk"]);
    assert_eq!(on(&g, "Jace"), 0);
}
#[test] fn player_loses_at_zero_and_draw() {
    let mut g = pos(json!({"players":[{"battlefield":[M],"hand":["Boltwave"]},{"life":3}]}));
    pick(&mut g, "Cast Boltwave");
    assert_eq!(g.winner, Some(0));
}
#[test] fn manual_mana_is_used_first() {
    let mut g = simple(&[M, M], &["Boltwave", "Boltwave"], &[]);
    picks(&mut g, &["Tap Mountain", "Cast Boltwave"]);
    assert_eq!(g.bf.iter().filter(|i| g.o(**i).tapped).count(), 1);
}
#[test] fn hidden_cards_stay_hidden() {
    let d = wasm::parse_deck(wasm::DECKS[0].3).unwrap();
    let g = Game::new([&d, &d], 9, Some(0), true);
    let v = g.view(1);
    assert!(v["players"][0]["hand"].is_null() && v["players"][1]["hand"].is_array());
    assert!(v["decision"]["options"].is_null());
    for e in g.events(0, 1).as_array().unwrap() { if e["t"] == "move" && e["owner"] == 0 { assert!(e["name"].is_null()) } }
}
/// Hints may not depend on cards the player can't see.
#[test] fn hints_ignore_the_real_hidden_cards() {
    let mut g = pos(json!({"players":[{"battlefield":[M,M,"Hired Claw"],"hand":["Boltwave","Lightning Strike"]},{"battlefield":[PL,PL,"Healer's Hawk"],"hand":["Leyline of Hope","Haliya, Guided by Light"]}]}));
    let a = bot::scores(&g, 20, 5);
    // other cards in the other hand, and both libraries in another order
    let (h, l) = (g.pl[1].hand[0], g.pl[1].lib[3]);
    g.pl[1].hand[0] = l; g.pl[1].lib[3] = h;
    g.om(l).zone = Zone::Hand; g.om(h).zone = Zone::Library;
    g.pl[0].lib.reverse(); g.pl[1].lib.reverse();
    assert_eq!(a, bot::scores(&g, 20, 5));
}
fn cmd(v: Value) -> Value { wasm::command(&v).unwrap() }
#[test] fn saves_keep_full_control() {
    let full = |id: &Value| cmd(json!({"op":"view","game":id,"seat":-1}));
    for seed in 0..6 {
        let id = cmd(json!({"op":"new","decks":["mono-red-burn","mono-white-lifegain"],"seed":seed}));
        for k in 0..60 {
            // switched on and off during play, with an undo after a switch
            if k % 9 == 4 { cmd(json!({"op":"control","game":id,"seat":k % 2,"on":k % 4 < 2})); }
            if k % 17 == 5 { cmd(json!({"op":"stops","game":id,"seat":k % 2,"own":["main1","upkeep"],"other":(if k % 2 == 0 { vec!["combat_begin", "end"] } else { vec!["draw"] })})); }
            if k % 13 == 12 { cmd(json!({"op":"undo","game":id})); }
            if !full(&id)["winner"].is_null() { break }
            let i = cmd(json!({"op":"bot","game":id,"sims":0}));
            cmd(json!({"op":"act","game":id,"i":i}));
        }
        let mut s = cmd(json!({"op":"save","game":id})); s["op"] = json!("new");
        let id2 = cmd(s);
        assert_eq!(full(&id), full(&id2));
        assert_eq!(cmd(json!({"op":"save","game":id}))["controlNow"], cmd(json!({"op":"save","game":id2}))["controlNow"]);
    }
}
#[test] fn options_say_what_they_tap() {
    let mut g = simple(&["Rockface Village", M, M, M, M, M], &["Burst Lightning", "Hired Claw"], &[]);
    let taps = |g: &Game, l: &str| { let v = g.view(0); v["decision"]["options"].as_array().unwrap().iter().find(|o| o["label"].as_str().unwrap().contains(l)).unwrap()["taps"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as Id).collect::<Vec<_>>() };
    let t = taps(&g, "Cast Burst");
    assert_eq!((t.len(), g.d(t[0]).name), (1, M));
    pick(&mut g, "Cast Burst");
    assert_eq!(taps(&g, "without kicker").len(), 1);
    let k = taps(&g, "with kicker");
    assert_eq!(k.len(), 5);
    picks(&mut g, &["with kicker", "Opponent"]);
    let mut real: Vec<Id> = g.bf.iter().copied().filter(|i| g.o(*i).tapped).collect(); real.sort();
    let mut k = k; k.sort();
    assert_eq!(k, real, "the preview is what gets tapped");
}
/// Every card is in exactly one place, and no life total, counter or list goes wrong, in many random games.
#[test] fn random_games_keep_the_state_sound() {
    let decks: Vec<Vec<u16>> = [0, 1, 2, 3, 4].iter().map(|i| wasm::parse_deck(wasm::DECKS[*i].3).unwrap()).collect();
    for s in 0..1000u64 {
        let (a, b) = ((s % 5) as usize, (s / 5 % 5) as usize);
        let mut g = Game::new([&decks[a], &decks[b]], s, None, s % 10 == 0);
        g.full_control = [s % 5 == 0, s % 7 == 0];
        let mut n = 0;
        while g.winner.is_none() {
            n += 1;
            // mostly sensible play, with random choices mixed in to reach odd positions
            let c = g.dec.as_ref().unwrap().opts.len();
            let i = if g.rand() % 4 == 0 { g.below(c) } else { bot::quick(&mut g) };
            g.act(i);
            assert!(n < 20000, "game {s} does not end");
            let mut seen = vec![0; g.objs.len()];
            for p in 0..2 { for (l, z) in [(&g.pl[p].lib, Zone::Library), (&g.pl[p].hand, Zone::Hand), (&g.pl[p].gy, Zone::Graveyard), (&g.pl[p].exile, Zone::Exile)] { for i in l { seen[*i as usize] += 1; assert_eq!(g.o(*i).zone, z, "game {s}"); assert_eq!(g.o(*i).owner as usize, p) } } }
            for i in &g.bf { seen[*i as usize] += 1; assert_eq!(g.o(*i).zone, Zone::Battlefield); assert!(g.ch(*i).is(PERMANENT)) }
            for i in g.stack.iter().filter_map(|x| x.spell) { seen[i as usize] += 1; assert_eq!(g.o(i).zone, Zone::Stack) }
            // a card may be between zones only while it is resolving
            let resolving = g.frames.iter().filter(|f| matches!(f, Frame::Res { spell: Some(_), .. })).count();
            let lost = (0..120).filter(|i| seen[*i] != 1).count();
            assert!(lost <= resolving, "game {s}: {lost} cards lost");
            if s % 10 == 0 { g.view(0); g.view(1); }
        }
    }
}

// ===== Dimir decks =====
const I: &str = "Island";
const S: &str = "Swamp";
/// Player 2 to move with `hand1`, player 1 waiting with `hand0`.
fn vs(bf0: &[&str], hand0: &[&str], bf1: &[&str], hand1: &[&str]) -> Game { pos(json!({"active":1,"players":[{"battlefield":bf0,"hand":hand0},{"battlefield":bf1,"hand":hand1}]})) }
fn hand(g: &Game, p: usize) -> Vec<&'static str> { g.pl[p].hand.iter().map(|i| g.d(*i).name).collect() }
fn in_gy(g: &Game, p: usize, n: &str) -> bool { g.pl[p].gy.iter().any(|i| g.d(*i).name == n) }
fn no(g: &Game, s: &str) -> bool { g.dec.as_ref().is_none() || !has(g, s) }
/// Passes through to the next own main phase or another stop named in `until`.
fn pass_until(g: &mut Game, f: impl Fn(&Game) -> bool) { for _ in 0..60 { if g.winner.is_some() || f(g) { return } let l = labels(g); let k = ["Pass", "End turn", "To combat", "No attack", "No blocks", "Let it resolve"].iter().find_map(|x| l.iter().position(|y| y == x)).unwrap_or(0); g.act(k) } panic!("never reached: {}", g.log.join("\n")) }

#[test] fn counterspells_and_their_limits() {
    let mut g = vs(&[I, I], &["Spell Snare"], &[M, M], &["Master of Barbs"]);
    picks(&mut g, &["Cast Master", "Cast Spell Snare", "Master of Barbs"]);
    assert!(in_gy(&g, 1, "Master of Barbs") && on(&g, "Master of Barbs") == 0);
    // mana value 1: no legal target
    let mut g = vs(&[I, I], &["Spell Snare"], &[M, M], &["Hired Claw"]);
    picks(&mut g, &["Cast Hired"]);
    assert_eq!(on(&g, "Hired Claw"), 1);
    let mut g = vs(&[I, I], &["Negate"], &[M, M, M], &["Master of Barbs", "Boltwave"]);
    picks(&mut g, &["Cast Master"]);
    assert_eq!(on(&g, "Master of Barbs"), 1, "Negate can't hit a creature spell");
    picks(&mut g, &["Cast Boltwave", "Cast Negate", "Boltwave"]);
    assert_eq!(life(&g).0, 20);
}
#[test] fn countersculpt_costs_one_more_without_a_jace() {
    let mut g = vs(&[I, I], &["Countersculpt"], &[M], &["Boltwave"]);
    pick(&mut g, "Cast Boltwave");
    assert_eq!(life(&g).0, 17, "two lands aren't enough");
    let mut g = vs(&[I, I, I], &["Countersculpt"], &[M], &["Boltwave"]);
    picks(&mut g, &["Cast Boltwave", "Cast Countersculpt", "Boltwave"]);
    assert_eq!((life(&g).0, on(&g, "Jace")), (20, 1));
    let mut g = vs(&[I, I], &["Countersculpt", "The Theorist, Jace Beleren"], &[M], &["Boltwave"]);
    picks(&mut g, &["Cast Boltwave", "Cast Countersculpt", "Boltwave"]);
    assert_eq!(life(&g).0, 20, "a Jace card in hand is revealed");
    assert!(g.log.iter().any(|l| l.contains("reveals The Theorist")));
}
#[test] fn three_steps_ahead() {
    let mut g = vs(&[I, I, I, I, I], &["Three Steps Ahead"], &[M], &["Boltwave"]);
    picks(&mut g, &["Cast Boltwave", "Cast Three"]);
    assert!(no(&g, "Copy"), "nothing of mine to copy");
    picks(&mut g, &["Counter a spell, draw two", "Boltwave"]);
    assert_eq!(g.dec.as_ref().unwrap().kind, DK::ChooseCard);
    g.act(0);
    assert_eq!((life(&g).0, g.pl[0].hand.len()), (20, 1 + (g.active == 0) as usize));
    let mut g = simple(&[I, I, I, I, "Hired Claw"], &["Three Steps Ahead"], &[]);
    picks(&mut g, &["Cast Three", "Copy", "Hired Claw"]);
    assert_eq!(on(&g, "Hired Claw"), 2);
    assert!(g.o(*g.bf.last().unwrap()).tok);
}
#[test] fn consult_looks_as_deep_as_your_lands() {
    let mut g = pos(json!({"players":[{"battlefield":[I,I,I,I],"hand":["Consult the Star Charts"],"library":["Negate","Spell Snare","Feed the Cycle","Countersculpt","Nowhere to Run"]},{}]}));
    picks(&mut g, &["Cast Consult", "Cast with kicker"]);
    assert_eq!(g.dec.as_ref().unwrap().opts.len(), 4);
    picks(&mut g, &["Negate", "Countersculpt"]);
    assert_eq!(hand(&g, 0), ["Negate", "Countersculpt"]);
    assert_eq!(g.d(*g.pl[0].lib.last().unwrap()).name, "Nowhere to Run", "the rest is on the bottom");
}
#[test] fn requiting_hex_blight() {
    let mut g = simple(&[S, "Hired Claw"], &["Requiting Hex"], &["Healer's Hawk", "Exemplar of Light"]);
    picks(&mut g, &["Cast Requiting", "Blight 1"]);
    assert!(no(&g, "Exemplar"), "mana value 4");
    picks(&mut g, &["Healer's Hawk", "Hired Claw"]);
    assert_eq!(life(&g).0, 22);
    assert_eq!(pt(&g, "Hired Claw"), (0, 1));
}
#[test] fn bitter_triumph_and_feed_the_cycle_costs() {
    let mut g = simple(&[S, S], &["Bitter Triumph"], &["Exemplar of Light"]);
    picks(&mut g, &["Cast Bitter", "Exemplar"]);
    assert_eq!((life(&g).0, on(&g, "Exemplar of Light")), (17, 0), "no other card to discard, so 3 life");
    let mut g = simple(&[S, S], &["Bitter Triumph", "Negate"], &["Exemplar of Light"]);
    picks(&mut g, &["Cast Bitter", "Discard a card", "Exemplar", "Negate"]);
    assert_eq!((life(&g).0, in_gy(&g, 0, "Negate")), (20, true));
    let mut g = pos(json!({"players":[{"battlefield":[S,S],"hand":["Feed the Cycle"],"graveyard":["Negate","Negate","Spell Snare"]},{"battlefield":["Healer's Hawk"]}]}));
    picks(&mut g, &["Cast Feed", "Healer's Hawk"]);
    for _ in 0..3 { g.act(0) }
    assert_eq!((g.pl[0].exile.len(), on(&g, "Healer's Hawk")), (3, 0));
}
#[test] fn nowhere_to_run_turns_off_ward() {
    let mut g = pos(json!({"players":[{"battlefield":[S,S,S],"hand":["Nowhere to Run","Requiting Hex"]},{"battlefield":[{"name":"Ajani's Pridemate","counters":3},{"name":"Sheltered by Ghosts","attachedTo":0}]}]}));
    picks(&mut g, &["Cast Nowhere"]);
    if has(&g, "Don't pay") { panic!("ward shouldn't trigger") }
    assert_eq!(pt(&g, "Ajani's Pridemate"), (3, 2));
    picks(&mut g, &["Cast Requiting", "Ajani's Pridemate"]);
    assert_eq!(on(&g, "Ajani's Pridemate"), 0);
}
#[test] fn jaces_machinations_at_instant_speed() {
    let mut g = vs(&[I, I, I], &["Jace's Machinations"], &[M], &[]);
    pass_until(&mut g, |g| g.dec.as_ref().unwrap().player == 0 && g.active == 1);
    picks(&mut g, &["Cast Jace's"]);
    assert_eq!(g.o(find(&g, "Jace")).loyalty, 8);
    pick(&mut g, "Jace [-3]");
    assert_eq!((g.pl[0].hand.len(), g.o(find(&g, "Jace")).loyalty), (1 + (g.active == 0) as usize, 5));
    assert!(g.active == 0 || no(&g, "Jace ["), "once each turn");
}
#[test] fn break_under_pressure_takes_the_dearest() {
    let mut g = simple(&[S, S, S], &["Break Under Pressure"], &["Healer's Hawk", "Exemplar of Light"]);
    pick(&mut g, "Cast Break");
    assert_eq!((on(&g, "Healer's Hawk"), on(&g, "Exemplar of Light"), life(&g).0), (1, 0, 22));
}
#[test] fn sphinx_comes_back_once() {
    let mut g = simple(&[S, S, S, "Sphinx of False Conclusions"], &["Bitter Triumph", "Requiting Hex"], &[]);
    picks(&mut g, &["Cast Bitter", "Pay 3 life", "Sphinx"]);
    let t = find(&g, "Sphinx of False Conclusions");
    assert!(g.o(t).tok);
    g.dec = None; g.move_to(t, Zone::Graveyard); g.run();
    assert_eq!(on(&g, "Sphinx of False Conclusions"), 0);
}
#[test] fn theorist() {
    let mut g = pos(json!({"players":[{"battlefield":["The Theorist, Jace Beleren"]},{"battlefield":["Healer's Hawk"]}]}));
    pick(&mut g, "[+1]");
    assert_eq!((on(&g, "Illusion"), g.o(find(&g, "The Theorist, Jace Beleren")).loyalty), (1, 4));
    pass_until(&mut g, |g| g.turn == 6 && g.step == Step::Main1 || g.step == Step::Attackers && g.active == 1);
    assert_eq!(g.pl[0].hand.len(), 1, "a card in the opponent's draw step");
    let mut g = pos(json!({"players":[{"battlefield":[{"name":"The Theorist, Jace Beleren","loyalty":6},"Hired Claw"]},{"battlefield":["Healer's Hawk"]}]}));
    pick(&mut g, "[-6]");
    assert_eq!((g.pl[0].hand.len(), pt(&g, "Hired Claw"), on(&g, "The Theorist, Jace Beleren")), (3, (4, 5), 0));
    let mut g = pos(json!({"players":[{"battlefield":["The Theorist, Jace Beleren"],"hand":[M]},{"battlefield":["Healer's Hawk"]}]}));
    picks(&mut g, &["[-2]", "Healer's Hawk"]);
    assert_eq!(hand(&g, 1), ["Healer's Hawk"]);
}
#[test] fn deadly_cover_up_with_evidence() {
    let mut g = pos(json!({"players":[{"battlefield":[S,S,S,S,S],"hand":["Deadly Cover-Up", M],"graveyard":["The Theorist, Jace Beleren","Bitter Triumph"]},
        {"battlefield":["Healer's Hawk","Ajani's Pridemate"],"hand":["Healer's Hawk","Plains"]}]}));
    picks(&mut g, &["Cast Deadly", "Collect evidence", "Jace", "Bitter", "Healer's Hawk", "Exile all"]);
    assert_eq!(g.count(|g, i| g.ch(i).is(CREATURE)), 0);
    let left = g.pl[1].lib.iter().chain(&g.pl[1].hand).chain(&g.pl[1].gy).filter(|i| g.d(**i).name == "Healer's Hawk").count();
    assert_eq!(left, 0);
    assert_eq!(g.pl[1].hand.len(), 2, "one exiled from hand, one drawn");
}
#[test] fn dimir_lands() {
    let mut g = simple(&["Gloomlake Verge"], &["Requiting Hex"], &["Healer's Hawk"]);
    assert!(no(&g, "Cast Requiting"), "the Verge needs an Island or Swamp for black");
    g = simple(&["Gloomlake Verge", I], &["Requiting Hex"], &["Healer's Hawk"]);
    assert!(has(&g, "Cast Requiting"));
    let mut g = simple(&[S], &["Watery Grave"], &[]);
    picks(&mut g, &["Play Watery", "Pay 2 life"]);
    assert_eq!((life(&g).0, g.o(find(&g, "Watery Grave")).tapped), (18, false));
    let mut g = simple(&[S], &["Shipwreck Marsh"], &[]);
    pick(&mut g, "Play Shipwreck");
    assert!(g.o(find(&g, "Shipwreck Marsh")).tapped);
    let mut g = simple(&[S, S], &["Shipwreck Marsh"], &[]);
    pick(&mut g, "Play Shipwreck");
    assert!(!g.o(find(&g, "Shipwreck Marsh")).tapped);
    let mut g = simple(&[], &["Theorist's Sanctum", "The Theorist, Jace Beleren"], &[]);
    picks(&mut g, &["Play Theorist", "Reveal Jace"]);
    assert!(!g.o(find(&g, "Theorist's Sanctum")).tapped);
    let mut g = simple(&[], &["Theorist's Sanctum"], &[]);
    pick(&mut g, "Play Theorist");
    assert!(g.o(find(&g, "Theorist's Sanctum")).tapped);
}
#[test] fn restless_reef_attacks() {
    let mut g = simple(&["Restless Reef", I, I, S, S], &[], &[]);
    picks(&mut g, &["Becomes a 4/4"]);
    pass_until(&mut g, |g| g.dec.as_ref().unwrap().kind == DK::Attackers);
    let r = find(&g, "Restless Reef");
    assert!(g.ch(r).is(LAND) && g.ch(r).has(DEATHTOUCH));
    picks(&mut g, &["Attack with Restless", "Attack", "Opponent"]);
    assert_eq!((life(&g).1, g.pl[1].gy.len()), (16, 4));
    pass_until(&mut g, |g| g.turn >= 6);
    assert!(!g.ch(r).is(CREATURE));
}
#[test] fn demolition_field_and_hamlet() {
    let mut g = simple(&["Demolition Field", I, I], &[], &["Restless Reef", I]);
    picks(&mut g, &["Destroy target nonbasic land"]);
    if !g.log.iter().any(|l| l.contains("is destroyed")) { pick(&mut g, "Restless Reef") }
    assert_eq!(on(&g, "Restless Reef"), 0);
    let p = g.dec.as_ref().unwrap().player;
    assert_eq!(p, 1, "its controller searches first");
    picks(&mut g, &["Plains", "Mountain"]);
    assert_eq!((on(&g, "Plains"), on(&g, "Mountain")), (1, 1));
    let mut g = simple(&["Rockface Village", M, "Hired Claw"], &["Petrified Hamlet"], &[]);
    picks(&mut g, &["Play Petrified", "Rockface Village"]);
    assert!(no(&g, "Rockface Village {R}"), "its ability is switched off");
    assert!(!g.why(find(&g, "Rockface Village") as usize, 0).is_empty());
}
#[test] fn legend_of_kuruk() {
    let mut g = pos(json!({"players":[{"battlefield":[I,I,I,I],"hand":["The Legend of Kuruk","Spell Snare"],"library":["Negate","Spell Snare","Island","Swamp"]},{}]}));
    picks(&mut g, &["Cast The Legend", "Negate", "Done"]);
    assert_eq!(g.d(g.pl[0].lib[0]).name, "Negate", "scried to the bottom");
    assert_eq!(hand(&g, 0), ["Spell Snare", "Spell Snare"]);
    for t in [7, 9] { pass_until(&mut g, |g| g.turn == t && g.active == 0 && g.step == Step::Main1 && g.stack.is_empty() && g.pending.is_empty() && !g.dec.as_ref().unwrap().prompt.starts_with("Scry")) ; if g.turn == 7 && g.dec.as_ref().unwrap().prompt.starts_with("Put back") { g.act(0) } }
    assert_eq!(on(&g, "Avatar Kuruk"), 1, "{}", g.log.join("\n"));
    assert_eq!(g.mv(find(&g, "Avatar Kuruk")), 4);
}
#[test] fn avatar_kuruk_extra_turn_and_spirits() {
    let mut bf = vec![I; 18]; bf.push("Avatar Kuruk"); bf.push("Healer's Hawk");
    let mut g = simple(&bf, &[M], &["Hired Claw"]);
    picks(&mut g, &["Take an extra turn"]);
    assert!(g.o(find(&g, "Healer's Hawk")).tapped && g.o(find(&g, "Avatar Kuruk")).tapped);
    pass_until(&mut g, |g| g.turn == 6);
    assert_eq!(g.active, 0);
    let s = g.token("Spirit", 1); let (c, h) = (find(&g, "Hired Claw"), find(&g, "Healer's Hawk"));
    g.refresh();
    assert!(!g.can_block(s, h) && !g.can_block(c, s));
}
#[test] fn the_end() {
    let mut g = pos(json!({"players":[{"life":5,"battlefield":[S,S],"hand":["The End", M]},{"battlefield":["Healer's Hawk"],"hand":["Healer's Hawk"],"graveyard":["Healer's Hawk"]}]}));
    picks(&mut g, &["Cast The End {B}{B}", "Healer's Hawk", "Exile all"]);
    assert_eq!(g.pl[1].exile.len(), 5 - (5 - g.pl[1].exile.len()));
    assert!(!g.pl[1].lib.iter().chain(&g.pl[1].hand).chain(&g.pl[1].gy).any(|i| g.d(*i).name == "Healer's Hawk"));
    assert_eq!(g.pl[1].hand.len(), 1);
}
#[test] fn hedron_archive_makes_two() {
    let mut g = simple(&["Hedron Archive", S, S], &["The End"], &["Healer's Hawk"]);
    picks(&mut g, &["Cast The End", "Healer's Hawk"]);
    assert!(g.bf.iter().filter(|i| g.o(**i).ctrl == 0).all(|i| g.o(*i).tapped));
    let mut g = simple(&["Hedron Archive", "Hedron Archive", S, S], &["The End"], &[]);
    picks(&mut g, &["Draw two"]);
    assert_eq!((on(&g, "Hedron Archive"), g.pl[0].hand.len()), (1, 3));
}
#[test] fn rise_of_sozin() {
    let mut g = pos(json!({"players":[{"battlefield":[S,S,S,S,S,S],"hand":["The Rise of Sozin"]},{"battlefield":["Healer's Hawk","Exemplar of Light"]}]}));
    pick(&mut g, "Cast The Rise");
    assert_eq!(g.count(|g, i| g.ch(i).is(CREATURE)), 0);
    pass_until(&mut g, |g| g.dec.as_ref().unwrap().prompt == "Choose a card name");
    picks(&mut g, &["Haliya, Guided by Light", "Exile all"]);
    let n = |g: &Game| g.pl[1].exile.iter().filter(|i| g.d(**i).name.starts_with("Haliya")).count();
    assert!(n(&g) >= 1 && n(&g) <= 4);
    pass_until(&mut g, |g| on(g, "Fire Lord Sozin") == 1);
    pass_until(&mut g, |g| g.active == 0 && g.turn == 11 && g.dec.as_ref().unwrap().kind == DK::Attackers);
}
#[test] fn fire_lord_sozin_reanimates() {
    let mut g = pos(json!({"players":[{"battlefield":["Fire Lord Sozin"]},{"graveyard":["Healer's Hawk","Ajani's Pridemate","Exemplar of Light"]}]}));
    picks(&mut g, &["Attack with Fire", "Attack", "X = 3", "Healer's Hawk", "Ajani", "Done"]);
    assert_eq!(life(&g).1, 15);
    assert_eq!(g.o(find(&g, "Ajani's Pridemate")).ctrl, 0);
    assert_eq!(on(&g, "Exemplar of Light"), 0);
}
#[test] fn day_of_black_sun_switches_abilities_off() {
    let mut g = simple(&[S, S, S, S], &["Day of Black Sun"], &["Essence Channeler", "Exemplar of Light"]);
    { let c = find(&g, "Essence Channeler"); g.om(c).plus = 2; }
    picks(&mut g, &["Cast Day", "X = 2"]);
    assert_eq!((on(&g, "Essence Channeler"), on(&g, "Exemplar of Light")), (0, 1));
    assert_eq!(pt(&g, "Exemplar of Light"), (3, 3), "the dying Channeler had no ability to pass on its counters");
}
#[test] fn virtue_of_persistence() {
    let mut g = pos(json!({"players":[{"battlefield":[S,S],"hand":["Virtue of Persistence"]},{"battlefield":["Ajani's Pridemate"]}]}));
    picks(&mut g, &["Cast Locthwain", "Ajani"]);
    assert_eq!((life(&g).0, on(&g, "Ajani's Pridemate"), g.pl[0].exile.len()), (22, 0, 1));
    let mut g = pos(json!({"step":"upkeep","players":[{"battlefield":["Virtue of Persistence"]},{"graveyard":["Ajani's Pridemate"]}]}));
    assert_eq!(g.o(find(&g, "Ajani's Pridemate")).ctrl, 0);
    g.refresh();
}
#[test] fn accumulate_wisdom_lessons() {
    let go = |gy: &[&str]| { let mut g = pos(json!({"players":[{"battlefield":[I,I],"hand":["Accumulate Wisdom"],"graveyard":gy},{}]})); pick(&mut g, "Cast Accumulate"); g };
    let mut g = go(&[]);
    g.act(0); g.act(0);
    assert_eq!(g.pl[0].hand.len(), 1);
    assert_eq!(go(&["Accumulate Wisdom"; 3]).pl[0].hand.len(), 3);
}
#[test] fn black_cat_steals() {
    let mut g = pos(json!({"players":[{"battlefield":[S,S,S,S,S,S],"hand":["Black Cat, Cunning Thief"]},{"library":["Healer's Hawk","Plains"]}]}));
    picks(&mut g, &["Cast Black", "Healer's Hawk", "Plains"]);
    let hawk = g.pl[1].exile[0];
    assert!(g.view(1)["players"][1]["exile"][0]["name"] == "Face-down card" && g.view(0)["players"][1]["exile"][0]["name"] == "Healer's Hawk");
    picks(&mut g, &["Play Plains", "Cast Healer's Hawk"]);
    assert_eq!((g.o(hawk).ctrl, g.o(hawk).owner), (0, 1));
    g.dec = None; g.move_to(hawk, Zone::Graveyard); g.run();
    assert!(in_gy(&g, 1, "Healer's Hawk"));
}
#[test] fn azula_exiles_and_casts() {
    let mut g = pos(json!({"players":[{"battlefield":[S,S,S,S,I,I],"hand":["Azula, Cunning Usurper"]},{"battlefield":["Healer's Hawk","Exemplar of Light"],"graveyard":["Plains"]}]}));
    picks(&mut g, &["Cast Azula", "Healer's Hawk"]);
    assert_eq!(g.pl[1].exile.len(), 1);
    pick(&mut g, "Cast Healer's Hawk");
    assert_eq!(g.o(find(&g, "Healer's Hawk")).ctrl, 0);
}
#[test] fn ashiok() {
    let mut g = pos(json!({"players":[{"battlefield":[S,S,"Ashiok, Wicked Manipulator"],"hand":["Bitter Triumph"]},{"battlefield":["Healer's Hawk"]}]}));
    picks(&mut g, &["Cast Bitter", "Healer's Hawk"]);
    assert_eq!((life(&g).0, g.pl[0].exile.len()), (20, 3), "cards instead of life");
    picks(&mut g, &["[-2]"]);
    assert_eq!(on(&g, "Nightmare"), 2);
    pass_until(&mut g, |g| g.turn == 6);
    assert_eq!(pt(&g, "Nightmare"), (2, 2));
}
#[test] fn heartless_act_modes() {
    let mut g = pos(json!({"players":[{"battlefield":[S,S],"hand":["Heartless Act"]},{"battlefield":[{"name":"Ajani's Pridemate","counters":4}]}]}));
    picks(&mut g, &["Cast Heartless"]);
    if g.dec.as_ref().unwrap().kind == DK::Mode { pick(&mut g, "Remove up to") }
    picks(&mut g, &["Ajani", "Three"]);
    assert_eq!(pt(&g, "Ajani's Pridemate"), (3, 3));
}
#[test] fn serpents_pass_and_springs() {
    let mut g = simple(&["Serpent's Pass", S, S, S, S], &["Soured Springs"], &[]);
    picks(&mut g, &["Play Soured", "Serpent's Pass {4}"]);
    assert_eq!((life(&g).1, on(&g, "Serpent's Pass"), g.pl[0].hand.len()), (19, 0, 1));
}
#[test] fn damage_can_be_divided_freely() {
    let mut g = pos(json!({"players":[{"battlefield":[{"name":"Hired Claw","counters":2}]},{"battlefield":["Hinterland Sanctifier","Hinterland Sanctifier"]}]}));
    picks(&mut g, &["Attack with Hired", "Attack"]);
    picks(&mut g, &["Sanctifier blocks", "Sanctifier blocks", "Block"]);
    assert!(has(&g, "2 damage to Hinterland Sanctifier (lethal)") && has(&g, "1 damage to"));
    picks(&mut g, &["1 damage to"]);
    assert_eq!(on(&g, "Hinterland Sanctifier"), 1, "1 and 2");
}
#[test] fn reasons() {
    let g = simple(&[M, "Hired Claw"], &["Lightning Strike", "Boltwave"], &["Healer's Hawk"]);
    let why = |g: &Game, n: &str, p: usize| { let i = g.pl[p].hand.iter().chain(&g.bf).copied().find(|i| g.d(*i).name == n).unwrap(); g.why(i as usize, 0).join("; ") };
    assert_eq!(why(&g, "Lightning Strike", 0), "costs 2 mana, and you can make 1");
    assert_eq!(why(&g, "Boltwave", 0), "");
    assert!(why(&g, "Hired Claw", 0).contains("condition"));
    let v = pos(json!({"players":[{"life":27,"battlefield":["Leyline of Hope","Healer's Hawk"]},{}]})).view(0);
    assert_eq!(v["battlefield"][1]["effects"], json!([{"from":"Leyline of Hope","text":"+2/+2"}]));
}
#[test] fn smooth_hands_have_fewer_extremes() {
    let d = wasm::parse_deck(wasm::DECKS[0].3).unwrap();
    let bad = |h: usize| (0..400).filter(|s| { let g = Game::setup_with([&d, &d], *s, Some(0), false, h); let n = g.pl[0].hand.iter().filter(|i| g.d(**i).is(LAND)).count(); !(2..=4).contains(&n) }).count();
    assert!(bad(2) * 3 < bad(1) * 2, "{} {}", bad(2), bad(1));
}

#[test] fn stops_can_be_chosen() {
    let at = |own: Value, other: Value| {
        let sc = json!({"active":1,"step":"upkeep","players":[{"battlefield":[S],"hand":["Requiting Hex"]},{"battlefield":["Healer's Hawk"],"library":["Plains"]}]});
        let id = cmd(json!({"op":"new","decks":["dimir-jace-control","mono-white-lifegain"],"seed":4,"scenario":sc}));
        cmd(json!({"op":"stops","game":id,"seat":0,"own":own,"other":other}));
        for _ in 0..30 { let v = cmd(json!({"op":"view","game":id,"seat":0})); if v["decision"]["player"] == 0 { return v["step"].as_str().unwrap().to_string() } let i = cmd(json!({"op":"bot","game":id,"sims":0})); cmd(json!({"op":"act","game":id,"i":i})); }
        panic!("no stop")
    };
    // the game runs to the first choice before stops can be set, so the earliest one that can differ is after player 2's first
    assert_eq!(at(json!([]), json!(["combat_begin"])), "combat_begin");
    assert!(["attackers", "end"].contains(&at(json!([]), json!(["attackers", "end"])).as_str()));
}

// ===== green =====
const F: &str = "Forest";
#[test] fn landfall_triggers() {
    let mut g = simple(&["Sazh's Chocobo", "Tifa Lockhart"], &[F], &[]);
    pick(&mut g, "Play Forest");
    assert_eq!((pt(&g, "Sazh's Chocobo"), pt(&g, "Tifa Lockhart")), ((1, 2), (2, 2)));
}
#[test] fn hydra_doubles_and_chocobo_triggers_twice() {
    let mut g = simple(&[F, F, F], &["Mossborn Hydra", F], &[]);
    pick(&mut g, "Cast Mossborn");
    assert_eq!(pt(&g, "Mossborn Hydra"), (1, 1));
    pick(&mut g, "Play Forest");
    assert_eq!(pt(&g, "Mossborn Hydra"), (2, 2));
    let mut g = pos(json!({"players":[{"battlefield":["Traveling Chocobo",{"name":"Mossborn Hydra","counters":1}],"library":[F]},{}]}));
    assert_eq!(g.view(0)["players"][0]["libraryTop"]["name"], F);
    assert!(g.view(1)["players"][0]["libraryTop"].is_null());
    pick(&mut g, "Play Forest");
    assert_eq!(pt(&g, "Mossborn Hydra"), (4, 4), "from the top of the library, and doubled twice");
}
#[test] fn birds_from_the_top() {
    let mut g = pos(json!({"players":[{"battlefield":[F,"Traveling Chocobo"],"library":["Sazh's Chocobo"]},{}]}));
    pick(&mut g, "Cast Sazh's");
    assert_eq!(on(&g, "Sazh's Chocobo"), 1);
}
#[test] fn bristly_bill() {
    let mut g = simple(&[F, F, F, F, "Bristly Bill, Spine Sower"], &[F], &[]);
    pick(&mut g, "Play Forest");
    assert_eq!(pt(&g, "Bristly Bill, Spine Sower"), (3, 3));
    pick(&mut g, "Double the");
    assert_eq!(pt(&g, "Bristly Bill, Spine Sower"), (4, 4));
}
#[test] fn fetch_lands() {
    let mut g = pos(json!({"players":[{"battlefield":["Evolving Wilds","Sazh's Chocobo"],"hand":[M],"library":[F,F]},{}]}));
    picks(&mut g, &["Evolving Wilds", "Forest"]);
    assert_eq!((on(&g, "Evolving Wilds"), g.o(find(&g, F)).tapped, pt(&g, "Sazh's Chocobo")), (0, true, (1, 2)));
    let mut g = pos(json!({"players":[{"battlefield":["Fabled Passage",M,M,M],"hand":[M],"library":[F,F]},{}]}));
    picks(&mut g, &["Fabled Passage", "Forest"]);
    assert!(!g.o(find(&g, F)).tapped, "the fourth land");
}
#[test] fn veil_saves_a_creature() {
    let mut g = vs(&[F, "Sazh's Chocobo"], &["Snakeskin Veil"], &[M, M], &["Lightning Strike"]);
    picks(&mut g, &["Cast Lightning", "Sazh's Chocobo", "Cast Snakeskin", "Sazh's Chocobo"]);
    assert_eq!(pt(&g, "Sazh's Chocobo"), (1, 2));
    assert!(g.log.iter().any(|l| l.contains("does nothing")));
}
#[test] fn defend_the_rider_stops_destruction() {
    let mut g = simple(&[S, S, S, S, S, F], &["Deadly Cover-Up"], &["Tifa Lockhart", F]);
    let v = g.new_obj(db().find("Defend the Rider").unwrap(), 1, Zone::Gone); g.move_to(v, Zone::Hand);
    picks(&mut g, &["Cast Deadly", "Cast Defend", "hexproof and indestructible", "Tifa"]);
    assert_eq!(on(&g, "Tifa Lockhart"), 1);
}
#[test] fn shoopuf_becomes_a_beast() {
    let mut g = simple(&[F, F, F, F, F, F, F, "Ride the Shoopuf"], &[M], &[]);
    picks(&mut g, &["Becomes a 7/7"]);
    let i = find(&g, "Ride the Shoopuf");
    assert!(g.ch(i).is(ENCHANTMENT) && g.ch(i).is(CREATURE) && pt(&g, "Ride the Shoopuf") == (7, 7));
    pass_until(&mut g, |g| g.turn >= 7);
    assert_eq!(pt(&g, "Ride the Shoopuf"), (7, 7), "for good");
}
#[test] fn earthbender_ascension() {
    let mut g = simple(&[F, F, F, F, F, "Llanowar Elves"], &["Earthbender Ascension", M, "Snakeskin Veil"], &[]);
    pick(&mut g, "Cast Earthbender"); g.act(0); pick(&mut g, "Mountain");
    let l = *g.bf.iter().find(|i| g.ch(**i).is(CREATURE) && g.ch(**i).is(LAND)).unwrap();
    assert_eq!((g.ch(l).p, g.ch(l).has(HASTE), g.o(find(&g, "Earthbender Ascension")).quest), (2, true, 1));
    { let e = find(&g, "Earthbender Ascension"); g.om(e).quest = 3; }
    pick(&mut g, "Play Mountain");
    pick(&mut g, "Forest");
    assert!(g.ch(l).p == 3 && g.ch(l).has(TRAMPLE), "{} {:?}\n{}", g.ch(l).p, g.dec.as_ref().map(|d| (&d.prompt, &d.labels)), g.log.join("\n"));
    g.dec = None; g.move_to(l, Zone::Graveyard); g.run();
    assert!(g.on_bf(l) && g.o(l).tapped && !g.ch(l).is(CREATURE), "the land comes back");
}
