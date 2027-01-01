# Magic engine: game state and action format (v1)

The engine is written in Rust and compiled to WebAssembly. It runs in the browser with no server, and the same code runs natively for fast bot games.
The interface never computes rules. It draws the view, lists the options the engine gives, and sends back the index of one option.

Files (in `/mnt/project-files/mtg/engine/dist/`):
- `engine.js`: one self-contained file. The wasm is inlined as base64, so it can be pasted in a single HTML page.
- `sample-view.json`: one real view. `sample-decisions.json`: a real view for each kind of decision, including scry, surveil, mulligan and modes.

## API

```js
const engine = await MtgEngine.load();
engine.decks();                       // [{id, name, colors, cards:[{name, count}]}]
engine.cards();                       // {"Card Name": CardInfo}
const g = engine.newGame({decks:["a","b"], seed:123, first:0}); // first is optional (random). A deck is an id from decks() or a decklist as text
engine.newGame({decks, seed, smoothHands:true}); // opening hands as in Arena best-of-one: the better of two, by number of lands (as reported by players)
engine.newGame({decks, seed, scenario});  // start from a position, see Scenario
engine.newGame(g.save());             // load a saved game
g.view(seat);                         // View as seen by seat 0 or 1 (hidden cards are removed)
g.view(-1);                           // everything visible, for replays and debugging
g.act(index);                         // choose option `index` of the current decision; returns events[]
g.act(index, seat);                   // same, with the events filtered for that seat
g.bot({level:"easy"|"normal"|"hard"}); // index the bot would choose now; normal takes about 10 ms, hard about 5 times as long
g.analyze({sims:200});                // [{i, label, score}]: how good each option looks, 0 to 1, from simulated games. Hidden cards are guessed at random, never read
g.why(card, seat);                    // string[]: why this card can't be used right now, in plain words; [] if it can
g.fullControl(seat, true);            // stop at every chance to act, as on Arena. Kept by save(), not changed by undo() or restore()
g.save();                             // JSON-safe object: start and choices, for saving or sharing a game
g.free();                             // forget the game
g.undo();                             // back to before the last act(); returns false at the start
g.snapshot();                         // opaque token for the whole state
g.restore(token);                     // back to that state; a token can be restored many times
```

Loop: `v = g.view(me)`. If `v.winner !== null` the game is over. If `v.decision.player === me`, show the options; otherwise call `g.act(g.bot())` after a delay.

## View

```ts
type View = {
  turn: number,                       // 1, 2, 3...
  active: 0|1,                        // whose turn
  step: "mulligan"|"untap"|"upkeep"|"draw"|"main1"|"combat_begin"|"attackers"|"blockers"
       |"damage"|"combat_end"|"main2"|"end"|"cleanup",
  players: [Player, Player],          // by seat, not "me first"
  battlefield: Permanent[],
  stack: StackItem[],                 // last one resolves first
  combat: {attacker:number, defending:number|"player", blockers:number[]}[],
  decision: Decision | null,
  winner: null | 0 | 1 | "draw",
  log: string[]                       // whole game, one readable line each
}
type Player = {
  life: number, poison: number, library: number, handCount: number,
  hand: Card[] | null,                // null for the hidden hand
  graveyard: Card[], exile: Card[],
  mana: {W,U,B,R,G,C: number},        // floating mana
  landPlays: number                   // land plays left this turn
}
type Card = { id:number, name:string, owner:0|1, cost:string, castable?:boolean, note?:string }
type Permanent = Card & {
  controller:0|1, types:string[], subtypes:string[], colors:string[],
  power?:number, toughness?:number, basePower?:number, baseToughness?:number, damage:number,
  loyalty?:number, counters:{[kind:string]:number}, keywords:string[],   // current, all effects applied
  tapped:boolean, sick:boolean, token:boolean,
  attachedTo?:number, attacking:boolean, blocking?:number, face?:string, text:string
}
type StackItem = { id:number, kind:"spell"|"ability", name:string, controller:0|1, source:number, text:string, targets:(number|"p0"|"p1")[] }
type CardInfo = { name, cost, types:string[], subtypes:string[], colors:string[], text, power?, toughness?, loyalty? }
```

`id` is a number for one physical card and stays the same as it moves between zones, so you can animate by id. Players are `"p0"` and `"p1"` wherever a target can be a card or a player.

## Decision

```ts
type Decision = {
  player: 0|1, kind: string, prompt: string, source?: number,
  options: Option[]                   // null when it is the other player's decision (kind and prompt stay)
}
type Option = {
  i: number,                          // pass this to act()
  type: string,                       // see table
  label: string,                      // ready to show on a button
  card?: number,                      // the card or permanent to highlight or click
  target?: number|"p0"|"p1",
  name?: string,                      // card name, when the card isn't in a visible zone
  taps?: number[],                    // cast, activate, kicker question: what automatic payment would tap now
  amount?: number,                    // combat damage given to `card`
  undo?: boolean                      // reverses a selection
}
```

Everything is one choice at a time. Casting a spell with two targets is three decisions.

