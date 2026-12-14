// Settings window: every change is saved and applied at once, so the widget previews it live.
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const TEAMS = {
  ATL: "Atlanta Hawks", BOS: "Boston Celtics", BKN: "Brooklyn Nets", CHA: "Charlotte Hornets", CHI: "Chicago Bulls",
  CLE: "Cleveland Cavaliers", DAL: "Dallas Mavericks", DEN: "Denver Nuggets", DET: "Detroit Pistons", GS: "Golden State Warriors",
  HOU: "Houston Rockets", IND: "Indiana Pacers", LAC: "LA Clippers", LAL: "Los Angeles Lakers", MEM: "Memphis Grizzlies",
  MIA: "Miami Heat", MIL: "Milwaukee Bucks", MIN: "Minnesota Timberwolves", NO: "New Orleans Pelicans", NY: "New York Knicks",
  OKC: "Oklahoma City Thunder", ORL: "Orlando Magic", PHI: "Philadelphia 76ers", PHX: "Phoenix Suns", POR: "Portland Trail Blazers",
  SAC: "Sacramento Kings", SA: "San Antonio Spurs", TOR: "Toronto Raptors", UTAH: "Utah Jazz", WSH: "Washington Wizards",
};

const I18N = {
  ko: {
    tagline: "메뉴 막대와 바탕화면 구석에 띄우는 NBA 실시간 점수",
    general: "일반", lang: "언어", favorite: "응원 팀", none: "없음", refresh: "경기 중 새로고침 간격", autostart: "로그인할 때 실행",
    tray: "메뉴 막대", trayText: "아이콘 옆에 점수 표시", trayFormat: "표시 형식",
    widget: "바탕화면 위젯", widgetOn: "위젯 보이기", scope: "보여줄 경기",
    scopeAuto: "응원 팀 경기, 없으면 진행 중인 경기", scopeFav: "응원 팀 경기만", scopeLive: "진행 중인 모든 경기", scopeAll: "오늘의 모든 경기",
    max: "최대 경기 수", layout: "배치", layoutOne: "한 줄", layoutTwo: "두 줄 (점수 / 시간)",
    position: "위치", positionHint: "위젯을 끌어서 원하는 곳에 둘 수도 있습니다.", positionHintPinned: "위치 고정을 끄면 위젯을 끌어서 원하는 곳에 둘 수 있습니다.", margin: "화면 가장자리 여백",
    locked: "위치 고정", clickThrough: "클릭 통과 (경기 선택은 메뉴 막대에서만)", hideIdle: "경기가 없으면 숨기기",
    look: "모양", font: "글꼴", fontSystem: "시스템", fontRounded: "둥근", fontMono: "고정폭", size: "글자 크기", bold: "굵게",
    color: "글자 색", background: "배경", bgNone: "없음", bgShadow: "그림자", bgDark: "어두운 판", bgLight: "밝은 판",
    opacity: "불투명도", teams: "팀 표시", trayFlash: "득점 강조 (방금 득점한 팀 점수에 초록 배지)", teamsBoth: "로고 + 이름", teamsName: "이름만", teamsLogo: "로고만", trayTeamsHint: "로고는 메뉴 막대 아이콘 자리와 메뉴의 경기 목록에 표시됩니다.", badge: "응원 팀 점수 차 배지 (+6, W)", tone: "배지 색 (리드 초록, 열세 빨강)",
    alerts: "알림", nStart: "경기 시작", nClutch: "접전 (4쿼터·연장 2분 이내, 5점 차 이내)", nFinal: "경기 종료", nLead: "역전", nRun: "연속 득점 (8-0 이상)", flash: "득점 강조 (방금 득점한 팀 점수 반짝)", hoop: "상세 화면 슛 연출", hoopFull: "골대", hoopText: "텍스트만", hoopOff: "끄기", nAll: "응원 팀 말고 모든 경기 알림",
    refreshNow: "지금 새로고침", updated: "업데이트", games: "경기", live: "진행", offline: "연결 안 됨",
    legal: "비공식 앱이며 ESPN, NBA 및 각 구단과 관련이 없습니다. 데이터는 ESPN 공개 API에서 가져옵니다.",
  },
  en: {
    tagline: "Live NBA scores in the menu bar and a corner of your desktop",
    general: "General", lang: "Language", favorite: "Favorite team", none: "None", refresh: "Refresh during games", autostart: "Open at login",
    tray: "Menu bar", trayText: "Score next to the icon", trayFormat: "Format",
    widget: "Desktop widget", widgetOn: "Show widget", scope: "Games to show",
    scopeAuto: "Favorite team, else live games", scopeFav: "Favorite team only", scopeLive: "All live games", scopeAll: "All games today",
    max: "Max games", layout: "Layout", layoutOne: "One line", layoutTwo: "Two lines (score / clock)",
    position: "Position", positionHint: "You can also drag the widget anywhere.", positionHintPinned: "Turn off Lock position to drag the widget anywhere.", margin: "Distance from the screen edge",
    locked: "Lock position", clickThrough: "Click-through (pick games from the menu bar only)", hideIdle: "Hide when no games",
    look: "Look", font: "Font", fontSystem: "System", fontRounded: "Rounded", fontMono: "Monospace", size: "Text size", bold: "Bold",
    color: "Text color", background: "Background", bgNone: "None", bgShadow: "Shadow", bgDark: "Dark", bgLight: "Light",
    opacity: "Opacity", teams: "Teams", trayFlash: "Green badge on the score of the team that just scored", teamsBoth: "Logo + name", teamsName: "Name only", teamsLogo: "Logo only", trayTeamsHint: "Logos take the place of the menu bar icon and appear in the menu's game list.", badge: "Favorite team margin badge (+6, W)", tone: "Badge color (green ahead, red behind)",
    alerts: "Alerts", nStart: "Tip-off", nClutch: "Clutch time (last 2 min of 4Q/OT, within 5)", nFinal: "Final", nLead: "Lead changes", nRun: "Scoring runs (8-0 or more)", flash: "Light up a score when a team scores", hoop: "Shots in the game detail", hoopFull: "Hoop", hoopText: "Text only", hoopOff: "Off", nAll: "Alerts for every game, not just your team",
    refreshNow: "Refresh now", updated: "Updated", games: "games", live: "live", offline: "Offline",
    legal: "Unofficial app, not affiliated with ESPN, the NBA or any team. Data from ESPN's public API.",
  },
};

