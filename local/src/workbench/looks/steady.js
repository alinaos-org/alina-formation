// Runs in the page before its own scripts, so two pictures of the same page
// do not differ by the time of day or by chance.
(() => {
  const begun = performance.now();
  const Real = Date;
  const now = () => 1767268800000 + Math.floor(performance.now() - begun);
  class Fixed extends Real {
    constructor(...args) {
      if (args.length) super(...args);
      else super(now());
    }
    static now() {
      return now();
    }
  }
  globalThis.Date = new Proxy(Fixed, { apply: () => new Fixed().toString() });
  let seed = 0x2f6e2b1;
  Math.random = () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
})();
