// Draws what the app sends ("render" event), then reports its size so the window fits the text.
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const { getCurrentWindow } = window.__TAURI__.window;

// #box is the widget; #pop holds the box score bubble, outside it so the widget never changes for it
const root = document.getElementById("root");
const box = document.getElementById("box");
const pop = document.getElementById("pop");
let pinned = false;

const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));

// "[logo] MIA 104 - 98 [logo] WSH": a logo before each abbreviation, or either one alone
function matchup(it, s) {
  const dark = s.widgetBackground !== "light";
  const team = (t) => {
    const src = dark ? t.logoDark || t.logo : t.logo;
    const mode = s.widgetTeams; // both | name | logo
    const logo = mode !== "name" && src ? `<img class="logo" src="${esc(src)}" alt="${esc(t.abbr)}" title="${esc(t.abbr)}">` : "";
    const name = mode !== "logo" || !logo ? esc(t.abbr) : "";
    return `<span class="team">${logo}${name}</span>`;
  };
  // the score of a team that just scored lights up for a moment
  const score = (t) => `<span class="score${t.fresh ? " fresh" : ""}">${t.score}</span>`;
  const [a, b] = it.sides;
  if (!a || !b) return esc(it.main);
  return a.score == null
    ? `${team(a)} <span class="joiner">${esc(it.joiner)}</span> ${team(b)}`
    : `${team(a)} ${score(a)} <span class="joiner">-</span> ${score(b)} ${team(b)}`;
}

// ---------- minimize ----------
// "✕" shrinks the widget to a basketball; clicking the ball brings the widget back.
const MIN_TEXT = { ko: { min: "농구공으로 최소화", open: "위젯 펼치기" }, en: { min: "Minimize to a basketball", open: "Open the widget" } };
const minText = (s) => MIN_TEXT[s.lang] || MIN_TEXT.en;
const minButton = (s) => (s.widgetClickThrough ? "" : `<button type="button" class="wmin" title="${minText(s).min}" aria-label="${minText(s).min}">✕</button>`);
const ballView = (s) => `<button type="button" class="wball" title="${minText(s).open}" aria-label="${minText(s).open}">
  <svg viewBox="0 0 48 48" aria-hidden="true">
    <defs>
      <radialGradient id="wbFill" cx="36%" cy="30%" r="75%"><stop offset="0" stop-color="#ffab5c"/><stop offset=".55" stop-color="#ee7a22"/><stop offset="1" stop-color="#b94f0d"/></radialGradient>
      <clipPath id="wbClip"><circle cx="24" cy="24" r="21"/></clipPath>
    </defs>
    <circle cx="24" cy="24" r="21" fill="url(#wbFill)"/>
    <g clip-path="url(#wbClip)" fill="none" stroke="#3a1d0b" stroke-width="2">
      <path d="M24 2v44M2 24h44"/><circle cx="1" cy="24" r="15.5"/><circle cx="47" cy="24" r="15.5"/>
    </g>
    <circle cx="24" cy="24" r="21" fill="none" stroke="#3a1d0b" stroke-width="2"/>
  </svg></button>`;

// one team's logo for the current backdrop
const logoOf = (t, s) => (s.widgetBackground !== "light" ? t.logoDark || t.logo : t.logo);

// "+3" floating up from a team's total when it has just scored (plays once per render)
const chip = (gain) => (gain > 0 ? `<span class="chip">+${gain}</span>` : "");

// the picked game: header, then points per quarter
function detailView(d, s) {
  const cell = (v, i) => `<td class="${i === d.current ? "cur" : ""}">${v == null ? "–" : v}</td>`;
  const head = d.columns.map((c, i) => `<th class="${i === d.current ? "cur" : ""}">${esc(c)}</th>`).join("");
  const row = (t) => {
    const src = logoOf(t, s);
    const logo = s.widgetTeams !== "name" && src ? `<img class="logo" src="${esc(src)}" alt="">` : "";
    const rec = t.record ? `<span class="rec">${esc(t.record)}</span>` : "";
    return `<tr class="${t.winner ? "win" : ""}"><td class="tm"><div class="tmw"><span class="team">${logo}${esc(t.abbr)}</span>${rec}</div></td>`
      + t.periods.map(cell).join("")
      + `<td class="tot">${t.total == null ? "–" : t.total}${chip(t.gain)}</td></tr>`;
  };
  return `<div class="detail${d.clutch ? " clutch" : ""}">
    <div class="dhead"><span class="back">‹ ${esc(d.back)}</span>
      <span class="dright">${d.started && !s.widgetClickThrough ? `<span class="boxbtn${bs.open ? " on" : ""}" data-id="${esc(d.id)}">${esc(d.boxLabel)}</span>` : ""}<span class="dstatus${d.live ? " live" : ""}">${esc(d.status)}</span>${minButton(s)}</span></div>
    <table class="ls"><tr><th></th>${head}<th class="tot">${esc(d.total)}</th></tr>${d.teams.map(row).join("")}</table>
    ${playView(d.play, s)}
  </div>`;
}

