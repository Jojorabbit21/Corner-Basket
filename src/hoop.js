// A small hoop: each make sends a ball through the net, with a word and the points; a miss clangs off the rim.
// createHoop(el) draws it into `el` (styled by hoop.css) and returns { shoot }:
//   shoot({ points: 1 | 2 | 3, logo? })  a make (free throw, bank shot, swish)
//   shoot({ miss: true, logo? })         a miss
// Shots in a row queue up (at most three waiting).
// createHoopWords(el) is the same without the hoop: just the words, one after another.

const HOOP_SVG = `
<svg viewBox="0 0 200 200" aria-hidden="true">
  <defs>
    <radialGradient id="hpBallFill" cx="38%" cy="32%" r="70%">
      <stop offset="0" stop-color="#ffb36b"/>
      <stop offset=".55" stop-color="#ec7a24"/>
      <stop offset="1" stop-color="#b9500f"/>
    </radialGradient>
    <linearGradient id="hpGlass" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stop-color="#ffffff" stop-opacity=".92"/>
      <stop offset="1" stop-color="#dfe6ee" stop-opacity=".88"/>
    </linearGradient>
  </defs>

  <!-- backboard -->
  <g class="hp-board">
    <rect x="52" y="34" width="96" height="64" rx="4" fill="url(#hpGlass)" stroke="#59606b" stroke-width="2.5"/>
    <rect x="84" y="66" width="32" height="24" fill="none" stroke="#e2492f" stroke-width="2.5"/>
    <rect x="95" y="98" width="10" height="9" fill="#59606b"/>
  </g>

  <!-- back half of the rim, behind the ball -->
  <path class="hp-rimBack" d="M74 110 A26 6 0 0 1 126 110" fill="none" stroke="#c94b14" stroke-width="3.2" stroke-linecap="round"/>

  <!-- the ball -->
  <g class="hp-ball" opacity="0">
    <circle r="11" fill="url(#hpBallFill)"/>
    <g class="hp-seams" fill="none" stroke="#3a1a06" stroke-width="1.1" stroke-linecap="round">
      <path d="M0 -11 V11"/>
      <path d="M-11 0 H11"/>
      <path d="M-7.6 -8 Q-2.5 0 -7.6 8"/>
      <path d="M7.6 -8 Q2.5 0 7.6 8"/>
    </g>
  </g>

  <!-- net and the front half of the rim, over the ball -->
  <path class="hp-net" fill="none" stroke="#f4f6f8" stroke-width="1.1" stroke-linejoin="round" opacity=".92"/>
  <path class="hp-rimFront" d="M74 110 A26 6 0 0 0 126 110" fill="none" stroke="#f05a1a" stroke-width="3.4" stroke-linecap="round"/>
</svg>`;

// ---------- path helpers ----------
const quad = (p0, p1, p2, t) => {
  const u = 1 - t;
  return [u * u * p0[0] + 2 * u * t * p1[0] + t * t * p2[0], u * u * p0[1] + 2 * u * t * p1[1] + t * t * p2[1]];
};
const lerp = (a, b, t) => a + (b - a) * t;

// a flight along a curve, growing smaller as the ball moves away from the viewer
const fly = (d, p0, p1, p2, s0 = 1, s1 = 1, hit) => ({ d, hit, at: (t) => [...quad(p0, p1, p2, t), lerp(s0, s1, t)] });

// through the net, then falling away and fading out (there is no floor)
const drop = (x) => [
  { d: 330, at: (t) => [x + 1 * t, lerp(99, 150, 0.3 * t + 0.7 * t * t), 1] },
  { d: 380, at: (t) => [x + 1 + 2 * t, lerp(150, 205, 0.35 * t + 0.65 * t * t), 1], fade: true },
];

// ---------- the three shots ----------
const HOOP_SHOTS = {
  // free throw: a soft arc that kisses the rim twice before it drops
  1: () => ({
    spin: -0.35,
    segs: [
      fly(1100, [-25, 230], [62, -80], [105, 99], 1.4, 1),
      fly(170, [105, 99], [111, 86], [96, 97], 1, 1, "rim"),
      fly(150, [96, 97], [99, 91], [100, 99], 1, 1, "rim"),
      ...drop(100),
    ],
  }),
  // bank shot: off the glass, into the rim
  2: () => ({
    spin: 0.45,
    segs: [
      fly(780, [235, 205], [205, -40], [121, 64], 1.35, 1.05, "board"),
      fly(230, [121, 64], [114, 66], [101, 99], 1.05, 1),
      ...drop(101),
    ],
  }),
  // three: a high arc, nothing but net
  3: () => ({
    spin: -0.6,
    segs: [fly(1000, [-30, 215], [40, -135], [100, 99], 1.4, 1), ...drop(100)],
  }),
};

