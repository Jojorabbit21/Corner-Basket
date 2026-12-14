// Everything the user reads: the tray title, widget lines, menu lines and alerts (Korean / English).

use chrono::{DateTime, Local, Timelike};
use serde::Serialize;

use crate::espn::{Game, State, Team};
use crate::settings::Settings;
use crate::track::TeamSide;

pub fn t<'a>(lang: &str, key: &'a str) -> &'a str {
    let ko = lang == "ko";
    match key {
        "noGames" => if ko { "진행 중인 경기 없음" } else { "No live games" },
        "noGamesToday" => if ko { "오늘 경기 없음" } else { "No games today" },
        "offline" => if ko { "연결 안 됨" } else { "Offline" },
        "updated" => if ko { "점수 갱신" } else { "Updated" },
        "half" => if ko { "하프타임" } else { "Half" },
        "end" => if ko { "종료" } else { "End" },
        "final" => if ko { "종료" } else { "Final" },
        "live" => if ko { "진행" } else { "live" },
        "tipoff" => if ko { "경기 시작" } else { "Tip-off" },
        "clutch" => if ko { "접전" } else { "Clutch time" },
        "lead" => if ko { "역전" } else { "Lead change" },
        "run" => if ko { "런" } else { "run" },
        "leadNth" => if ko { "번째 리드 변경" } else { "lead change of the game" },
        "win" => if ko { "승리" } else { "win" },
        "menuWidget" => if ko { "위젯 보이기" } else { "Show widget" },
        "menuLock" => if ko { "위젯 위치 고정" } else { "Lock widget position" },
        "back" => if ko { "목록" } else { "Games" },
        "total" => if ko { "합계" } else { "T" },
        "boxscore" => if ko { "박스스코어" } else { "Box score" },
        "menuTrayText" => if ko { "메뉴 막대에 점수 표시" } else { "Score in the menu bar" },
        "menuRefresh" => if ko { "지금 새로고침" } else { "Refresh now" },
        "menuSettings" => if ko { "설정…" } else { "Settings…" },
        "updateCheck" => if ko { "업데이트 확인" } else { "Check for Updates" },
        "updateChecking" => if ko { "업데이트 확인 중…" } else { "Checking for Updates…" },
        "updateLatest" => if ko { "최신 버전입니다" } else { "Corner Basket Is Up to Date" },
        "updateInstalling" => if ko { "업데이트 받는 중…" } else { "Downloading Update…" },
        "updateCheckFailed" => if ko { "업데이트 확인 실패 (다시 시도)" } else { "Update Check Failed (Try Again)" },
        "updateInstallFailed" => if ko { "업데이트 실패 (다시 시도)" } else { "Update Failed (Try Again)" },
        "updateFound" => if ko { "새 버전이 나왔습니다. 메뉴에서 업데이트할 수 있습니다." } else { "A new version is out. You can update from the menu." },
        "menuQuit" => if ko { "Corner Basket 종료" } else { "Quit Corner Basket" },
        _ => key,
    }
}

/// One team in a widget line.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Side {
    pub abbr: String,
    /// None before tip-off
    pub score: Option<i64>,
    pub logo: String,
    pub logo_dark: String,
    /// scored in the last few seconds (the widget lights up the score)
    pub fresh: bool,
}

/// One game, as the widget draws it.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    /// ESPN game id (the widget sends it back when the game is picked)
    pub id: String,
    /// "MIA 104 - 98 WSH"
    pub main: String,
    /// the two teams in the order of `main`, and what goes between them ("-", "@", "vs")
    pub sides: Vec<Side>,
    pub joiner: String,
    /// "4Q 2:31", "Final", "7:30 PM"
    pub sub: String,
    /// favorite team's margin: "+6", "-4", "T", "W", "L" ("" if none)
    pub badge: String,
    /// "up" | "down" | "even" | ""
    pub tone: String,
    pub live: bool,
    pub clutch: bool,
    pub favorite: bool,
}

fn period(p: i64) -> String {
    match p {
        1..=4 => format!("{p}Q"),
        5 => "OT".into(),
        n => format!("{}OT", n - 4),
    }
}

/// "2:31"; the last minute comes as "45.2" from ESPN, shown as "0:45"
fn clock(g: &Game) -> String {
    let secs = match g.display_clock.split_once(':') {
        Some((m, s)) => m.parse::<i64>().unwrap_or(0) * 60 + s.parse::<f64>().unwrap_or(0.0) as i64,
        None => g.clock.floor() as i64,
    };
    format!("{}:{:02}", secs / 60, secs % 60)
}

