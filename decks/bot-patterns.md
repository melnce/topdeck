# Play patterns for the bot

Rules the bot can use, one section per deck. Each rule says where it comes from:

- **[seen N]**: I saw it in N games on Twitch (one frame every 10 seconds, so fast actions can be missed).
- **[text]**: follows from the card text or the arithmetic. Not seen, or not checked against games.

Numbers marked *tune* are starting values to try out with bot-against-bot games, not facts.

## Rules for every deck

These close gaps in `quick` in `bot.rs` (read on 2027-01-01).

1. **Lethal first.** Before anything else, add up damage that needs no combat (burn at the face, attack triggers) and damage from attackers nobody can block. If that reaches the opponent's life, do it. [seen 2, both wins by red]
2. **Instants wait.** An instant is cast on the opponent's turn or in response, unless it clears a blocker for an attack this turn or is part of lethal. Today `quick` gives every castable instant 40 against 20 for passing, so it fires them in its own main phase. [seen 7, Dimir]
3. **Order of a main phase:** land, then removal that opens an attack, then attack, then creatures and other sorcery-speed cards. Cast a creature before combat only if it changes combat (haste, a pump, a life gain trigger). [text]
4. **Don't feed a sweeper.** Against a deck with board sweepers (Deadly Cover-Up, Day of Black Sun, Day of Judgment), once my attackers already kill in two turns, keep further creatures in hand from the turn the opponent reaches four lands. *tune* [seen 2: white lifegain and Rakdos Lizards both lost a full board to Deadly Cover-Up on turn five]
5. **Check the swing back.** Before attacking with everything, add up what the opponent's untapped creatures can hit for next turn. If that is my life total or more and I am not winning this turn, keep enough blockers home. [seen 2: a red player at 14 life and a lifegain player at about 30 both died to one counter-attack]

## Dimir control (`dimir-jace-control-bo1.txt`, also fits `dimir-control-bo1.txt`)

Eleven games by one high Mythic player, 8 won: eight Bo1 games (7 won) and three games from Bo3 matches with the exact Jace list (1 won, 2 lost; some cards may have been swapped between games).

**Plan:** trade one cheap answer for each threat, sweep on turn five, land The Theorist, Jace Beleren on an empty board, win slowly.

**Mulligan**
- Keep 2 to 5 lands as now, but with 2 lands also require two spells that cost 2 or less. [text]
- A hand with 5 lands needs a card that draws or a sweeper. [text]

