// Magic rules engine and bot. Built from Rust by build.sh; do not edit by hand.
(function (root) {
  const B64 = "@@WASM@@";
  const bytes = () => typeof Buffer !== "undefined" ? Buffer.from(B64, "base64") : Uint8Array.from(atob(B64), c => c.charCodeAt(0));
  let engine;
  async function load() {
    if (engine) return engine;
    const { instance } = await WebAssembly.instantiate(bytes(), {});
    const x = instance.exports, enc = new TextEncoder(), dec = new TextDecoder();
    const call = cmd => {
      const b = enc.encode(JSON.stringify(cmd)), p = x.mtg_alloc(b.length);
      new Uint8Array(x.memory.buffer, p, b.length).set(b);
      const n = x.mtg_call(p, b.length);
      const r = JSON.parse(dec.decode(new Uint8Array(x.memory.buffer, x.mtg_out(), n)));
      if ("error" in r) throw new Error(r.error);
      return r.ok;
    };
    const LEVELS = { easy: 0, normal: 40, hard: 200 };
    const sims = (o, d) => o && o.sims !== undefined ? o.sims : o && o.level ? LEVELS[o.level] : d;
    const newGame = o => {
      const game = call({ seed: Math.floor(Math.random() * 2 ** 48), ...o, op: "new" });
      const op = (op, more) => call({ op, game, ...more });
      return {
        view: seat => op("view", { seat }),
        act: (i, seat = -1) => op("act", { i, seat }),
        events: (seat = -1) => op("events", { seat }),
        bot: o => op("bot", { sims: sims(o, 40) }),
        analyze: o => op("analyze", { sims: sims(o, 200) }),
        why: (card, seat) => op("why", { card, seat }),
        undo: () => op("undo"),
        snapshot: () => op("snapshot"),
        restore: token => op("restore", { token }),
        save: () => op("save"),
        fullControl: (seat, on) => op("control", { seat, on }),
        setStops: (seat, { own, other }) => op("stops", { seat, own, other }),
        free: () => op("free"),
      };
    };
    return engine = { version: "1", decks: () => call({ op: "decks" }), cards: () => call({ op: "cards" }), newGame };
  }
  root.MtgEngine = { load };
  if (typeof module !== "undefined") module.exports = root.MtgEngine;
})(typeof globalThis !== "undefined" ? globalThis : window);
