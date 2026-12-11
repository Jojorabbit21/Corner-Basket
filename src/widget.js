// Draws what the app sends ("render" event), then reports its size so the window fits the text.
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const { getCurrentWindow } = window.__TAURI__.window;

const box = document.getElementById("box");
let locked = true;

const esc = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));

function render({ items, empty, settings: s }) {
  locked = s.widgetLocked;
  const b = document.body;
  b.className = [
    `f-${s.widgetFont}`, `bg-${s.widgetBackground}`,
    s.widgetLayout === "two" ? "two" : "one",
    s.widgetTone ? "tone" : "",
    locked ? "" : "unlocked",
  ].join(" ");
  b.style.setProperty("--size", `${s.widgetSize}px`);
  b.style.setProperty("--weight", s.widgetBold ? 700 : 500);
  b.style.setProperty("--color", s.widgetBackground === "light" && s.widgetColor.toLowerCase() === "#ffffff" ? "#1f1f1f" : s.widgetColor);
  b.style.setProperty("--opacity", s.widgetOpacity);

  box.innerHTML = items.length
    ? items.map((it) => {
        const badge = s.widgetBadge && it.badge ? `<span class="badge ${it.tone}">${esc(it.badge)}</span>` : "";
        const main = `<span class="main">${esc(it.main)}</span>`;
        const sub = `<span class="sep">·</span><span class="sub">${esc(it.sub)}</span>`;
        const cls = `row${it.clutch ? " clutch" : ""}`;
        return s.widgetLayout === "two"
          ? `<div class="${cls}"><div class="head">${badge}${main}</div>${sub}</div>`
          : `<div class="${cls}">${badge}${main}${sub}</div>`;
      }).join("")
    : `<div class="row empty">${esc(empty)}</div>`;

  // measure right away: requestAnimationFrame does not fire while the window is hidden or covered
  const r = box.getBoundingClientRect();
  invoke("widget_size", { width: r.width, height: r.height });
}

// drag to move while unlocked (when locked, clicks pass through to the window below)
box.addEventListener("mousedown", (e) => {
  if (!locked && e.button === 0) getCurrentWindow().startDragging();
});

// ask for the first render only once the listener is in place
listen("render", (e) => render(e.payload)).then(() => invoke("widget_ready"));