// a miss: the ball clangs off the far side of the rim and flies off the other way, fading out.
// `fromLeft` picks which side it is shot from.
function missShot(fromLeft) {
  const m = fromLeft ? 1 : -1, x = (v) => 100 + m * (v - 100);
  return {
    miss: true,
    spin: -0.5 * m,
    segs: [
      fly(950, [x(-30), 215], [x(45), -120], [x(121), 97], 1.4, 1),
      { ...fly(620, [x(121), 97], [x(165), 40], [x(225), 125], 1, 0.92), hit: "rim", fade: true },
    ],
  };
}

// ---------- net ----------
// strands hang from the front of the rim; `s` stretches them (ball inside), `sway` swings them sideways
function netPath(s, sway) {
  const N = 9, rows = [0.34, 0.68];
  const L = 38 + 15 * s;
  const strands = [];
  for (let i = 0; i < N; i++) {
    const th = Math.PI - (Math.PI * i) / (N - 1);
    const c = Math.cos(th), sn = Math.sin(th);
    const top = [100 + 26 * c, 110 + 5.5 * sn];
    const mid = [100 + (21 + 8 * s) * c + sway * 0.6, 110 + L * 0.52];
    const bot = [100 + (13 + 3 * s) * c + sway, 110 + L + 2.5 * sn];
    strands.push([top, mid, bot]);
  }
  let d = "";
  for (const [a, b, c] of strands) d += `M${a[0].toFixed(1)} ${a[1].toFixed(1)}Q${b[0].toFixed(1)} ${b[1].toFixed(1)} ${c[0].toFixed(1)} ${c[1].toFixed(1)}`;
  // diamond mesh: zigzag between neighbouring strands
  const on = (k, f) => quad(...strands[k], f);
  for (const f of rows) {
    let p = on(0, f);
    d += `M${p[0].toFixed(1)} ${p[1].toFixed(1)}`;
    for (let i = 1; i < N; i++) {
      p = on(i, i % 2 ? f + 0.16 : f);
      d += `L${p[0].toFixed(1)} ${p[1].toFixed(1)}`;
    }
  }
  // bottom ring
  let p = on(0, 1);
  d += `M${p[0].toFixed(1)} ${p[1].toFixed(1)}`;
  for (let i = 1; i < N; i++) { p = on(i, 1); d += `L${p[0].toFixed(1)} ${p[1].toFixed(1)}`; }
  return d;
}

// the word that pops up on every make, picked at random
const HOOP_WORDS = {
  "swish-script": "Swish",
  "swish-comic": "SWISH!",
  money: "MONEY",
  cash: "CASH",
};

// a word or BRICK that plays its CSS animation in `el`, then removes itself
function hoopLabel(el, html, cls) {
  const l = document.createElement("div");
  l.className = cls;
  l.innerHTML = html;
  el.appendChild(l);
  // only its own animation ends it (the chip inside has one too, which bubbles up)
  l.addEventListener("animationend", (e) => e.target === l && l.remove());
  return l;
}

// a team's logo; the URL comes from outside the app, so it is escaped like any other text
const hoopLogo = (src) => `<img src="${String(src).replace(/[&<>"]/g, (c) => `&#${c.charCodeAt(0)};`)}" alt="">`;

// the word for a make, picked at random, with the points chip pinned to its bottom right
function hoopWord(el, ev) {
  const kinds = Object.keys(HOOP_WORDS);
  const kind = kinds[Math.floor(Math.random() * kinds.length)];
  const text = HOOP_WORDS[kind];
  const logo = ev.logo ? hoopLogo(ev.logo) : "";
  hoopLabel(el, `<span class="hp-wt hp-w-${kind}" data-text="${text}">${text}</span><span class="hp-chip">${logo}+${Number(ev.points)}</span>`, "hp-word");
}

// BRICK, with the logo of the team that missed pinned to its bottom right
function hoopBrick(el, ev) {
  const logo = ev.logo ? `<span class="hp-blogo">${hoopLogo(ev.logo)}</span>` : "";
  hoopLabel(el, `BRICK${logo}`, "hp-brick").dataset.text = "BRICK"; // the 3D extrusion draws data-text
}

// Words only, no hoop: each shot shows its word (or BRICK) straight away, one after another.
function createHoopWords(el) {
  el.classList.add("hoop", "hoop-text");
  const queue = [];
  let busy = false;
  function next() {
    const ev = queue.shift();
    if (!ev) { busy = false; return; }
    busy = true;
    if (ev.miss) hoopBrick(el, ev);
    else hoopWord(el, ev);
    setTimeout(next, 1400);
  }
  return {
    shoot(ev) {
      if (queue.length < 3) queue.push(ev);
      if (!busy) next();
    },
  };
}

