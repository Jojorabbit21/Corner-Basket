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
    /// ESPN team id (plays name their team by id)
    pub id: String,
    pub abbr: String,
    pub name: String,
    pub score: i64,
    /// ESPN logo URLs: for light backgrounds, and for dark ones
    pub logo: String,
    pub logo_dark: String,
    /// points per period so far (1Q, 2Q, 3Q, 4Q, OT…)
    pub periods: Vec<i64>,
    /// season record, e.g. "5-17"
    pub record: String,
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
    /// the latest play-by-play line, while the game is on (ESPN's text, in English)
    pub last_play: Option<Play>,
}

#[derive(Clone, Debug)]
pub struct Play {
    pub text: String,
    /// points scored on the play (0, 1, 2, 3)
    pub points: i64,
    /// ESPN id of the team that made the play, if any
    pub team_id: Option<String>,
}

impl Game {
    /// The team with this ESPN id.
    pub fn team_by_id(&self, id: &str) -> Option<&Team> {
        [&self.away, &self.home].into_iter().find(|t| t.id == id)
    }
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

/// Whether a URL is on ESPN's image host, over https.
pub fn is_logo_url(url: &reqwest::Url) -> bool {
    url.scheme() == "https" && url.host_str().is_some_and(|h| h == "espncdn.com" || h.ends_with(".espncdn.com"))
}

/// A logo URL from ESPN's data, or "" when it points anywhere but ESPN's image host:
/// it ends up in the widget's page and in our own requests.
fn logo_url(v: &Value) -> String {
    v.as_str().and_then(|s| reqwest::Url::parse(s).ok()).filter(is_logo_url).map(String::from).unwrap_or_default()
}

fn parse_team(v: &Value) -> Team {
    let t = &v["team"];
    let abbr = t["abbreviation"].as_str().unwrap_or("").to_string();
    Team {
        id: t["id"].as_str().unwrap_or("").to_string(),
        name: t["shortDisplayName"].as_str().or(t["name"].as_str()).unwrap_or(&abbr).to_string(),
        abbr,
        score: v["score"].as_str().and_then(|s| s.parse().ok()).or(v["score"].as_i64()).unwrap_or(0),
        logo: logo_url(&t["logo"]),
        logo_dark: logo_url(if t["logoDark"].is_string() { &t["logoDark"] } else { &t["logo"] }),
        periods: {
            let mut ls: Vec<(i64, i64)> = v["linescores"]
                .as_array()
                .map(|a| {
                    a.iter()
                        .enumerate()
                        .map(|(i, l)| (l["period"].as_i64().unwrap_or(i as i64 + 1), l["value"].as_f64().unwrap_or(0.0) as i64))
                        .collect()
                })
                .unwrap_or_default();
            ls.sort_by_key(|(p, _)| *p);
            ls.into_iter().map(|(_, pts)| pts).collect()
        },
        record: v["records"]
            .as_array()
            .and_then(|a| a.iter().find(|r| r["type"] == "total").or(a.first()))
            .and_then(|r| r["summary"].as_str())
            .unwrap_or("")
            .to_string(),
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
        last_play: {
            let p = &comp["situation"]["lastPlay"];
            p["text"].as_str().filter(|t| !t.is_empty()).map(|t| Play {
                text: t.to_string(),
                points: p["scoreValue"].as_i64().unwrap_or(0),
                team_id: p["team"]["id"].as_str().map(String::from),
            })
        },
    })
}

// ---------- box score (the game's summary, fetched only while the widget's box score bubble is open) ----------