// the latest play-by-play line: "[logo] Tyrese Maxey makes 26-foot three point jumper  +3"
function playView(p, s) {
  if (!p) return "";
  const src = logoOf(p, s);
  const logo = src ? `<img class="logo" src="${esc(src)}" alt="">` : "";
  const pts = p.points > 0 ? `<span class="pts">+${p.points}</span>` : "";
  return `<div class="play">${logo}<span class="ptext">${esc(p.text)}</span>${pts}</div>`;
}

// ---------- hoop ----------
// The open game's hoop sits left of its detail, as tall as the detail. It is kept across re-renders
// (only the detail next to it is redrawn), so a shot in flight is never cut short.
const HOOP_SCENE = 200; // hoop.css lays the hoop out in a 200×200 scene
const hoopBox = document.createElement("div");
hoopBox.className = "hoopbox";
const hoopStage = document.createElement("div");
hoopBox.appendChild(hoopStage);
const hoop = createHoop(hoopStage);
// text only: the words float over the middle of the detail instead, at full size
const wordsBox = document.createElement("div");
wordsBox.className = "hoopwords";
const wordsStage = document.createElement("div");
wordsBox.appendChild(wordsStage);
const words = createHoopWords(wordsStage);
let fx = hoop; // whichever shows the shots now
const detailHost = document.createElement("div");
detailHost.className = "dhost";

// what the hoop last saw of the open game, to shoot only for what changed since
const hs = { id: null, totals: [], play: null };

// A team's total going up shoots the points (split into shots of at most three); a play-by-play
// line that is a miss shoots a miss. Opening a game only takes note of where it stands.
function hoopFeed(d, s) {
  const totals = d.teams.map((t) => t.total);
  const play = d.play?.text ?? null;
  if (d.id !== hs.id) {
    Object.assign(hs, { id: d.id, totals, play });
    return;
  }
  d.teams.forEach((t, i) => {
    const prev = hs.totals[i];
    let gain = t.total != null && prev != null ? t.total - prev : 0;
    if (gain <= 0 || gain > 6) return; // nothing new, or a jump after the app slept: not worth replaying
    while (gain > 0) {
      const p = gain === 4 ? 2 : Math.min(3, gain);
      fx.shoot({ points: p, logo: logoOf(t, s) });
      gain -= p;
    }
  });
  if (play && play !== hs.play && /\bmiss(es|ed)?\b/i.test(play)) {
    fx.shoot({ miss: true, logo: d.play.logo || d.play.logoDark ? logoOf(d.play, s) : undefined });
  }
  Object.assign(hs, { totals, play });
}

// ---------- box score bubble ----------
// Opens over the detail's "Box score" button; one team at a time (tab group), scrolls inside.
// It lives in this page only: kept across re-renders, refreshed every 20 s while the game is on.

const BOX_COLS = ["MIN", "PTS", "REB", "AST", "FG", "3PT", "+/-"];
const BOX_TEXT = {
  ko: { player: "선수", totals: "합계", loading: "불러오는 중…", error: "불러오지 못했습니다" },
  en: { player: "Player", totals: "Totals", loading: "Loading…", error: "Couldn't load" },
};
const bs = { open: false, id: null, tab: 0, data: null, error: false, timer: null, scroll: 0 };
let last = null; // the latest render payload, to redraw when the bubble changes

function boxOpen(id) {
  Object.assign(bs, { open: true, id, tab: 0, data: null, error: false, scroll: 0 });
  boxLoad();
}
function boxClose() {
  clearTimeout(bs.timer);
  Object.assign(bs, { open: false, id: null, data: null });
}
async function boxLoad() {
  const id = bs.id;
  clearTimeout(bs.timer);
  try {
    const d = await invoke("get_boxscore", { id });
    if (!bs.open || bs.id !== id) return;
    bs.data = d;
    bs.error = false;
  } catch {
    if (bs.id === id && !bs.data) bs.error = true;
  }
  if (!bs.open || bs.id !== id) return;
  if (last) render(last);
  if (bs.data?.state === "in") bs.timer = setTimeout(boxLoad, 20000);
}

