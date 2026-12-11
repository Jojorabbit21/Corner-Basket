// What changed in each game since the last poll: scoring, lead changes, runs, tip-off, clutch time, final.
// The scoreboard only gives the current score, so every poll is compared with the one before.
// Polls are ~20 s apart, so several baskets in between arrive as one change (e.g. +5).

use std::time::Instant;

use crate::espn::{Game, State};

/// A run is worth an alert once one team has scored this many unanswered points.
pub const RUN_ALERT: i64 = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TeamSide {
    Away,
    Home,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Event {
    Tipoff,
    Clutch,
    Final,
    Scored { side: TeamSide, points: i64 },
    LeadChange { to: TeamSide },
    Tied,
    /// `points` unanswered points by `side` (sent once per run, when it reaches RUN_ALERT)
    Run { side: TeamSide, points: i64 },
}

/// What we remember about one game between polls.
#[derive(Clone, Debug)]
pub struct Track {
    pub state: State,
    /// the period in which clutch time was last announced (0 = none yet)
    pub clutch_period: i64,
    pub away: i64,
    pub home: i64,
    /// who leads now (None = tied)
    pub leader: Option<TeamSide>,
    /// the last team to lead (kept through ties)
    pub last_leader: Option<TeamSide>,
    pub lead_changes: u32,
    /// unanswered points: (team, points)
    pub run: Option<(TeamSide, i64)>,
    /// whether the current run has been announced
    pub run_alerted: bool,
    /// the team that scored in the latest change, and when we saw it (for the widget highlight)
    pub last_score: Option<(TeamSide, Instant)>,
    /// points each team (away, home) added in that same change, e.g. (0, 3)
    pub last_gain: (i64, i64),
}

fn leader(away: i64, home: i64) -> Option<TeamSide> {
    match away.cmp(&home) {
        std::cmp::Ordering::Greater => Some(TeamSide::Away),
        std::cmp::Ordering::Less => Some(TeamSide::Home),
        std::cmp::Ordering::Equal => None,
    }
}

impl Track {
    /// The first time we see a game: remember it, and report nothing about what already happened.
    pub fn first(g: &Game) -> Track {
        Track {
            state: g.state,
            clutch_period: if g.is_clutch() { g.period } else { 0 },
            away: g.away.score,
            home: g.home.score,
            leader: leader(g.away.score, g.home.score),
            last_leader: leader(g.away.score, g.home.score),
            lead_changes: 0,
            run: None,
            run_alerted: false,
            last_score: None,
            last_gain: (0, 0),
        }
    }

    /// The team that scored within `secs` seconds of `now`.
    pub fn scored_within(&self, now: Instant, secs: u64) -> Option<TeamSide> {
        self.last_score.filter(|(_, at)| now.duration_since(*at).as_secs() < secs).map(|(side, _)| side)
    }

    /// Points each team (away, home) added in the latest change, if it was within `secs` seconds of `now`.
    pub fn gain_within(&self, now: Instant, secs: u64) -> Option<(i64, i64)> {
        self.last_score.filter(|(_, at)| now.duration_since(*at).as_secs() < secs).map(|_| self.last_gain)
    }
}

/// Compare the last poll with this one.
pub fn diff(prev: &Track, g: &Game, now: Instant) -> (Track, Vec<Event>) {
    let mut next = prev.clone();
    let mut events = Vec::new();
    next.state = g.state;

    if prev.state == State::Pre && g.state == State::In {
        events.push(Event::Tipoff);
    }
    if g.is_clutch() && prev.clutch_period != g.period {
        next.clutch_period = g.period;
        events.push(Event::Clutch);
    }

    let (da, dh) = (g.away.score - prev.away, g.home.score - prev.home);
    next.away = g.away.score;
    next.home = g.home.score;
    if da < 0 || dh < 0 {
        // a score correction: take the new numbers, forget the run, announce nothing
        next.run = None;
        next.run_alerted = false;
        next.leader = leader(g.away.score, g.home.score);
        if next.leader.is_some() {
            next.last_leader = next.leader;
        }
    } else if da > 0 || dh > 0 {
        let scored = match (da > 0, dh > 0) {
            (true, false) => Some((TeamSide::Away, da)),
            (false, true) => Some((TeamSide::Home, dh)),
            _ => None, // both scored between polls: who scored last is unknown
        };
        if da > 0 {
            events.push(Event::Scored { side: TeamSide::Away, points: da });
        }
        if dh > 0 {
            events.push(Event::Scored { side: TeamSide::Home, points: dh });
        }
        next.last_gain = (da, dh);
        next.last_score = Some((scored.map(|(s, _)| s).unwrap_or(if da >= dh { TeamSide::Away } else { TeamSide::Home }), now));

        // runs: points one team scores while the other scores none
        match scored {
            Some((side, pts)) => {
                let run = match prev.run {
                    Some((s, p)) if s == side => (side, p + pts),
                    _ => {
                        next.run_alerted = false;
                        (side, pts)
                    }
                };
                next.run = Some(run);
                if run.1 >= RUN_ALERT && !next.run_alerted {
                    next.run_alerted = true;
                    events.push(Event::Run { side, points: run.1 });
                }
            }
            None => {
                next.run = None;
                next.run_alerted = false;
            }
        }

        // lead changes: the lead passes to the other team (a tie in between does not count as one)
        let now_leader = leader(g.away.score, g.home.score);
        if now_leader != prev.leader {
            match now_leader {
                None => events.push(Event::Tied),
                Some(to) => {
                    if prev.last_leader.is_some_and(|l| l != to) {
                        next.lead_changes += 1;
                        events.push(Event::LeadChange { to });
                    }
                    next.last_leader = Some(to);
                }
            }
            next.leader = now_leader;
        }
    }

    if prev.state != State::Post && g.state == State::Post {
        events.push(Event::Final);
    }
    (next, events)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::espn::Team;

    fn team(abbr: &str, score: i64) -> Team {
        Team { id: abbr.into(), abbr: abbr.into(), name: abbr.into(), score, logo: String::new(), logo_dark: String::new(), periods: vec![], record: String::new() }
    }

    fn game(state: State, period: i64, clock: f64, away: i64, home: i64) -> Game {
        Game {
            id: "1".into(),
            date: None,
            state,
            period,
            clock,
            display_clock: String::new(),
            detail: String::new(),
            halftime: false,
            end_of_period: false,
            away: team("MIA", away),
            home: team("WSH", home),
            last_play: None,
        }
    }

    /// Feed polls one after another and collect the events of each.
    fn run(polls: &[Game]) -> (Track, Vec<Vec<Event>>) {
        let now = Instant::now();
        let mut t = Track::first(&polls[0]);
        let mut all = Vec::new();
        for g in &polls[1..] {
            let (n, ev) = diff(&t, g, now);
            t = n;
            all.push(ev);
        }
        (t, all)
    }

    use Event::*;
    use TeamSide::*;

    #[test]
    fn first_sighting_reports_nothing() {
        let (t, ev) = run(&[game(State::In, 3, 300.0, 80, 70), game(State::In, 3, 280.0, 80, 70)]);
        assert_eq!(ev, vec![vec![]]);
        assert_eq!(t.leader, Some(Away));
    }

    #[test]
    fn tipoff_scoring_and_final() {
        let (_, ev) = run(&[
            game(State::Pre, 0, 0.0, 0, 0),
            game(State::In, 1, 700.0, 0, 0),
            game(State::In, 1, 680.0, 3, 0),
            game(State::Post, 4, 0.0, 100, 98),
        ]);
        assert_eq!(ev[0], vec![Tipoff]);
        assert_eq!(ev[1], vec![Scored { side: Away, points: 3 }]);
        assert!(ev[2].contains(&Final));
    }

    #[test]
    fn lead_change_through_a_tie() {
        let (t, ev) = run(&[
            game(State::In, 2, 300.0, 50, 48),
            game(State::In, 2, 280.0, 50, 50), // tied
            game(State::In, 2, 260.0, 50, 52), // WSH takes the lead
            game(State::In, 2, 240.0, 53, 52), // MIA takes it back
        ]);
        assert_eq!(ev[0], vec![Scored { side: Home, points: 2 }, Tied]);
        assert!(ev[1].contains(&LeadChange { to: Home }));
        assert!(ev[2].contains(&LeadChange { to: Away }));
        assert_eq!(t.lead_changes, 2);
    }

    #[test]
    fn breaking_a_tie_the_same_way_is_not_a_lead_change() {
        let (t, ev) = run(&[
            game(State::In, 2, 300.0, 50, 48),
            game(State::In, 2, 280.0, 50, 50),
            game(State::In, 2, 260.0, 52, 50),
        ]);
        assert!(!ev[1].iter().any(|e| matches!(e, LeadChange { .. })));
        assert_eq!(t.lead_changes, 0);
    }

    #[test]
    fn run_is_announced_once() {
        let (t, ev) = run(&[
            game(State::In, 3, 500.0, 60, 60),
            game(State::In, 3, 480.0, 63, 60),
            game(State::In, 3, 460.0, 68, 60), // 8-0
            game(State::In, 3, 440.0, 71, 60), // 11-0, already announced
            game(State::In, 3, 420.0, 71, 62), // WSH answers: run over
        ]);
        assert_eq!(ev[1], vec![Scored { side: Away, points: 5 }, Run { side: Away, points: 8 }]);
        assert!(!ev[2].iter().any(|e| matches!(e, Run { .. })));
        assert_eq!(t.run, Some((Home, 2)));
        assert!(!t.run_alerted);
    }

    #[test]
    fn both_scoring_between_polls_ends_the_run() {
        let (t, _) = run(&[
            game(State::In, 3, 500.0, 60, 60),
            game(State::In, 3, 480.0, 66, 60),
            game(State::In, 3, 460.0, 68, 62),
        ]);
        assert_eq!(t.run, None);
    }

    #[test]
    fn score_correction_is_silent() {
        let (t, ev) = run(&[game(State::In, 3, 500.0, 60, 60), game(State::In, 3, 480.0, 63, 60), game(State::In, 3, 470.0, 62, 60)]);
        assert_eq!(ev[1], vec![]);
        assert_eq!((t.away, t.home), (62, 60));
        assert_eq!(t.run, None);
    }

    #[test]
    fn clutch_once_per_period() {
        let (_, ev) = run(&[
            game(State::In, 4, 200.0, 90, 88),
            game(State::In, 4, 110.0, 90, 88),
            game(State::In, 4, 90.0, 92, 88),
            game(State::In, 5, 100.0, 100, 100),
        ]);
        assert_eq!(ev[0], vec![Clutch]);
        assert!(!ev[1].contains(&Clutch));
        assert!(ev[2].contains(&Clutch));
    }

    #[test]
    fn scorer_highlight_fades() {
        let now = Instant::now();
        let t = Track::first(&game(State::In, 1, 600.0, 0, 0));
        let (t, _) = diff(&t, &game(State::In, 1, 580.0, 0, 2), now);
        assert_eq!(t.scored_within(now, 10), Some(Home));
        assert_eq!(t.scored_within(now + std::time::Duration::from_secs(11), 10), None);
        assert_eq!(t.gain_within(now, 10), Some((0, 2)));
        assert_eq!(t.gain_within(now + std::time::Duration::from_secs(11), 10), None);
    }
}