**Holding up mana**
1. On my own turn, by default play a land and pass. Sorcery-speed cards (Jace, Deadly Cover-Up, Break Under Pressure, Jace's Machinations if not at instant speed) are the exceptions below. [seen 7]
2. On the opponent's turn, hold mana in this order: a counterspell that can hit what they can cast, then removal, then Consult the Star Charts. [seen 7]
3. If nothing was worth answering, cast Consult the Star Charts before the opponent's turn ends. Never cast it in my main phase while a counterspell is in hand. Kick it from four lands on. With enough lands, cast a second one in the same turn. [seen 4]
4. A missed land drop changes this: with four or fewer lands and no land in hand, Consult comes before holding a counterspell. [seen 1: found the fifth land for the sweeper the turn before it was needed]

**What to answer, and with what**
- Use the cheapest card that does the job: Requiting Hex (mana value 2 or less), Nowhere to Run (toughness 3 or less), Spell Snare (spell with mana value exactly 2), then Bitter Triumph or Feed the Cycle, then Countersculpt or Three Steps Ahead. [seen 7]
- Always counter or kill: cards that draw every turn, planeswalkers, anti-counterspell creatures (Voice of Victory), life gain engines (Haliya, Essence Channeler, Ajani's Pridemate), and any Aura that exiles on entering (Sheltered by Ghosts: kill the creature in response). [text, and seen 2 for the Pridemate and Voice type of threat]
- Let through: a lone creature with power 2 or less while my life is above 10 and a sweeper is in hand. [seen 3]
- Bitter Triumph: discard a spare land or a dead card; pay 3 life only above 10 life. *tune* [text]
- Blight on Requiting Hex needs a creature of mine; use an Illusion token that is about to die anyway. [text]

- **Mind the timing against pump and protection spells.** Cast removal when the opponent has no untapped mana, if the choice exists. Against one or two untapped green or white mana, cast it in their upkeep or draw step or before attackers are declared, not in the middle of combat. [seen 1: Requiting Hex in combat was stopped by Blossoming Defense, 10 life became 2, and the game was lost]

**Falling behind is normal.** At 8 to 10 life this deck was still winning; one game was won at 6 life against 28. `eval` should value my life low above about 8, then steeply below it. *tune* [seen 4]

**Deadly Cover-Up (sweeper)**
- Cast it when it kills two or more creatures more than it costs me, or when the opponent's attack next turn would leave me at 5 or less. [seen 3: it killed three creatures on turn five in two games]
- If I hold it and have four lands, don't spend spot removal on the second and third small creature unless I would fall under 6 life. [seen 2]
- Collect evidence 6 whenever the graveyard allows it, and name the card the opponent has the most copies of left in hand and library. [seen 2; one opponent conceded on the spot]

**The Theorist, Jace Beleren**
- Cast him when the opponent has at most one small attacker, or the turn after a sweep, and use +1 at once so the Illusion can block for him. Against two small attackers it is still fine at 15 life or more. Don't cast him into three attackers, or into two when I am below 10. [seen 4 for casting him into zero to two creatures, the limits are *tune*]
- Use +1 (a 1/1 Illusion that blocks) nearly every turn. Use −2 only when it removes the last attacker. Use −6 when it wins or refills an empty hand. [seen 3 for +1, text for the rest]
- With Jace out, Countersculpt costs two mana, so keep two blue up from then on. [text, seen 2]

**Blocking:** chump or trade with Illusion tokens to protect Jace [seen 2], or to stay above 5 life. Above 10 life, don't chump just to save life. *tune* [text]

**Attacking:** stay home until the opponent has no creatures and I hold a counterspell or removal, or the hand advantage is three or more cards. Then attack with Restless Reef when four other lands stay open, and with every Illusion that no untapped creature can block. [seen 3]

## Mono-red burn (`mono-red-burn-bo1.txt`)

Nine Bo1 games with a red aggressive deck on the other side of the table, 3 won by red. None was our exact list; what they share with it is Hired Claw, Master of Barbs, Slickshot Show-Off and cheap burn.

**Plan:** the three wins ended on turns four and five. All came from creatures that connected early, with burn clearing one blocker and then finishing. The six losses came when red stopped attacking early, ran out of creatures or swung everything into a board that could hit back.

**Mulligan**
- With 2 or 3 lands, keep if there is a creature that costs 1 or 2. With 4 lands, want two such creatures. Send back 5-land hands. [text]
- A hand with only burn and no creature is a weak keep. [text]

**Early turns**
1. Turn one: Hired Claw over everything else, then Stingerquill Voxmancer. [seen 6 for Claw]
2. Turn two: attack with Claw first if no blocker stops it. Once the opponent has lost life, two creatures or Claw's +1/+1 counter are both fine; prefer the new creature on turn two, the counter when mana is left over later. [seen 2, rest text]
3. Slickshot Show-Off: **plot it on turn two** if there is no better two-drop, then cast it free on the turn with two or more burn spells to follow. Cast it from hand only when it attacks for lethal or near lethal. `quick` scores plotting 15, below passing at 20, so it almost never does this today. [seen 1, a turn-four win]

**Order inside an attacking turn** (this matters more than any other rule here)
1. Creatures that give a bonus: Tomik, Izzet Sparkmage and Samut before burn, Master of Barbs before burn.
2. Sorcery burn at the face or at a blocker (Boltwave, Plasma Bolt, No Admittance, Vicious Verse). Each time it damages the opponent, Master of Barbs gives **every** creature +1/+0, so three attackers turn a 3-damage Boltwave into 6.
3. Attack. Hired Claw's trigger also sets off Master of Barbs.
4. Burst Lightning after blocks: at the face for the extra +1/+0, or to finish a blocker. [text for the order; seen 2 for how large these turns get: 12 damage in one turn with Claw, Gecko and Barbs, and 10 from 5 life with Barbs and another source of pings]

**Burn: face or creature?** In this order:
1. Face, if all burn I can cast this turn plus certain damage is lethal. Count Tomik as +1 per source and Master of Barbs as +1 per unblocked attacker per burn spell. [seen 2]
2. Creature, if it is the only blocker that stops two or more damage this turn. [seen 2]
3. Creature, if it grows or gains life every turn: Ajani's Pridemate, Essence Channeler, Exemplar of Light, Hinterland Sanctifier, Healer's Hawk, Ruin-Lurker Bat, and Llanowar Elves on turn one or two. Kill it before it outgrows 2 or 3 toughness. [text; seen 1 for the mana creature]
4. Face, from the turn when burn in hand plus burn I expect to draw (about one spell every two turns) finishes the opponent within two turns. In practice that starts around 9 life, not at 6 as `quick` has it. *tune* [text]
5. Otherwise hold it. Burn in hand does not get worse, and a sweeper can't kill it. [text]
- Boltwave only hits players. Never hold it back for a creature. [text]
- Kick Burst Lightning only for lethal or to kill something with 3 or 4 toughness. [text]

**Attacking**
- On turns one to four, attack with everything that is not simply killed for nothing. Losing a 2-mana creature for 4 or more damage is a good trade while the opponent is above 10. [seen 3; in a fourth game red held two Hired Claws back as blockers and was beaten by turn four]
- Menace: Master of Barbs is unblockable against one untapped creature. The bot already knows this. [seen 2]
- **Stop swinging with everything** when the opponent has a blocker with 4 or more toughness and the attack is not lethal this turn or next. [seen 2: both times red lost the creatures and then the game]
- From then on keep two blockers at home and win with burn. [text]

**Blocking:** race first. Block only when it kills the attacker, saves the game, or I am behind in the race: compare turns to kill (their life ÷ my damage per turn, burn in hand counted once) with theirs. [text; seen 1 for the loss from 14 life]

**Against sweepers:** keep two creatures in hand once two or three are on the table and the opponent has four lands. [seen 1]

## Mono-white lifegain (`mono-white-lifegain-bo1.txt`)

Ten Bo1 games with white lifegain on the other side, 5 won, 4 lost, 1 whose end I could not read. Some versions had a second colour. Leyline of Hope never appeared, so those rules come from the text.

**Plan:** one-drops that gain life, one creature that grows with every gain, then a race that lifelink wins.

**Mulligan**
- Keep 2 or 3 lands with two or more one-drops. Leyline of Hope in the opening hand is a reason to keep a fair hand, never a bad one. [text]
- A 1-lander with three or more one-drops is still a mulligan when going first. [text]

**Order of play**
1. Turn one: Hinterland Sanctifier, because every later creature then gains life. Next best: Healer's Hawk or Ruin-Lurker Bat, then Leonin Vanguard. [seen 3 for Sanctifier]
2. Turn two: either a card that grows (Ajani's Pridemate, Essence Channeler), or **Haliya for her warp cost plus a one-drop**. Haliya goes first, so the next creature triggers her as well. [seen 1: 24 life on turn two, 28 on turn three]
3. Put the growing creature on the table **before** the cards that gain life in the same turn. [text]
4. Warp Haliya only when this turn gains 3 life (her draw) or the mana has no better use. She comes back later for 3 mana, so warping costs no card. `quick` gives warp a flat 45. [text]
5. Hold Exemplar of Light until a life gain follows in the same turn, because the first counter draws a card. [text]
6. Count to 27 life with Leyline of Hope out: at that point every creature gets +2/+2, so a life gain before combat can turn the attack around. [text]

**Sheltered by Ghosts**
- This is the best card in the race. Put it on a flying lifelinker or the largest creature that can attack this turn, and take the opponent's best nonland permanent. [seen 2: one attack turned 9 life against 19 into 19 against 3]
- Cast it when the opponent is tapped out if possible. If the creature dies in response, the card is wasted. [text]
- Don't put it on a creature that is about to chump. Spread two copies over two creatures. [text]

**Banishing Light:** save it for a planeswalker, a creature too big to race or a card that stops lifegain. Don't spend it on a small creature on turn three. [text]

**Attacking**
- Fliers with lifelink attack every turn unless an untapped flier or reach creature kills them. They win the race alone. [seen 3]
- Ground creatures stay home until the growing one is bigger than every untapped blocker, or Leyline's bonus is on. [seen 1]
- Leonin Vanguard counts creatures at the beginning of combat, so cast creatures before combat to reach three. [text]

**Blocking**
- **Life total is not a reason to stop blocking.** Two games were lost from a high total: one took a hit it could have blocked with a 4/4 and fell from 19 to 9, another died from about 30 to one attack in the air. [seen 2]
- Always block a creature that has a damage trigger if my blocker survives. [seen 1]
- Keep back at least one flier when the opponent has two or more power in the air and I am not winning the race. [seen 1]
- Don't block with the growing creature unless it survives. [text]

**Against sweepers:** the growing creature plus two lifelinkers is enough. Keep the rest in hand from the opponent's fourth land on. [seen 2: lost the whole board both times]

## What to put in the code first

My order by expected gain, for `quick`:

1. Lethal check before every choice, including burn and Master of Barbs.
2. Pass with mana up when holding a counterspell or instant, for Dimir.
3. Sweeper timing, and not overcommitting against one.
4. Cast order in the main phase: bonus creatures, then sorcery burn, then attack.
5. Race and swing-back check for attacks and blocks.
6. Plot, and warp with a reason.

`think` plays out games with `quick`, so better rules here also make the stronger setting better. To check a change, play the new bot against the old one with the same deck on both sides, 200 games or more, alternating who starts.