function bubbleView(s, below) {
  const L = BOX_TEXT[s.lang] || BOX_TEXT.en;
  const d = bs.data;
  let body;
  if (!d) body = `<p class="bmsg">${esc(bs.error ? L.error : L.loading)}</p>`;
  else {
    // both teams' tables sit in the same spot, the other one hidden: the bubble keeps one size,
    // so switching teams never resizes it (or the window)
    const table = (t, i) => {
      const idx = BOX_COLS.map((c) => t.labels.indexOf(c));
      const cells = (stats) => idx.map((k) => `<td>${k < 0 ? "" : esc(stats[k] ?? "")}</td>`).join("");
      const played = t.players.filter((p) => !p.dnp && p.stats.length);
      return `<div class="bscroll${i === bs.tab ? " on" : ""}" data-i="${i}"><table class="bt">
        <thead><tr><th>${esc(L.player)}</th>${BOX_COLS.map((c) => `<th>${c}</th>`).join("")}</tr></thead>
        <tbody>${played.map((p) => `<tr><td>${esc(p.shortName || p.name)}</td>${cells(p.stats)}</tr>`).join("")}</tbody>
        ${t.totals.length ? `<tfoot><tr><td>${esc(L.totals)}</td>${cells(t.totals)}</tr></tfoot>` : ""}
      </table></div>`;
    };
    body = `<div class="bstack">${d.teams.map(table).join("")}</div>`;
  }
  const tabs = (d?.teams ?? []).map((t, i) => `<button type="button" class="btab${i === bs.tab ? " on" : ""}" data-i="${i}">${esc(t.abbr)} ${esc(t.score)}</button>`).join("");
  const close = `<button type="button" class="bclose" aria-label="close">✕</button>`;
  return `<div class="bubble${below ? " below" : ""}"><div class="bhead">${tabs ? `<div class="btabs">${tabs}</div>` : "<span></span>"}${close}</div>${body}</div>`;
}

function render(payload) {
  last = payload;
  const { items, empty, settings: s } = payload;
  const mini = s.widgetMinimized;
  const detail = mini ? null : payload.detail;
  // the bubble belongs to the open detail; leaving it (or click-through) closes it
  if (bs.open && (!detail || detail.id !== bs.id || s.widgetClickThrough)) boxClose();
  const sc = pop.querySelector(".bscroll.on");
  if (sc) bs.scroll = sc.scrollTop;
  pinned = s.widgetPinned;
  const b = document.body;
  b.className = [
    `f-${s.widgetFont}`, `bg-${s.widgetBackground}`,
    s.widgetLayout === "two" ? "two" : "one",
    s.widgetTone ? "tone" : "",
    pinned ? "" : "movable",
    mini ? "mini" : "",
    s.widgetClickThrough ? "" : "clickable",
  ].join(" ");
  b.style.setProperty("--size", `${s.widgetSize}px`);
  b.style.setProperty("--weight", s.widgetBold ? 700 : 500);
  b.style.setProperty("--color", s.widgetBackground === "light" && s.widgetColor.toLowerCase() === "#ffffff" ? "#1f1f1f" : s.widgetColor);
  b.style.setProperty("--opacity", s.widgetOpacity);

  // the bubble opens toward the middle of the screen: above the widget at the bottom, below it at the top;
  // it lines up with the widget's outer edge
  const pos = s.widgetPosition || "";
  const custom = pos === "custom";
  const corner = custom ? s.widgetAnchor : pos;
  const below = corner ? corner.startsWith("top") : s.widgetY < screen.height / 2;
  const left = corner ? corner.endsWith("left") : s.widgetX < screen.width / 2;
  root.className = `${below ? "below" : ""} ${left ? "left" : ""}`;
  pop.innerHTML = detail && bs.open ? bubbleView(s, below) : "";
  if (detail) {
    // the hoop beside the detail, the words over it, or neither; only the detail is redrawn
    const mode = s.widgetHoop || "hoop";
    const parts = mode === "hoop" ? [hoopBox, detailHost] : mode === "text" ? [detailHost, wordsBox] : [detailHost];
    if (parts.some((p, i) => box.children[i] !== p) || box.children.length !== parts.length) box.replaceChildren(...parts);
    box.classList.toggle("withhoop", mode === "hoop");
    box.classList.toggle("withwords", mode === "text");
    fx = mode === "text" ? words : hoop;
    detailHost.innerHTML = detailView(detail, s);
    if (mode === "hoop") {
      // the hoop is as tall as the detail, and square
      const h = detailHost.getBoundingClientRect().height;
      hoopBox.style.width = hoopBox.style.height = `${h}px`;
      hoopStage.style.transform = `scale(${h / HOOP_SCENE})`;
    } else if (mode === "text") {
      // full size at the default text size, growing with it
      wordsStage.style.transform = `scale(${(s.widgetSize / 14).toFixed(3)})`;
    }
    if (mode !== "off") hoopFeed(detail, s);
    else hs.id = null;
  } else {
    hs.id = null;
    box.classList.remove("withhoop", "withwords");
  }
  if (mini) box.innerHTML = ballView(s);
  else if (!detail) box.innerHTML = `<div class="list">${items.length
    ? items.map((it) => {
        const badge = s.widgetBadge && it.badge ? `<span class="badge ${it.tone}">${esc(it.badge)}</span>` : "";
        const main = `<span class="main">${matchup(it, s)}</span>`;
        const sub = `<span class="sep">·</span><span class="sub">${esc(it.sub)}</span>`;
        const cls = `row pick${it.clutch ? " clutch" : ""}" data-id="${esc(it.id)}`;
        return s.widgetLayout === "two"
          ? `<div class="${cls}"><div class="head">${badge}${main}</div>${sub}</div>`
          : `<div class="${cls}">${badge}${main}${sub}</div>`;
      }).join("")
    : `<div class="row empty">${esc(empty)}</div>`}</div>${minButton(s)}`;

  const sc2 = pop.querySelector(".bscroll.on");
  if (sc2) sc2.scrollTop = bs.scroll;
  // point the bubble's tail at the button
  const bub = pop.querySelector(".bubble"), btn = box.querySelector(".boxbtn");
  if (bub && btn) {
    const br = bub.getBoundingClientRect(), tr = btn.getBoundingClientRect();
    bub.style.setProperty("--tail", `${Math.max(8, tr.left + tr.width / 2 - br.left)}px`);
  }

  // measure right away: requestAnimationFrame does not fire while the window is hidden or covered
  // the whole window, and where the widget sits in it (Rust keeps the widget in place)
  const r = root.getBoundingClientRect();
  const w = box.getBoundingClientRect();
  invoke("widget_size", { width: r.width, height: r.height, boxX: w.left - r.left, boxY: w.top - r.top, boxW: w.width, boxH: w.height });
}

