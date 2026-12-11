// ESPN's public NBA scoreboard (the same data the Spreadsheet Hoop extension uses).

use serde::Serialize;
use serde_json::Value;

const SCOREBOARD: &str = "https://site.api.espn.com/apis/site/v2/sports/basketball/nba/scoreboard";

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Pre,
    In,
    Post,
}

#[derive(Clone, Debug)]
pub struct Team {
    pub abbr: String,
    pub name: String,
    pub score: i64,
    /// ESPN logo URLs: for light backgrounds, and for dark ones
    pub logo: String,
    pub logo_dark: String,
}

#[derive(Clone, Debug)]
pub struct Game {
    pub id: String,
    /// start time, UTC
    pub date: Option<chrono::DateTime<chrono::Utc>>,
    pub state: State,
    pub period: i64,
    /// seconds left in the period
    pub clock: f64,
    pub display_clock: String,
    /// ESPN's short status, e.g. "Final/OT", "Postponed"
    pub detail: String,
    pub halftime: bool,
    pub end_of_period: bool,
    pub away: Team,
    pub home: Team,
}

impl Game {
    pub fn has_team(&self, abbr: &str) -> bool {
        !abbr.is_empty() && (self.away.abbr == abbr || self.home.abbr == abbr)
    }

    /// (us, them) from the favorite team's side; None if it is not playing in this game.
    pub fn sides(&self, abbr: &str) -> Option<(&Team, &Team)> {
        if abbr.is_empty() {
            None
        } else if self.home.abbr == abbr {
            Some((&self.home, &self.away))
        } else if self.away.abbr == abbr {
            Some((&self.away, &self.home))
        } else {
            None
        }
    }

    /// 4th quarter or overtime, 2:00 or less left, within 5 points (same rule as the extension).
    pub fn is_clutch(&self) -> bool {
        self.state == State::In
            && self.period >= 4
            && self.clock > 0.0
            && self.clock <= 120.0
            && (self.away.score - self.home.score).abs() <= 5
    }
}

pub async fn fetch_scoreboard(client: &reqwest::Client) -> Result<Vec<Game>, String> {
    let res = client.get(SCOREBOARD).send().await.map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Err(format!("HTTP {}", res.status().as_u16()));
    }
    let data: Value = res.json().await.map_err(|e| e.to_string())?;
    let mut games: Vec<Game> = data["events"].as_array().map(|a| a.iter().filter_map(parse_game).collect()).unwrap_or_default();
    // live games first, then upcoming by start time, then finals
    games.sort_by_key(|g| (match g.state { State::In => 0, State::Pre => 1, State::Post => 2 }, g.date));
    Ok(games)
}

fn parse_team(v: &Value) -> Team {
    let t = &v["team"];
    let abbr = t["abbreviation"].as_str().unwrap_or("").to_string();
    Team {
        name: t["shortDisplayName"].as_str().or(t["name"].as_str()).unwrap_or(&abbr).to_string(),
        abbr,
        score: v["score"].as_str().and_then(|s| s.parse().ok()).or(v["score"].as_i64()).unwrap_or(0),
        logo: t["logo"].as_str().unwrap_or("").to_string(),
        logo_dark: t["logoDark"].as_str().or(t["logo"].as_str()).unwrap_or("").to_string(),
    }
}

fn parse_game(ev: &Value) -> Option<Game> {
    let comp = ev["competitions"].get(0)?;
    let side = |s: &str| comp["competitors"].as_array()?.iter().find(|c| c["homeAway"] == s).map(parse_team);
    let st = &ev["status"];
    let ty = &st["type"];
    let state = match ty["state"].as_str()? {
        "in" => State::In,
        "post" => State::Post,
        _ => State::Pre,
    };
    let name = ty["name"].as_str().unwrap_or("");
    // ESPN dates look like "2026-12-11T00:30Z" (no seconds)
    let date = ev["date"].as_str().and_then(|d| {
        chrono::DateTime::parse_from_rfc3339(d)
            .ok()
            .map(|x| x.with_timezone(&chrono::Utc))
            .or_else(|| chrono::NaiveDateTime::parse_from_str(d, "%Y-%m-%dT%H:%MZ").ok().map(|n| n.and_utc()))
    });
    Some(Game {
        id: ev["id"].as_str()?.to_string(),
        date,
        state,
        period: st["period"].as_i64().unwrap_or(0),
        clock: st["clock"].as_f64().unwrap_or(0.0),
        display_clock: st["displayClock"].as_str().unwrap_or("").to_string(),
        detail: ty["shortDetail"].as_str().or(ty["detail"].as_str()).unwrap_or("").to_string(),
        halftime: name == "STATUS_HALFTIME",
        end_of_period: name == "STATUS_END_PERIOD",
        away: side("away")?,
        home: side("home")?,
    })
}
