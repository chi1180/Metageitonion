//! Search query parser for the game-history list.
//!
//! Supports free-text terms and GitHub-like `key:value` qualifiers:
//! `engine:`, `result:`, `side:`, `status:`, `moves:` and `date:`.

use super::text::result_text;
use crate::db::{GameStatus, GameSummary};
use crate::game::{Color, GameResult};

#[derive(Debug, Clone, PartialEq, Eq)]
enum Term {
    FreeText(String),
    Engine(String),
    Result(ResultFilter),
    Side(Color),
    Status(GameStatus),
    Moves(MoveFilter),
    Date(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ResultFilter {
    Win,
    Loss,
    Draw,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MoveFilter {
    Eq(i64),
    Lt(i64),
    Le(i64),
    Gt(i64),
    Ge(i64),
    Range(i64, i64),
}

impl MoveFilter {
    fn matches(self, moves: i64) -> bool {
        match self {
            Self::Eq(value) => moves == value,
            Self::Lt(value) => moves < value,
            Self::Le(value) => moves <= value,
            Self::Gt(value) => moves > value,
            Self::Ge(value) => moves >= value,
            Self::Range(min, max) => moves >= min && moves <= max,
        }
    }
}

/// Returns whether `game` matches all terms in `query`.
pub(crate) fn matches(game: &GameSummary, query: &str) -> bool {
    let terms = parse(query);
    if terms.is_empty() {
        return true;
    }
    let haystack = search_haystack(game);
    terms.iter().all(|term| match term {
        Term::FreeText(text) => haystack.contains(text),
        Term::Engine(text) => match &game.engine_name {
            Some(name) => name.to_lowercase().contains(text),
            None => text == "none",
        },
        Term::Result(filter) => result_matches(game, *filter),
        Term::Side(side) => game.human_side == *side,
        Term::Status(status) => game.status == *status,
        Term::Moves(filter) => filter.matches(game.ply_count),
        Term::Date(prefix) => game.started_at.to_lowercase().starts_with(prefix),
    })
}

fn parse(query: &str) -> Vec<Term> {
    tokenize(query)
        .into_iter()
        .filter_map(|token| parse_term(&token))
        .collect()
}

fn tokenize(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for ch in input.chars() {
        match ch {
            '"' => in_quotes = !in_quotes,
            c if c.is_whitespace() && !in_quotes => {
                if !current.is_empty() {
                    tokens.push(std::mem::take(&mut current));
                }
            }
            c => current.push(c),
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

fn parse_term(token: &str) -> Option<Term> {
    let lower = token.to_lowercase();
    if let Some((key, value)) = lower.split_once(':')
        && !value.is_empty()
    {
        let term = match key {
            "engine" => Some(Term::Engine(value.to_string())),
            "result" => parse_result(value).map(Term::Result),
            "side" => parse_side(value).map(Term::Side),
            "status" => parse_status(value).map(Term::Status),
            "moves" => parse_moves(value).map(Term::Moves),
            "date" => Some(Term::Date(value.to_string())),
            _ => None,
        };
        if term.is_some() {
            return term;
        }
    }
    Some(Term::FreeText(lower))
}

fn parse_result(value: &str) -> Option<ResultFilter> {
    match value {
        "win" | "won" | "victory" | "wins" => Some(ResultFilter::Win),
        "loss" | "lose" | "lost" | "defeat" | "losses" => Some(ResultFilter::Loss),
        "draw" | "drawn" | "draws" => Some(ResultFilter::Draw),
        "none" | "unfinished" | "no-result" | "no_result" => Some(ResultFilter::None),
        _ => None,
    }
}

fn parse_side(value: &str) -> Option<Color> {
    match value {
        "black" | "b" | "sente" | "先手" => Some(Color::Black),
        "white" | "w" | "gote" | "後手" => Some(Color::White),
        _ => None,
    }
}

fn parse_status(value: &str) -> Option<GameStatus> {
    match value {
        "in_progress" | "in-progress" | "inprogress" | "active" | "ongoing" => {
            Some(GameStatus::InProgress)
        }
        "finished" | "done" | "complete" | "completed" => Some(GameStatus::Finished),
        "aborted" | "canceled" | "cancelled" | "abandoned" => Some(GameStatus::Aborted),
        _ => None,
    }
}

fn parse_moves(value: &str) -> Option<MoveFilter> {
    if let Some((low, high)) = value.split_once("..") {
        let low = low.parse().ok()?;
        let high = high.parse().ok()?;
        return Some(MoveFilter::Range(low, high));
    }
    let (filter, number) = if let Some(rest) = value.strip_prefix(">=") {
        (0, rest)
    } else if let Some(rest) = value.strip_prefix("<=") {
        (1, rest)
    } else if let Some(rest) = value.strip_prefix('>') {
        (2, rest)
    } else if let Some(rest) = value.strip_prefix('<') {
        (3, rest)
    } else if let Some(rest) = value.strip_prefix('=') {
        (4, rest)
    } else {
        (4, value)
    };
    let number: i64 = number.trim().parse().ok()?;
    Some(match filter {
        0 => MoveFilter::Ge(number),
        1 => MoveFilter::Le(number),
        2 => MoveFilter::Gt(number),
        3 => MoveFilter::Lt(number),
        _ => MoveFilter::Eq(number),
    })
}

fn result_matches(game: &GameSummary, filter: ResultFilter) -> bool {
    let Some(result) = game.result else {
        return matches!(filter, ResultFilter::None);
    };
    if result == GameResult::Draw {
        return matches!(filter, ResultFilter::Draw);
    }
    let human_won = result == GameResult::for_winner(game.human_side);
    match filter {
        ResultFilter::Win => human_won,
        ResultFilter::Loss => !human_won,
        ResultFilter::Draw | ResultFilter::None => false,
    }
}

fn search_haystack(game: &GameSummary) -> String {
    format!(
        "{} {} {} {} {} {}",
        game.engine_name.as_deref().unwrap_or_default(),
        game.started_at,
        result_text(game.result, game.result_reason.as_ref()),
        status_label(game.status),
        side_label(game.human_side),
        game.ply_count
    )
    .to_lowercase()
}

fn status_label(status: GameStatus) -> &'static str {
    match status {
        GameStatus::InProgress => "In progress",
        GameStatus::Finished => "Finished",
        GameStatus::Aborted => "Aborted",
    }
}

fn side_label(color: Color) -> &'static str {
    match color {
        Color::Black => "Black",
        Color::White => "White",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::EndReason;

    #[allow(clippy::too_many_arguments)]
    fn game(
        id: i64,
        engine: Option<&str>,
        side: Color,
        status: GameStatus,
        result: Option<GameResult>,
        reason: Option<EndReason>,
        started_at: &str,
        moves: i64,
    ) -> GameSummary {
        GameSummary {
            id,
            engine_id: engine.map(|_| 1),
            engine_name: engine.map(str::to_string),
            human_side: side,
            start_sfen: crate::game::START_SFEN.to_string(),
            handicap: None,
            status,
            result,
            result_reason: reason,
            started_at: started_at.to_string(),
            finished_at: None,
            ply_count: moves,
        }
    }

    fn sample_games() -> Vec<GameSummary> {
        vec![
            game(
                1,
                Some("YaneuraOu"),
                Color::Black,
                GameStatus::Finished,
                Some(GameResult::BlackWin),
                Some(EndReason::Resign),
                "2026-12-20T10:00:00",
                64,
            ),
            game(
                2,
                Some("YaneuraOu"),
                Color::White,
                GameStatus::Finished,
                Some(GameResult::BlackWin),
                Some(EndReason::Mate),
                "2026-12-21T11:00:00",
                120,
            ),
            game(
                3,
                Some("Shogi Engine"),
                Color::Black,
                GameStatus::Aborted,
                None,
                Some(EndReason::Aborted),
                "2026-12-22T12:00:00",
                10,
            ),
            game(
                4,
                None,
                Color::White,
                GameStatus::InProgress,
                None,
                None,
                "2026-11-01T09:00:00",
                4,
            ),
        ]
    }

    #[test]
    fn empty_query_matches_everything() {
        let games = sample_games();
        assert!(games.iter().all(|g| matches(g, "")));
        assert!(games.iter().all(|g| matches(g, "   ")));
    }

    #[test]
    fn result_and_side_qualifiers() {
        let games = sample_games();
        let wins: Vec<i64> = games
            .iter()
            .filter(|g| matches(g, "result:win"))
            .map(|g| g.id)
            .collect();
        assert_eq!(wins, vec![1]);

        let losses: Vec<i64> = games
            .iter()
            .filter(|g| matches(g, "result:loss"))
            .map(|g| g.id)
            .collect();
        assert_eq!(losses, vec![2]);

        let black: Vec<i64> = games
            .iter()
            .filter(|g| matches(g, "side:black"))
            .map(|g| g.id)
            .collect();
        assert_eq!(black, vec![1, 3]);
    }

    #[test]
    fn status_moves_and_date_qualifiers() {
        let games = sample_games();
        let long: Vec<i64> = games
            .iter()
            .filter(|g| matches(g, "moves:>60"))
            .map(|g| g.id)
            .collect();
        assert_eq!(long, vec![1, 2]);

        let range: Vec<i64> = games
            .iter()
            .filter(|g| matches(g, "moves:10..64"))
            .map(|g| g.id)
            .collect();
        assert_eq!(range, vec![1, 3]);

        let november: Vec<i64> = games
            .iter()
            .filter(|g| matches(g, "date:2026-11 status:in_progress"))
            .map(|g| g.id)
            .collect();
        assert_eq!(november, vec![4]);
    }

    #[test]
    fn engine_quotes_and_free_text() {
        let games = sample_games();
        let quoted: Vec<i64> = games
            .iter()
            .filter(|g| matches(g, "engine:\"YaneuraOu\" result:win"))
            .map(|g| g.id)
            .collect();
        assert_eq!(quoted, vec![1]);

        let no_engine: Vec<i64> = games
            .iter()
            .filter(|g| matches(g, "engine:none"))
            .map(|g| g.id)
            .collect();
        assert_eq!(no_engine, vec![4]);

        let free: Vec<i64> = games
            .iter()
            .filter(|g| matches(g, "yaneurao checkmate"))
            .map(|g| g.id)
            .collect();
        assert_eq!(free, vec![2]);
    }

    #[test]
    fn unknown_qualifier_is_treated_as_text() {
        let games = sample_games();
        let result: Vec<i64> = games
            .iter()
            .filter(|g| matches(g, "result:bogus"))
            .map(|g| g.id)
            .collect();
        assert!(result.is_empty());
        let literal: Vec<i64> = games
            .iter()
            .filter(|g| matches(g, "foo:bar"))
            .map(|g| g.id)
            .collect();
        assert!(literal.is_empty());
    }
}
