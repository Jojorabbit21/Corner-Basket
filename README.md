<div align="center">

<img src="docs/icon.png" width="112" alt="">

# Corner Basket

**Live NBA scores in a corner of your desktop.**

[Download](https://github.com/Jojorabbit21/Corner-Basket/releases/latest) · [한국어](README.ko.md)

<img src="docs/detail.png" width="440" alt="The widget's game detail: a ball drops through the hoop under the word SWISH! and a +3 chip, next to the quarter scores">

</div>

Corner Basket keeps NBA scores on top of whatever you are working on: a small overlay on the desktop, plus a line of text in the macOS menu bar. Click a game for its quarter scores, the latest play and the box score.

It is a companion to the [Spreadsheet Hoop](https://github.com/Jojorabbit21/Spreadsheet-Hoop) browser extension.

## Features

| | |
|---|---|
| <img src="docs/widget.png" width="380" alt="The widget listing three games, with a green +4 badge for the favorite team"> | **Desktop widget**<br>Live scores that stay on top of your windows, in any corner or anywhere you drag them. Your team gets a badge with its margin, and ✕ shrinks the widget to a small basketball. |
| <img src="docs/boxscore.png" width="380" alt="A box score bubble above the game detail, with a tab for each team"> | **Game detail and box score**<br>Click a game for scores by quarter and the latest play, then open the box score in a bubble with a tab for each team. |

- **Shots on a hoop.** In the game detail, the ball drops through the net with SWISH!, MONEY or CASH when a team scores, and clangs off the rim with BRICK on a miss. You can keep only the words, or turn it off.
- **Menu bar score (macOS).** `MIA 104 - 98 WSH · 4Q 2:31`, `MIA +6 · 4Q 2:31` or just `+6`, with team logos. Without a favorite team it cycles through the live games.
- **Alerts.** Tip-off, clutch time, 8-0 runs, lead changes and the final, for your team or for every game.
- **Your look.** Font, size, color, background, opacity, one or two lines, team logos or names.
- **English and Korean.**

## Why Corner Basket

- **No tab to check.** The score is already on your screen while you work.
- **Out of the way.** Shrink the widget to a basketball when you need the room, and click the ball to bring it back. Or turn on click-through and your clicks go to the window below. The widget hides when there are no games.
- **Private.** No account, no ads, no tracking. The app only contacts ESPN, for scores and team logos, and GitHub, for updates. It keeps your settings on your computer.
- **Free and open source**, under the MIT license.

## Install

Download the file for your computer from the [latest release](https://github.com/Jojorabbit21/Corner-Basket/releases/latest). Only download Corner Basket from this page: the app is not code-signed yet, so your computer can't tell you whether a copy from elsewhere has been changed.

### macOS 11 or later (Apple silicon and Intel)

1. Download the `.dmg`, open it and drag **Corner Basket** to **Applications**.
2. Open the app. macOS blocks it the first time because it is not signed.
3. Go to **System Settings → Privacy & Security**, find Corner Basket and choose **Open Anyway**.

### Windows (64-bit)

1. Download and run the `-setup.exe` (or the `.msi`).
2. If SmartScreen warns you, choose **More info → Run anyway**.

The Windows version has had little testing so far. Please [report problems](https://github.com/Jojorabbit21/Corner-Basket/issues).

### Updates

Corner Basket looks for a new version when it starts and every six hours, and sends a notification when there is one. Choose **Update to v… and Restart** in the menu to install it; nothing is installed until you do, and your settings are kept. Each update is checked against a signature before it is installed.

Version 0.1.0 can't update itself: install the latest version over it once.

## Use

1. **Pick your team.** Settings open on the first launch. Choose a favorite team to see its games first and get its alerts. Without one, the widget shows live games.
2. **See a game.** Click it in the widget or in the menu bar / tray menu. Click the detail again to go back to the list.
3. **Open the box score** with the button at the top of the detail. Switch teams with the tabs, and close it with ✕.
4. **Move the widget.** Drag it anywhere, or choose a corner in Settings. Turn on **Lock position** to keep it from moving.
5. **Minimize it** with the ✕ at its top right. Click the basketball to open it again; you can drag the ball too.
6. **Change anything else** in the menu's **Settings…**. Changes apply right away.

Closing the Settings window leaves the app running. To quit, choose **Quit Corner Basket** in the menu.

| | macOS | Windows |
|---|:---:|:---:|
| Desktop widget, box score, shots | ✓ | ✓ |
| Alerts | ✓ | ✓ |
| List of today's games in the menu | ✓ | ✓ |
| Score as text next to the icon | ✓ | – |

### Good to know

- Scores refresh every 20 seconds during games (10 to 60 in Settings) and once a minute otherwise, so they can trail the broadcast.
- Alerts cover your favorite team only, unless you turn on **Alerts for every game**. Lead change alerts are off at first.
- With click-through on, you can't click the widget. Pick games from the menu instead.

## Build it yourself

You need [Rust](https://rustup.rs), [Node.js](https://nodejs.org) and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your system.

```bash
git clone https://github.com/Jojorabbit21/Corner-Basket.git
cd Corner-Basket
npm install
npm run dev        # run the app
npm run build      # build the installers
```

The windows are plain HTML, CSS and JavaScript in `src/`. Polling, the menu bar, alerts and settings are Rust, in `src-tauri/src/`. Run the tests with `cargo test --lib` in `src-tauri/`.

## License

[MIT](LICENSE)

Corner Basket is an unofficial project, not affiliated with ESPN, the NBA or any team. Scores and logos come from ESPN's public API; team names and logos belong to their owners. The screenshots use sample data.