// Drag to move, unless pinned (once the mouse has moved a little, so a plain click still picks a game).
// Click a game to open its detail; click "‹" in the detail to go back.
let down = null;
box.addEventListener("mousedown", (e) => {
  if (e.target.closest(".bubble")) return; // scrolling the box score, not dragging the widget
  if (e.button === 0) down = { x: e.screenX, y: e.screenY, dragged: false };
});
box.addEventListener("mousemove", (e) => {
  if (!down || pinned || down.dragged || !(e.buttons & 1)) return;
  if (Math.hypot(e.screenX - down.x, e.screenY - down.y) > 4) {
    down.dragged = true;
    invoke("drag_started");
    getCurrentWindow().startDragging();
  }
});
root.addEventListener("click", (e) => {
  const dragged = down?.dragged;
  down = null;
  if (dragged) return;
  const min = e.target.closest(".wmin");
  if (min || e.target.closest(".wball")) {
    invoke("minimize_widget", { minimized: !!min });
    return;
  }
  const boxBtn = e.target.closest(".boxbtn");
  if (boxBtn) {
    if (bs.open) boxClose();
    else boxOpen(boxBtn.dataset.id);
    if (last) render(last);
    return;
  }
  // inside the bubble: switch teams; anything else there does nothing
  if (e.target.closest(".bclose")) {
    boxClose();
    if (last) render(last);
    return;
  }
  if (e.target.closest(".bubble")) {
    const tab = e.target.closest(".btab");
    if (tab) {
      // just swap which table shows: no re-render, no resize
      bs.tab = Number(tab.dataset.i);
      bs.scroll = 0;
      pop.querySelectorAll(".btab").forEach((b) => b.classList.toggle("on", Number(b.dataset.i) === bs.tab));
      pop.querySelectorAll(".bscroll").forEach((t) => {
        t.classList.toggle("on", Number(t.dataset.i) === bs.tab);
        t.scrollTop = 0;
      });
    }
    return;
  }
  if (e.target.closest(".detail")) {
    invoke("select_game", { id: null });
    return;
  }
  const row = e.target.closest(".pick");
  if (row) invoke("select_game", { id: row.dataset.id });
});

// ask for the first render only once the listener is in place
listen("render", (e) => render(e.payload)).then(() => invoke("widget_ready"));
