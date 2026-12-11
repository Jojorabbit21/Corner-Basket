# Corner Basket

Live NBA scores in a corner of your desktop: a line of text next to the menu bar icon, and an overlay that stays on top of your windows.
The overlay is text for now; basketball graphics are next.
A companion to the [Spreadsheet Hoop](https://github.com/Jojorabbit21/Spreadsheet-Hoop) browser extension, built with [Tauri](https://tauri.app).

- **Menu bar**: `MIA 104 - 98 WSH · 4Q 2:31`, `MIA +6 · 4Q 2:31` or just `+6`. With no favorite team it cycles through live games. Click it for every game today.
- **Desktop overlay**: borderless text that stays on top. Corner or anywhere you drag it, font, size, color, backdrop, opacity, one or two lines, how many games, and click-through.
- **Alerts**: tip-off, clutch time (last 2 minutes of the 4th or OT, within 5) and the final.
- Korean and English. No account, no server, no data collection. Data comes from ESPN's public API.

Unofficial project, not affiliated with ESPN, the NBA or any team.

## Develop

Needs [Rust](https://rustup.rs) and Node.js.

```bash
npm install
npm run dev        # run the app
npm run build      # build Corner Basket.app / .dmg (macOS) or .msi / .exe (Windows)
```

The window pages are plain HTML/JS in `src/`; polling, the menu bar, alerts and settings live in `src-tauri/src/`.

## License

MIT
