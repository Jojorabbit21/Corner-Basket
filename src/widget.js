// Draws what the app sends ("render" event), then reports its size so the window fits the text.
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const { getCurrentWindow } = window.__TAURI__.window;

const box = document.getElementById("box");
let locked = true;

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
    <div class="dhead"><span class="back">‹ ${esc(d.back)}</span><span class="dstatus${d.live ? " live" : ""}">${esc(d.status)}</span></div>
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

function render({ items, detail, empty, settings: s }) {
  locked = s.widgetLocked;
  const b = document.body;
  b.className = [
    `f-${s.widgetFont}`, `bg-${s.widgetBackground}`,
    s.widgetLayout === "two" ? "two" : "one",
    s.widgetTone ? "tone" : "",
    locked ? "" : "unlocked",
    s.widgetClickThrough ? "" : "clickable",
  ].join(" ");
  b.style.setProperty("--size", `${s.widgetSize}px`);
  b.style.setProperty("--weight", s.widgetBold ? 700 : 500);
  b.style.setProperty("--color", s.widgetBackground === "light" && s.widgetColor.toLowerCase() === "#ffffff" ? "#1f1f1f" : s.widgetColor);
  b.style.setProperty("--opacity", s.widgetOpacity);

  box.innerHTML = detail ? detailView(detail, s) : items.length
    ? items.map((it) => {
        const badge = s.widgetBadge && it.badge ? `<span class="badge ${it.tone}">${esc(it.badge)}</span>` : "";
        const main = `<span class="main">${matchup(it, s)}</span>`;
        const sub = `<span class="sep">·</span><span class="sub">${esc(it.sub)}</span>`;
        const cls = `row pick${it.clutch ? " clutch" : ""}" data-id="${esc(it.id)}`;
        return s.widgetLayout === "two"
          ? `<div class="${cls}"><div class="head">${badge}${main}</div>${sub}</div>`
          : `<div class="${cls}">${badge}${main}${sub}</div>`;
      }).join("")
    : `<div class="row empty">${esc(empty)}</div>`;

  // measure right away: requestAnimationFrame does not fire while the window is hidden or covered
  const r = box.getBoundingClientRect();
  invoke("widget_size", { width: r.width, height: r.height });
}

// Unlocked: drag to move (once the mouse has moved a little, so a plain click still picks a game).
// Click a game to open its detail; click "‹" in the detail to go back.
let down = null;
box.addEventListener("mousedown", (e) => {
  if (e.button === 0) down = { x: e.screenX, y: e.screenY, dragged: false };
});
box.addEventListener("mousemove", (e) => {
  if (!down || locked || down.dragged || !(e.buttons & 1)) return;
  if (Math.hypot(e.screenX - down.x, e.screenY - down.y) > 4) {
    down.dragged = true;
    getCurrentWindow().startDragging();
  }
});
box.addEventListener("click", (e) => {
  const dragged = down?.dragged;
  down = null;
  if (dragged) return;
  if (e.target.closest(".detail")) {
    invoke("select_game", { id: null });
    return;
  }
  const row = e.target.closest(".pick");
  if (row) invoke("select_game", { id: row.dataset.id });
});

// ask for the first render only once the listener is in place
listen("render", (e) => render(e.payload)).then(() => invoke("widget_ready"));