function createHoop(el) {
  el.classList.add("hoop");
  el.innerHTML = HOOP_SVG;
  const $ = (c) => el.querySelector(`.hp-${c}`);
  const ball = $("ball"), seams = $("seams"), net = $("net"), board = $("board");
  const rimParts = [$("rimBack"), $("rimFront")];

  const netState = { s: 0, v: 0, sway: 0, sv: 0 };
  const shakes = { rim: -1e9, board: -1e9 }; // time of the last hit
  let shot = null; // { spin, segs, start }
  const queue = [];
  let lastFrame = 0, running = false;

  // the loop runs only while something moves
  function wake() {
    if (running) return;
    running = true;
    lastFrame = performance.now();
    requestAnimationFrame(frame);
  }

  function frame(now) {
    const dt = Math.min(40, now - lastFrame) / 1000;
    lastFrame = now;

    let bx = -100, inNet = false;
    if (shot) {
      let t = now - shot.start, i = 0;
      while (i < shot.segs.length && t > shot.segs[i].d) { t -= shot.segs[i].d; i++; }
      if (i >= shot.segs.length) {
        ball.setAttribute("opacity", "0");
        shot = null;
        if (queue.length) setTimeout(() => start(queue.shift()), 150);
      } else {
        const seg = shot.segs[i];
        const k = t / seg.d;
        if (seg.hit && !seg.fired && i > 0) { shakes[seg.hit] = now; seg.fired = true; }
        // the hit marked on a flight happens where it ends
        const prev = shot.segs[i - 1];
        if (prev?.hit && !prev.fired) { shakes[prev.hit] = now; prev.fired = true; }
        const [x, y, sc] = seg.at(k);
        const op = seg.fade ? 1 - k : Math.min(1, (now - shot.start) / 120);
        ball.setAttribute("transform", `translate(${x.toFixed(1)} ${y.toFixed(1)}) scale(${sc.toFixed(3)})`);
        seams.setAttribute("transform", `rotate(${((now - shot.start) * shot.spin) % 360})`);
        ball.setAttribute("opacity", op.toFixed(2));
        bx = x;
        inNet = Math.abs(x - 100) < 22 && y > 104 && y < 160;
      }
    }

    // springy net: pulled long while the ball is inside, then it wobbles back
    const n = netState;
    n.v += (110 * ((inNet ? 1 : 0) - n.s) - 9 * n.v) * dt;
    n.s += n.v * dt;
    const swayTarget = inNet ? (bx - 100) * 0.4 : 0;
    n.sv += (60 * (swayTarget - n.sway) - 5 * n.sv) * dt;
    n.sway += n.sv * dt;
    net.setAttribute("d", netPath(Math.max(-0.15, n.s), n.sway));

    // rim and backboard shudder when hit
    const shake = (t0, amp) => {
      const e = (now - t0) / 1000;
      return e < 0.5 ? amp * Math.exp(-e * 9) * Math.sin(e * 70) : 0;
    };
    const r = shake(shakes.rim, 1.6), b = shake(shakes.board, 1.2);
    for (const p of rimParts) p.setAttribute("transform", `translate(0 ${(r + b * 0.5).toFixed(2)})`);
    board.setAttribute("transform", `translate(${b.toFixed(2)} 0)`);

    const still = !shot && !queue.length && Math.abs(n.s) + Math.abs(n.v) + Math.abs(n.sway) + Math.abs(n.sv) < 0.002
      && now - shakes.rim > 500 && now - shakes.board > 500;
    if (still) running = false;
    else requestAnimationFrame(frame);
  }

  function start(ev) {
    wake();
    if (ev.miss) {
      shot = { ...missShot(ev.fromLeft ?? Math.random() < 0.5), start: performance.now() };
      // "BRICK" rises as the ball clangs off the rim
      setTimeout(() => hoopBrick(el, ev), shot.segs[0].d);
      return;
    }
    const make = HOOP_SHOTS[ev.points] || HOOP_SHOTS[2];
    shot = { ...make(), start: performance.now() };
    // the word shows as the ball drops through
    const toNet = shot.segs.findIndex((s) => s.fade) - 1; // index of the first drop segment
    const delay = shot.segs.slice(0, Math.max(0, toNet)).reduce((a, s) => a + s.d, 0);
    setTimeout(() => hoopWord(el, ev), delay + 120);
  }

  function shoot(ev) {
    if (shot) { if (queue.length < 3) queue.push(ev); return; }
    start(ev);
  }

  net.setAttribute("d", netPath(0, 0));
  return { shoot };
}