| kind | option types | how to show it |
|---|---|---|
| `mulligan` | `keep`, `mulligan` | two buttons |
| `priority` | `play_land`, `cast`, `activate`, `mana`, `pass` | highlight the cards; `pass` is the main button. Several options may share one `card`: show a small menu |
| `target` | `target`, `done` | highlight `target`, draw an arrow from `source` |
| `choose_card` | `card`, `done` | card picker (discard, search, scry, sacrifice...) |
| `mode` | `mode` | list of labels (modal spells, X, yes/no, colour) |
| `attackers` | `attack`, `unattack` (undo), `done` | click creatures; `done` confirms |
| `blockers` | `block` (`card` blocks `target`), `unblock` (undo), `done` | click blocker, then attacker |

Mana is paid automatically. The player can also tap lands by hand first with `mana` options.
New option types may appear as cards are added. `label` is always enough to show them as a button.

## Events

`act()` returns what happened in order, for animation:

```ts
{t:"move", id, from, to, owner, name?}     // zones: library hand stack battlefield graveyard exile
{t:"damage", source, target, amount}       // target is an id or "p0"/"p1"
{t:"life", player, amount, total}
{t:"tap"|"untap", id}
{t:"cast"|"trigger"|"activate", id, name, controller}
{t:"resolve"|"counter"|"fizzle", id, name}
{t:"counters", id, kind, amount}
{t:"step", step, turn, active}
{t:"attack", id, target}  {t:"block", id, target}
{t:"token", id, name}     {t:"shuffle", player}   {t:"win", player}
```

`name` is left out of a `move` when the card stays hidden from the viewer; pass the seat to `g.events(seat)` to get the last list already filtered.

## Scenario

```ts
type Scenario = {
  turn?: number, active?: 0|1, step?: "upkeep"|"draw"|"main1"|"attackers"|"main2"|"end",   // defaults: 5, 0, main1
  players: [Side, Side]
}
type Side = {
  life?: number, landPlays?: number, lostThisTurn?: number, gainedThisTurn?: number,
  battlefield?: (string | {name, tapped?, sick?, counters?, damage?, loyalty?, prepared?, attachedTo?})[],  // attachedTo: index in this list
  hand?: string[], graveyard?: string[], exile?: string[],
  library?: string[]                  // top cards, first one on top
}
```

Cards named in the scenario are taken out of the deck. The rest of the deck is the shuffled library.

## Extra fields

- Permanents that can become prepared have `prepared: boolean` and `preparedSpell: string`.
- A card in exile has `note` ("plotted", "on an adventure", "warp: ...") and, if a permanent holds it there, `exiledBy: id`.
- `StackItem.kicked`, `Player.gainedThisTurn`, `Player.lostThisTurn`, event `{t:"prepared", id, value}`.
- A spell on the stack that is a copy, and every token, has a new id.

## Added 2027-01-01, second version

- **Card texts are no longer in the engine.** `cards()[name].text`, `Permanent.text` and a spell's `StackItem.text` are `""`. Load them by name from the optional file `mtg/local/card-texts.json` (`{"Card name": "rules text"}`, tokens and back faces included). Abilities on the stack still have a short text of our own.
- Decks: also `dimir-jace-control` and `dimir-control`.
- `Permanent.effects?: {from, text}[]`: what changes this permanent now and which card does it, e.g. `{from:"Leyline of Hope", text:"+2/+2"}`. Good for a tooltip.
- `Permanent.counters` may hold `-1/-1` and `lore` (Sagas). `Permanent.note` says a name chosen for the card.
- `cards()[name].back`: name of the other side. A card that transforms keeps its `id` and changes its `name`.
- A face-down card in exile is `{id, name:"Face-down card", facedown:true}` for the player who may not look at it.
- You can now cast or play cards from the **other player's** exile zone, and choose cards from the other player's library, hand or graveyard. Use `option.name` when `option.card` isn't in the view.
- Several blockers: the attacker divides damage. `choose_card`, prompt "Divide the combat damage among the blockers"; several options share one `card`, each with its `amount`.
- Scry or surveil above 1: `choose_card` in the library (`name` is set) with `done`, then one more `choose_card` for the order.
- A `mode` decision can have many options: choosing a card name lists every name, and choosing X lists every value. Show more than about eight as a searchable or scrolling list.
- A target that is the only possible player is chosen without asking.
- Stops, like the step markers on Arena: `g.setStops(seat, {own:[...steps], other:[...steps]})` replaces the steps where that player gets to act with nothing waiting to resolve, on their own turn and on the other player's. Default: own `main1, attackers, blockers, main2`; other `attackers, blockers, end`. `view(seat).stops` shows the current ones. The engine still skips a stop where the player can do nothing. Kept by `save()`. Useful to add for Dimir: the other player's `combat_begin`.

## Added 2027-01-01, green deck

- Deck `mono-green-landfall`.
- `Player.libraryTop?: {id, name, ...}`: the top card of the library, only for the player who may look at it (Traveling Chocobo), otherwise `null`. That player can get `play_land` and `cast` options whose `card` is this id. Show it face up on the library pile.
- `Permanent.counters.quest` (Earthbender Ascension). Event `{t:"counters", id, kind:"quest", amount}`.
- A land or an enchantment can become a creature for good (`types`, `power`, `toughness` change, same `id`).
