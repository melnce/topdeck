// Plays games through dist/engine.js the way the page does, and writes the samples. node web/check.js
const fs = require("fs"), path = require("path"), E = require(path.resolve(__dirname, "../dist/engine.js"));
(async () => {
  const e = await E.load(), out = path.resolve(__dirname, "../dist"), ids = e.decks().map(d => d.id);
  const samples = {}; let slow = 0, n = 0, total = 0;
  const assert = (c, m) => { if (!c) throw new Error(m); };
  for (let s = 0; s < 12; s++) {
    const g = e.newGame({ decks: [ids[s % ids.length], ids[(s + 1 + (s >> 2)) % ids.length]], smoothHands: true, seed: s });
    for (let k = 0; k < 3000; k++) {
      const v = g.view(0);
      if (v.winner !== null) break;
      const d = v.decision, key = d.kind + (d.kind === "mode" ? ":" + d.prompt : "");
      if (d.options && (!samples[key] || samples[key].battlefield.length < 4)) samples[key] = v;
      const t = performance.now(); const i = g.bot({ sims: s < 10 ? 0 : 40 }); const ms = performance.now() - t;
      if (s >= 10) { slow = Math.max(slow, ms); total += ms; n++; }
      if (k === 40) { const a = JSON.stringify(g.view(-1)); g.act(i); g.undo(); assert(JSON.stringify(g.view(-1)) === a, "undo changed the game"); }
      if (k === 60) { const r = e.newGame(g.save()); assert(JSON.stringify(r.view(-1)) === JSON.stringify(g.view(-1)), "a saved game loads differently"); r.free(); }
      g.act(i, 0);
    }
    assert(g.view(0).winner !== null, "no winner"); g.free();
  }
  const sc = { turn: 6, active: 0, players: [{ life: 12, battlefield: ["Mountain", "Mountain", "Mountain", "Hired Claw"], hand: ["Boltwave", "Stingerquill Voxmancer"] }, { life: 9, battlefield: ["Plains", "Plains", { name: "Ajani's Pridemate", counters: 2 }] }] };
  const g = e.newGame({ decks: ids.slice(0, 2), seed: 5, scenario: sc });
  console.log("analyze:", g.analyze({ sims: 300 }));
  // a surveil and a scry, for drawing them
  const j = e.newGame({ decks: ids.slice(0, 2), seed: 5, scenario: { players: [{ battlefield: [{ name: "Jace", loyalty: 2 }, "Mountain"] }, {}] } });
  j.act(j.view(0).decision.options.find(o => o.type === "activate").i); samples["mode:Surveil"] = j.view(0);
  fs.writeFileSync(path.join(out, "sample-decisions.json"), JSON.stringify(samples, null, 1));
  fs.writeFileSync(path.join(out, "sample-view.json"), JSON.stringify(samples.attackers, null, 1));
  console.log("samples:", Object.keys(samples).join(" | "));
  console.log(`bot, 40 simulations: ${(total / n).toFixed(0)} ms on average, ${slow.toFixed(0)} ms at most`);
})().catch(e => { console.error(e); process.exit(1); });