pub fn clock_time(lang: &str, d: &DateTime<Local>) -> String {
    let (pm, h) = d.hour12();
    if lang == "ko" {
        format!("{} {}:{:02}", if pm { "오후" } else { "오전" }, h, d.minute())
    } else {
        format!("{}:{:02} {}", h, d.minute(), if pm { "PM" } else { "AM" })
    }
}

/// "4Q 2:31", "Half", "Final/OT", "7:30 PM"
pub fn status(lang: &str, g: &Game) -> String {
    match g.state {
        State::In if g.halftime => t(lang, "half").into(),
        State::In if g.end_of_period => {
            if lang == "ko" { format!("{} 종료", period(g.period)) } else { format!("End {}", period(g.period)) }
        }
        State::In => format!("{} {}", period(g.period), clock(g)),
        State::Post => {
            let ot = if g.period > 4 { format!("/{}", period(g.period)) } else { String::new() };
            format!("{}{}", t(lang, "final"), ot)
        }
        State::Pre => match g.date {
            Some(d) if !g.detail.contains("Postponed") => clock_time(lang, &d.with_timezone(&Local)),
            _ => g.detail.clone(),
        },
    }
}

/// "MIA 104 - 98 WSH" with the favorite team first; otherwise away team first.
/// Before tip-off: "WSH @ MIA" / "MIA vs WSH".
pub fn score_line(s: &Settings, g: &Game) -> String {
    match (g.state, g.sides(&s.favorite)) {
        (State::Pre, Some((me, them))) => {
            if me.abbr == g.home.abbr { format!("{} vs {}", me.abbr, them.abbr) } else { format!("{} @ {}", me.abbr, them.abbr) }
        }
        (State::Pre, None) => format!("{} @ {}", g.away.abbr, g.home.abbr),
        (_, Some((me, them))) => format!("{} {} - {} {}", me.abbr, me.score, them.score, them.abbr),
        (_, None) => format!("{} {} - {} {}", g.away.abbr, g.away.score, g.home.score, g.home.abbr),
    }
}

/// The favorite team's margin, as on the extension's toolbar badge.
fn badge(s: &Settings, g: &Game) -> (String, String) {
    let Some((me, them)) = g.sides(&s.favorite) else { return (String::new(), String::new()) };
    let d = me.score - them.score;
    match g.state {
        State::In => match d {
            d if d > 0 => (format!("+{d}"), "up".into()),
            d if d < 0 => (d.to_string(), "down".into()),
            _ => ("T".into(), "even".into()),
        },
        State::Post => if d > 0 { ("W".into(), "up".into()) } else { ("L".into(), "down".into()) },
        State::Pre => (String::new(), String::new()),
    }
}

/// The two teams in display order (favorite first, otherwise away first) and the word between them.
fn ordered<'a>(s: &Settings, g: &'a Game) -> (&'a Team, &'a Team, &'static str) {
    match (g.state, g.sides(&s.favorite)) {
        (State::Pre, Some((me, them))) => (me, them, if me.abbr == g.home.abbr { "vs" } else { "@" }),
        (State::Pre, None) => (&g.away, &g.home, "@"),
        (_, Some((me, them))) => (me, them, "-"),
        (_, None) => (&g.away, &g.home, "-"),
    }
}

fn side(t: &Team, pre: bool, fresh: bool) -> Side {
    Side { abbr: t.abbr.clone(), score: if pre { None } else { Some(t.score) }, logo: t.logo.clone(), logo_dark: t.logo_dark.clone(), fresh }
}

/// The team a side stands for.
pub fn team_of(g: &Game, side: TeamSide) -> &Team {
    match side {
        TeamSide::Away => &g.away,
        TeamSide::Home => &g.home,
    }
}

fn item(s: &Settings, g: &Game) -> Item {
    item_with(s, g, None)
}

/// `scored`: the team that just scored, if any.
fn item_with(s: &Settings, g: &Game, scored: Option<TeamSide>) -> Item {
    let scorer = scored.map(|x| team_of(g, x).abbr.as_str());
    let fresh = |t: &Team| scorer == Some(t.abbr.as_str());
    let (badge, tone) = badge(s, g);
    let (a, b, joiner) = ordered(s, g);
    let pre = g.state == State::Pre;
    Item {
        id: g.id.clone(),
        main: score_line(s, g),
        sides: vec![side(a, pre, fresh(a)), side(b, pre, fresh(b))],
        joiner: joiner.into(),
        sub: status(&s.lang, g),
        badge,
        tone,
        live: g.state == State::In,
        clutch: g.is_clutch(),
        favorite: g.has_team(&s.favorite),
    }
}