const SUMMARY: &str = "https://site.api.espn.com/apis/site/v2/sports/basketball/nba/summary";

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BoxPlayer {
    pub name: String,
    pub short_name: String,
    pub jersey: String,
    pub position: String,
    pub starter: bool,
    /// "DNP-COACH'S DECISION" and the like ("" if he played)
    pub dnp: String,
    /// one value per label, as ESPN formats them ("5-8", "+15")
    pub stats: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BoxTeam {
    pub abbr: String,
    pub name: String,
    pub logo: String,
    pub score: String,
    /// column names: MIN, PTS, FG, 3PT, FT, REB, AST, TO, STL, BLK, OREB, DREB, PF, +/-
    pub labels: Vec<String>,
    pub players: Vec<BoxPlayer>,
    pub totals: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BoxScore {
    pub id: String,
    pub state: State,
    /// ESPN's status line, e.g. "7:15 - 3rd Quarter", "Final"
    pub detail: String,
    /// away first, then home
    pub teams: Vec<BoxTeam>,
}

pub async fn fetch_box(client: &reqwest::Client, id: &str) -> Result<BoxScore, String> {
    let res = client.get(SUMMARY).query(&[("event", id)]).send().await.map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Err(format!("HTTP {}", res.status().as_u16()));
    }
    let d: Value = res.json().await.map_err(|e| e.to_string())?;
    let comp = &d["header"]["competitions"][0];
    let ty = &comp["status"]["type"];
    let state = match ty["state"].as_str().unwrap_or("") {
        "in" => State::In,
        "post" => State::Post,
        _ => State::Pre,
    };
    let s = |v: &Value| v.as_str().unwrap_or("").to_string();

    let mut teams = Vec::new();
    for side in ["away", "home"] {
        let Some(c) = comp["competitors"].as_array().and_then(|a| a.iter().find(|c| c["homeAway"] == side)) else { continue };
        let team_id = s(&c["team"]["id"]);
        let logo = c["team"]["logos"]
            .as_array()
            .and_then(|l| l.iter().find(|x| x["rel"].as_array().is_some_and(|r| r.iter().any(|y| y == "dark"))).or(l.first()))
            .map(|x| logo_url(&x["href"]))
            .unwrap_or_default();
        // the players' block for this team
        let block = d["boxscore"]["players"].as_array().and_then(|a| a.iter().find(|p| p["team"]["id"].as_str() == Some(&team_id)));
        let st = block.map(|b| &b["statistics"][0]);
        let labels: Vec<String> = st.and_then(|x| x["labels"].as_array()).map(|a| a.iter().map(s).collect()).unwrap_or_default();
        let players = st
            .and_then(|x| x["athletes"].as_array())
            .map(|a| {
                a.iter()
                    .map(|p| {
                        let at = &p["athlete"];
                        let dnp = if p["didNotPlay"].as_bool().unwrap_or(false) {
                            let r = s(&p["reason"]);
                            if r.is_empty() { "DNP".to_string() } else { r }
                        } else {
                            String::new()
                        };
                        BoxPlayer {
                            name: s(&at["displayName"]),
                            short_name: s(&at["shortName"]),
                            jersey: s(&at["jersey"]),
                            position: s(&at["position"]["abbreviation"]),
                            starter: p["starter"].as_bool().unwrap_or(false),
                            dnp,
                            stats: p["stats"].as_array().map(|x| x.iter().map(s).collect()).unwrap_or_default(),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        teams.push(BoxTeam {
            abbr: s(&c["team"]["abbreviation"]),
            name: s(&c["team"]["displayName"]),
            logo,
            score: s(&c["score"]),
            labels,
            players,
            totals: st.and_then(|x| x["totals"].as_array()).map(|a| a.iter().map(s).collect()).unwrap_or_default(),
        });
    }
    Ok(BoxScore { id: id.to_string(), state, detail: s(&ty["shortDetail"]), teams })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn logos_come_from_espn_only() {
        let ok = "https://a.espncdn.com/i/teamlogos/nba/500/den.png";
        assert_eq!(logo_url(&json!(ok)), ok);
        for bad in [
            "http://a.espncdn.com/x.png",
            "https://example.com/x.png",
            "https://evilespncdn.com/x.png",
            "https://a.espncdn.com.example.com/x.png",
            "https://a.espncdn.com@example.com/x.png",
            "file:///etc/hosts",
            "javascript:alert(1)",
            "",
        ] {
            assert_eq!(logo_url(&json!(bad)), "", "{bad}");
        }
        assert_eq!(logo_url(&Value::Null), "");
        // a quote can't close the attribute it is put in
        assert!(!logo_url(&json!("https://a.espncdn.com/x\" onerror=\"alert(1)")).contains('"'));
    }
}