const form = document.getElementById("f");
let S = {};
const L = (k) => (I18N[S.lang] || I18N.en)[k] || k;

function applyLang() {
  document.documentElement.lang = S.lang;
  document.querySelectorAll("[data-t]").forEach((el) => { el.textContent = L(el.dataset.t); });
  const teams = document.getElementById("teams");
  teams.innerHTML = `<option value="">${L("none")}</option>` +
    Object.entries(TEAMS).sort((a, b) => a[1].localeCompare(b[1])).map(([k, v]) => `<option value="${k}">${v}</option>`).join("");
  teams.value = S.favorite;
}

function fill() {
  for (const el of form.elements) {
    if (!el.name || !(el.name in S)) continue;
    if (el.type === "checkbox") el.checked = !!S[el.name];
    else el.value = S[el.name];
    const out = el.parentElement.querySelector("output");
    if (out) out.textContent = el.name === "widgetOpacity" ? `${Math.round(S[el.name] * 100)}%` : `${S[el.name]}${el.name === "widgetMargin" || el.name === "widgetSize" ? "px" : ""}`;
  }
  document.querySelectorAll("[data-name]").forEach((g) => {
    g.querySelectorAll("button").forEach((b) => b.classList.toggle("on", b.value === S[g.dataset.name]));
  });
  document.querySelector("[data-t=positionHint]").textContent = L(S.widgetPinned ? "positionHintPinned" : "positionHint");
}

let saving;
function save() {
  fill();
  clearTimeout(saving);
  saving = setTimeout(() => invoke("save_settings", { settings: S }), 60);
}

form.addEventListener("input", (e) => {
  const el = e.target;
  if (!el.name) return;
  S[el.name] = el.type === "checkbox" ? el.checked : el.dataset.num !== undefined || el.closest("[data-num]") ? Number(el.value) : el.value;
  if (el.name === "lang") applyLang();
  save();
});
form.addEventListener("submit", (e) => e.preventDefault());

document.querySelectorAll("[data-name]").forEach((g) => g.addEventListener("click", (e) => {
  const b = e.target.closest("button");
  if (!b) return;
  S[g.dataset.name] = b.value;
  save();
}));
document.querySelectorAll(".sw").forEach((b) => b.addEventListener("click", () => { S.widgetColor = b.dataset.color; save(); }));
document.getElementById("refresh").addEventListener("click", () => invoke("refresh_now"));

async function status() {
  const st = await invoke("get_status");
  document.getElementById("status").textContent = st.error && !st.games
    ? `${L("offline")} (${st.error})`
    : `${L("updated")} ${st.updated} · ${st.games} ${L("games")} · ${L("live")} ${st.live}`;
}

listen("settings-changed", (e) => { S = e.payload; applyLang(); fill(); });

(async () => {
  S = await invoke("get_settings");
  applyLang();
  fill();
  status();
  setInterval(status, 5000);
})();