fn favorite_game<'a>(s: &Settings, games: &'a [Game]) -> Option<&'a Game> {
    games.iter().find(|g| g.has_team(&s.favorite))
}

/// Favorite team's game first, then the rest in scoreboard order.
fn fav_first<'a>(s: &Settings, games: impl Iterator<Item = &'a Game>) -> Vec<&'a Game> {
    let (mut fav, rest): (Vec<&Game>, Vec<&Game>) = games.partition(|g| g.has_team(&s.favorite));
    fav.extend(rest);
    fav
}

/// `scored(game)`: the team that scored in that game in the last few seconds.
pub fn widget_items(s: &Settings, games: &[Game], scored: &dyn Fn(&Game) -> Option<TeamSide>) -> Vec<Item> {
    let live = || games.iter().filter(|g| g.state == State::In);
    let picked: Vec<&Game> = match s.widget_scope.as_str() {
        "favorite" => favorite_game(s, games).into_iter().collect(),
        "live" => fav_first(s, live()),
        "all" => fav_first(s, games.iter()),
        // auto: the favorite team's game today if there is one, otherwise every live game
        _ => match favorite_game(s, games) {
            Some(g) => vec![g],
            None => live().collect(),
        },
    };
    picked
        .into_iter()
        .take(s.widget_max.max(1) as usize)
        .map(|g| item_with(s, g, if s.widget_flash { scored(g) } else { None }))
        .collect()
}

/// How many live games the tray title cycles through (0 or 1 = no cycling).
pub fn rotation_len(s: &Settings, games: &[Game]) -> usize {
    if favorite_game(s, games).is_some() || s.tray_format == "margin" {
        return 0;
    }
    games.iter().filter(|g| g.state == State::In).count()
}

/// The game line without team names, for when logos stand in for them: "104 - 98" / "@" / "vs".
fn bare_line(s: &Settings, g: &Game) -> String {
    let (a, b, joiner) = ordered(s, g);
    if g.state == State::Pre { joiner.to_string() } else { format!("{} - {}", a.score, b.score) }
}

/// The two teams of a game in display order.
pub fn game_abbrs(s: &Settings, g: &Game) -> Vec<String> {
    let (a, b, _) = ordered(s, g);
    vec![a.abbr.clone(), b.abbr.clone()]
}

/// A piece of the menu bar line: text, or a team's logo drawn inline.
#[derive(Clone, Debug, PartialEq)]
pub enum Seg {
    Text(String),
    Logo(String),
    /// a score drawn on a green pill: that team just scored
    Pill(String),
}

/// What the menu bar shows. `segs` holds the line with logos in it; `title` is the same line as
/// plain text, used when no logos are shown.
pub struct TrayView {
    pub title: String,
    pub segs: Vec<Seg>,
}

impl TrayView {
    fn empty() -> Self {
        TrayView { title: String::new(), segs: vec![] }
    }
    /// Whether the line needs drawing with images (logos or a scored pill) rather than plain text.
    pub fn rich(&self) -> bool {
        self.segs.iter().any(|s| matches!(s, Seg::Logo(_) | Seg::Pill(_)))
    }
}

/// `has_logo` says whether a team's logo is ready. Until every logo in the line has loaded
/// (or when names are chosen), the line is plain text with team names.
/// `scored(game)`: the team that scored in that game in the last few seconds (its score gets a pill).
pub fn tray_view(
    s: &Settings,
    games: &[Game],
    rotate: usize,
    has_logo: &dyn Fn(&str) -> bool,
    scored: &dyn Fn(&Game) -> Option<TeamSide>,
) -> TrayView {
    // a team token becomes [logo] NAME, NAME or [logo]
    let build = |toks: Vec<Tok>| -> TrayView {
        let teams: Vec<&String> = toks.iter().filter_map(|t| if let Tok::Team(a) = t { Some(a) } else { None }).collect();
        let logos = s.tray_teams != "name" && !teams.is_empty() && teams.iter().all(|a| has_logo(a));
        let names = !logos || s.tray_teams != "logo";
        let mut segs = Vec::new();
        let mut plain = Vec::new();
        let mut nth_team = 0;
        for t in &toks {
            match t {
                Tok::Team(a) => {
                    // mirrored: "[logo] A 104 - 98 B [logo]"
                    let logo_first = nth_team == 0;
                    nth_team += 1;
                    if logos && logo_first {
                        segs.push(Seg::Logo(a.clone()));
                    }
                    if names {
                        segs.push(Seg::Text(a.clone()));
                    }
                    if logos && !logo_first {
                        segs.push(Seg::Logo(a.clone()));
                    }
                    plain.push(a.clone());
                }
                Tok::Score(v, flash) => {
                    segs.push(if *flash && s.tray_flash { Seg::Pill(v.clone()) } else { Seg::Text(v.clone()) });
                    plain.push(v.clone());
                }
                Tok::Text(x) if !x.is_empty() => {
                    segs.push(Seg::Text(x.clone()));
                    plain.push(x.clone());
                }
                _ => {}
            }
        }
        let pill = segs.iter().any(|x| matches!(x, Seg::Pill(_)));
        TrayView { title: plain.join(" "), segs: if logos || pill { segs } else { vec![] } }
    };
    let txt = |x: String| Tok::Text(x);

    if let Some(g) = favorite_game(s, games) {
        let it = item(s, g);
        let Some((me, them)) = g.sides(&s.favorite) else { return TrayView::empty() };
        let me_t = || Tok::Team(me.abbr.clone());
        let toks = match (s.tray_format.as_str(), g.state) {
            ("margin", State::Pre) | ("short", State::Pre) => vec![me_t(), txt(it.sub)],
            ("margin", _) => vec![me_t(), txt(it.badge)],
            ("short", State::In) => vec![me_t(), txt(format!("{} · {}", it.badge, it.sub))],
            ("short", _) => vec![me_t(), txt(format!("{} {}-{}", it.badge, me.score, them.score))],
            _ => matchup_toks(s, g, true, &it.sub, scored(g)),
        };
        return build(toks);
    }

    let live: Vec<&Game> = games.iter().filter(|g| g.state == State::In).collect();
    if live.is_empty() {
        return TrayView::empty();
    }
    if s.tray_format == "margin" {
        return TrayView { title: format!("● {}", live.len()), segs: vec![] };
    }
    let g = live[rotate % live.len()];
    let it = item(s, g);
    let toks = matchup_toks(s, g, s.tray_format != "short", &it.sub, scored(g));
    build(toks)
}

/// A token of the menu bar line, before deciding between logos and names.
enum Tok {
    Team(String),
    /// a score, and whether that team just scored
    Score(String, bool),
    Text(String),
}

/// "A 104 - 98 B · 4Q 2:31" as tokens, so each team's logo sits next to its own score.
fn matchup_toks(s: &Settings, g: &Game, with_status: bool, sub: &str, scored: Option<TeamSide>) -> Vec<Tok> {
    let (a, b, joiner) = ordered(s, g);
    let scorer = scored.map(|x| team_of(g, x).abbr.clone());
    let score = |t: &Team| Tok::Score(t.score.to_string(), scorer.as_deref() == Some(t.abbr.as_str()));
    let mut v = vec![Tok::Team(a.abbr.clone())];
    if g.state == State::Pre {
        v.push(Tok::Text(joiner.to_string()));
    } else {
        v.extend([score(a), Tok::Text("-".into()), score(b)]);
    }
    v.push(Tok::Team(b.abbr.clone()));
    if with_status {
        v.push(Tok::Text(format!("· {sub}")));
    }
    v
}

/// One game in the tray menu. `names`: false when the item's logos stand in for the team names.
pub fn menu_line(s: &Settings, g: &Game, names: bool) -> String {
    let star = if g.has_team(&s.favorite) { "★ " } else { "" };
    let line = if names { score_line(s, g) } else { bare_line(s, g) };
    format!("{star}{}    {}", line, status(&s.lang, g))
}

// ---------- alerts: (title, body) ----------

pub fn alert_start(lang: &str, g: &Game) -> (String, String) {
    (format!("{}: {} @ {}", t(lang, "tipoff"), g.away.abbr, g.home.abbr), format!("{} vs {}", g.away.name, g.home.name))
}

pub fn alert_clutch(lang: &str, g: &Game) -> (String, String) {
    (
        format!("{} · {} {} - {} {}", t(lang, "clutch"), g.away.abbr, g.away.score, g.home.score, g.home.abbr),
        status(lang, g),
    )
}

pub fn alert_final(lang: &str, g: &Game) -> (String, String) {
    let w = if g.away.score > g.home.score { &g.away } else { &g.home };
    (
        format!("{} · {} {} - {} {}", t(lang, "final"), g.away.abbr, g.away.score, g.home.score, g.home.abbr),
        format!("{} {}", w.name, t(lang, "win")),
    )
}

/// "역전 · MIA 88 - 86 WSH" / "4Q 3:12 · 3번째 리드 변경"
pub fn alert_lead(lang: &str, g: &Game, to: TeamSide, nth: u32) -> (String, String) {
    let _ = to;
    let nth_txt = if lang == "ko" { format!("{nth}{}", t(lang, "leadNth")) } else { format!("{} {}", ordinal(nth), t(lang, "leadNth")) };
    (
        format!("{} · {} {} - {} {}", t(lang, "lead"), g.away.abbr, g.away.score, g.home.score, g.home.abbr),
        format!("{} · {}", status(lang, g), nth_txt),
    )
}

/// "MIA 8-0 런" / "MIA 98 - 90 WSH · 3Q 5:20"
pub fn alert_run(lang: &str, g: &Game, side: TeamSide, points: i64) -> (String, String) {
    (
        format!("{} {}-0 {}", team_of(g, side).abbr, points, t(lang, "run")),
        format!("{} {} - {} {} · {}", g.away.abbr, g.away.score, g.home.score, g.home.abbr, status(lang, g)),
    )
}

fn ordinal(n: u32) -> String {
    let suffix = match (n % 10, n % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{n}{suffix}")
}

// ---------- game detail (the widget's second screen) ----------

/// One team's row in the quarter-by-quarter table.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DetailTeam {
    pub abbr: String,
    pub name: String,
    pub record: String,
    pub logo: String,
    pub logo_dark: String,
    /// one cell per column; None = not played yet
    pub periods: Vec<Option<i64>>,
    /// None before tip-off
    pub total: Option<i64>,
    pub winner: bool,
    /// points just scored (the widget floats a "+3" chip up from the total), 0 if none
    pub gain: i64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    pub id: String,
    /// column headers: "1Q" … "4Q", "OT", "2OT"
    pub columns: Vec<String>,
    /// index of the period being played (highlighted), if live
    pub current: Option<usize>,
    /// away on top, home below (as in a box score)
    pub teams: Vec<DetailTeam>,
    pub status: String,
    pub live: bool,
    pub clutch: bool,
    pub back: String,
    pub total: String,
    /// the game has begun, so it has a box score; and the label of the button that opens it
    pub started: bool,
    pub box_label: String,
    /// the latest play, shown under the table while the game is on
    pub play: Option<DetailPlay>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DetailPlay {
    pub text: String,
    pub points: i64,
    /// the team that made it ("" if none, e.g. "End of the 1st Quarter")
    pub abbr: String,
    pub logo: String,
    pub logo_dark: String,
}

/// `gain`: points each team (away, home) scored in the latest change, if it was a moment ago.
pub fn detail(s: &Settings, g: &Game, gain: Option<(i64, i64)>) -> Detail {
    let (ga, gh) = gain.unwrap_or((0, 0));
    let played = g.away.periods.len().max(g.home.periods.len()).max(g.period.max(0) as usize);
    let n = played.max(4);
    let columns = (1..=n as i64).map(period).collect();
    let pre = g.state == State::Pre;
    let row = |t: &Team, other: &Team, gain: i64| DetailTeam {
        gain,
        abbr: t.abbr.clone(),
        name: t.name.clone(),
        record: t.record.clone(),
        logo: t.logo.clone(),
        logo_dark: t.logo_dark.clone(),
        periods: (0..n).map(|i| t.periods.get(i).copied()).collect(),
        total: if pre { None } else { Some(t.score) },
        winner: g.state == State::Post && t.score > other.score,
    };
    Detail {
        id: g.id.clone(),
        columns,
        current: if g.state == State::In && g.period > 0 { Some(g.period as usize - 1) } else { None },
        teams: vec![row(&g.away, &g.home, ga), row(&g.home, &g.away, gh)],
        status: status(&s.lang, g),
        live: g.state == State::In,
        clutch: g.is_clutch(),
        back: t(&s.lang, "back").into(),
        total: t(&s.lang, "total").into(),
        started: g.state != State::Pre,
        box_label: t(&s.lang, "boxscore").into(),
        play: g.last_play.as_ref().filter(|_| g.state == State::In).map(|p| {
            let team = p.team_id.as_deref().and_then(|id| g.team_by_id(id));
            DetailPlay {
                text: p.text.clone(),
                points: p.points,
                abbr: team.map(|t| t.abbr.clone()).unwrap_or_default(),
                logo: team.map(|t| t.logo.clone()).unwrap_or_default(),
                logo_dark: team.map(|t| t.logo_dark.clone()).unwrap_or_default(),
            }
        }),
    }
}
