//! Match a pasted sign-up list (one player per line, e.g. "3. Mateusz S") to roster players

use crate::models::{Player, PlayerKind, MAX_PLAYERS};
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};

/// How many past matches count as "recent" when ranking players who fit a line
pub const RECENT_MATCHES: i64 = 20;

/// How a sign-up line was resolved
#[derive(Debug, Clone, PartialEq)]
pub enum Resolution {
    /// Exactly one player fits the line
    Sure(i32),
    /// Several players fit: `player_id` has the most matches among those no other line claimed.
    /// `candidates` are the unclaimed ones, most-played first
    Guess {
        player_id: i32,
        candidates: Vec<i32>,
    },
    /// Nobody on the roster fits
    Unknown,
}

impl Resolution {
    pub fn player_id(&self) -> Option<i32> {
        match self {
            Resolution::Sure(id) | Resolution::Guess { player_id: id, .. } => Some(*id),
            Resolution::Unknown => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SignupLine {
    pub text: String,
    pub resolution: Resolution,
}

/// Resolve every line of a pasted sign-up list against the roster.
///
/// A player's aliases count as names ("Kuba"), and a one-word alias also goes with their
/// surname ("Kuba G"). A line fits a player with the same name, or else every player with its first name and a
/// surname starting with the rest of the line ("Mateusz S", "Mateusz"). Regulars write only
/// their first name, so when several fit, the guess is the one with the most `recent_games`
/// (games in the last few matches), then the most games overall. Placeholders never
/// match by name. A one-word roster name ("Filip") also fits a line starting with it ("Filip
/// Madej"), but only as a guess: the surname isn't checked. In a numbered or bulleted list,
/// lines without a number or bullet are noise around it (the sender's name, "Rezerwa:") and
/// are skipped.
pub fn resolve(
    list: &str,
    players: &[Player],
    recent_games: &HashMap<i32, i64>,
) -> Vec<SignupLine> {
    let roster: Vec<(&Player, String)> = players
        .iter()
        .filter(|p| p.kind != PlayerKind::Placeholder)
        .flat_map(|p| signup_names(p).into_iter().map(move |name| (p, name)))
        .collect();

    let list_lines: Vec<(bool, String)> = list.lines().filter_map(parse_list_line).collect();
    let is_marked_list = list_lines.iter().any(|(marked, _)| *marked);
    let lines: Vec<(String, Fits)> = list_lines
        .into_iter()
        .filter(|(marked, _)| *marked || !is_marked_list)
        .map(|(_, text)| {
            let fits = fitting_players(&normalize(&text), &roster, recent_games);
            (text, fits)
        })
        .collect();

    // Lines only one player surely fits claim them first, so guesses go to someone else
    let mut claimed: HashSet<i32> = lines
        .iter()
        .filter_map(|(_, fits)| match fits.ids.as_slice() {
            [id] if fits.sure => Some(*id),
            _ => None,
        })
        .collect();

    lines
        .into_iter()
        .map(|(text, fits)| {
            let resolution = match fits.ids.as_slice() {
                [] => Resolution::Unknown,
                [id] if fits.sure => Resolution::Sure(*id),
                _ => {
                    let candidates: Vec<i32> = fits
                        .ids
                        .into_iter()
                        .filter(|id| !claimed.contains(id))
                        .collect();
                    match candidates.first() {
                        Some(&player_id) => {
                            claimed.insert(player_id);
                            Resolution::Guess {
                                player_id,
                                candidates,
                            }
                        }
                        None => Resolution::Unknown,
                    }
                }
            };
            SignupLine { text, resolution }
        })
        .collect()
}

/// Players to check in: everyone the lines resolved to, in list order, up to MAX_PLAYERS.
/// Later ones are reserves
pub fn checked_ids(lines: &[SignupLine]) -> Vec<i32> {
    let mut ids = Vec::new();
    for id in lines.iter().filter_map(|l| l.resolution.player_id()) {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids.truncate(MAX_PLAYERS);
    ids
}

/// Players a line fits, most recently active first
struct Fits {
    ids: Vec<i32>,
    /// A single fit is certain: the line names them, not just their one-word name's first word
    sure: bool,
}

/// Players a normalized line fits: same name if any, else first name plus surname prefix,
/// else a one-word roster name equal to the line's first word
fn fitting_players(
    line: &str,
    roster: &[(&Player, String)],
    recent_games: &HashMap<i32, i64>,
) -> Fits {
    let (first, rest) = line.split_once(' ').unwrap_or((line, ""));
    let fitting = |fits: &dyn Fn(&str) -> bool| -> Vec<&Player> {
        roster
            .iter()
            .filter(|(_, name)| fits(name))
            .map(|(p, _)| *p)
            .collect()
    };

    let mut sure = true;
    let mut players = fitting(&|name| name == line);
    if players.is_empty() {
        players = fitting(&|name| {
            let (f, r) = name.split_once(' ').unwrap_or((name, ""));
            f == first && r.starts_with(rest)
        });
    }
    if players.is_empty() {
        sure = false;
        players = fitting(&|name| name == first);
    }

    players.sort_by_key(|p| {
        let recent = recent_games.get(&p.id).copied().unwrap_or(0);
        (Reverse(recent), Reverse(p.matches_played), p.id)
    });
    // A player can fit through several of their names
    players.dedup_by_key(|p| p.id);
    Fits {
        ids: players.into_iter().map(|p| p.id).collect(),
        sure,
    }
}

/// Every name a player can sign up under, normalized: their name, their aliases, and each
/// one-word alias with their surname ("Kuba" → "kuba gwarda")
fn signup_names(player: &Player) -> Vec<String> {
    let name = normalize(&player.name);
    let surname = name.split_once(' ').map(|(_, surname)| surname.to_string());
    let mut names = vec![name];
    for alias in player.aliases.iter().map(|a| normalize(a)) {
        if alias.is_empty() {
            continue;
        }
        if let (Some(surname), false) = (&surname, alias.contains(' ')) {
            names.push(format!("{alias} {surname}"));
        }
        names.push(alias);
    }
    names
}

/// Whether a list line starts with "3.", "3)", "-", "*" or "•", and the player part after it.
/// None for blank lines
fn parse_list_line(line: &str) -> Option<(bool, String)> {
    let line = line.trim();
    let after_number = line.trim_start_matches(|c: char| c.is_ascii_digit());
    let rest = if after_number.len() < line.len() {
        after_number
            .strip_prefix(['.', ')'])
            .unwrap_or(after_number)
    } else {
        line.strip_prefix(['-', '*', '•']).unwrap_or(line)
    };
    let marked = rest.len() < line.len();
    let rest = rest.trim();
    (!rest.is_empty()).then(|| (marked, rest.to_string()))
}

/// The text without "(notes)": "Ma Her (Orlikfy)" → "Ma Her"
pub fn without_notes(s: &str) -> String {
    let mut out = String::new();
    let mut note_depth = 0;
    for c in s.chars() {
        match c {
            '(' => note_depth += 1,
            ')' => note_depth = (note_depth - 1).max(0),
            _ if note_depth > 0 => {}
            c => out.push(c),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Lowercase, without Polish diacritics, "(notes)" or punctuation
fn normalize(s: &str) -> String {
    let mut out = String::new();
    for c in without_notes(s).chars().flat_map(char::to_lowercase) {
        match c {
            'ą' => out.push('a'),
            'ć' => out.push('c'),
            'ę' => out.push('e'),
            'ł' => out.push('l'),
            'ń' => out.push('n'),
            'ó' => out.push('o'),
            'ś' => out.push('s'),
            'ź' | 'ż' => out.push('z'),
            c if c.is_alphanumeric() => out.push(c),
            _ => out.push(' '),
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;

    fn player(id: i32, name: &str, matches_played: i32) -> Player {
        Player {
            id,
            name: name.to_string(),
            elo: 1200.0,
            tags: String::new(),
            kind: PlayerKind::Regular,
            aliases: vec![],
            matches_played,
            created_at: Utc::now(),
        }
    }

    /// The production roster's players for the 2026-12 sign-up list (names and match counts)
    fn roster() -> Vec<Player> {
        [
            ("Adrian Kurtyka", 35),
            ("Adrian Pallasch", 9),
            ("Adrian Bielak", 4),
            ("Fero", 24),
            ("Filip", 24),
            ("Kuba", 35),
            ("Jakub Jasinski", 1),
            ("Janusz Gołdas", 3),
            ("Kacper Jackiewicz", 5),
            ("Kacper Gugola", 0),
            ("Kamil Bozek", 26),
            ("Kamil Socha", 1),
            ("Konrad Sobczyk", 22),
            ("Marcin Chojnacki", 26),
            ("Marcin Lorek", 2),
            ("Mateusz Kasprzycki", 21),
            ("Mateusz Dzierzak", 4),
            ("Mateusz Siudek", 2),
            ("Mateusz Muszarski (FB)", 1),
            ("Michał Sobczyk", 31),
            ("Mikele", 35),
            ("Patryk Godula", 11),
            ("Patryk Pasternak", 5),
        ]
        .iter()
        .enumerate()
        .map(|(i, (name, matches))| player(i as i32 + 1, name, *matches))
        .collect()
    }

    fn resolved_names(list: &str, players: &[Player]) -> Vec<String> {
        resolve(list, players, &HashMap::new())
            .iter()
            .map(|line| match line.resolution.player_id() {
                Some(id) => players.iter().find(|p| p.id == id).unwrap().name.clone(),
                None => "?".to_string(),
            })
            .collect()
    }

    #[test]
    fn real_signup_list_resolves_to_the_hand_picked_players() {
        // Copied with the sender's name above the list
        let list =
            "Jakub\n1. Michał\n2. Janusz\n3. Mateusz S\n4. Kacper G\n5. Adrian Bielak\n6. Filip\n\
                    7. Mikele\n8. Kamil Socha\n9. Marcin Lorek\n10. Konrad\n11. Patryk P\n\
                    12. Fero\n13. Mateusz\n14. Kuba";

        assert_eq!(
            resolved_names(list, &roster()),
            [
                "Michał Sobczyk",
                "Janusz Gołdas",
                "Mateusz Siudek",
                "Kacper Gugola",
                "Adrian Bielak",
                "Filip",
                "Mikele",
                "Kamil Socha",
                "Marcin Lorek",
                "Konrad Sobczyk",
                "Patryk Pasternak",
                "Fero",
                "Mateusz Kasprzycki",
                "Kuba",
            ]
        );
    }

    #[test]
    fn several_fits_are_guesses_that_skip_claimed_players() {
        let lines = resolve("Mateusz\nMateusz\nMateusz K", &roster(), &HashMap::new());

        // "Mateusz K" claims Kasprzycki, so the bare "Mateusz" lines get the next most-played
        assert_eq!(
            lines[0].resolution,
            Resolution::Guess {
                player_id: 17,
                candidates: vec![17, 18, 19]
            }
        );
        assert_eq!(
            lines[1].resolution,
            Resolution::Guess {
                player_id: 18,
                candidates: vec![18, 19]
            }
        );
        assert_eq!(lines[2].resolution, Resolution::Sure(16));
    }

    #[test]
    fn recent_games_outrank_games_overall() {
        // Godula has more games overall, Pasternak is the Patryk who plays now
        let recent_games = HashMap::from([(22, 3), (23, 8)]);
        let lines = resolve("1. Patryk", &roster(), &recent_games);
        assert_eq!(
            lines[0].resolution,
            Resolution::Guess {
                player_id: 23,
                candidates: vec![23, 22]
            }
        );
    }

    #[test]
    fn a_one_word_name_fits_longer_lines_only_as_a_guess() {
        let lines = resolve("Filip Madej\nKuba Jasinski", &roster(), &HashMap::new());
        assert_eq!(
            lines[0].resolution,
            Resolution::Guess {
                player_id: 5,
                candidates: vec![5]
            }
        );
        // Not Jakub Jasinski: "Kuba" isn't his name on the roster, so the line is a guess for Kuba
        assert_eq!(
            lines[1].resolution,
            Resolution::Guess {
                player_id: 6,
                candidates: vec![6]
            }
        );
    }

    #[test]
    fn aliases_fit_like_names_and_go_with_the_surname() {
        let mut players = roster();
        players[5] = Player {
            name: "Jakub Gwarda".to_string(),
            aliases: vec!["Kuba".to_string()],
            ..players[5].clone()
        };

        let lines = resolve("1. Kuba\n2. Kuba G\n3. Jakub", &players, &HashMap::new());

        assert_eq!(lines[0].resolution, Resolution::Sure(6));
        assert_eq!(lines[1].resolution, Resolution::Sure(6));
        // Gwarda is claimed, so a bare "Jakub" goes to the other Jakub
        assert_eq!(
            lines[2].resolution,
            Resolution::Guess {
                player_id: 7,
                candidates: vec![7]
            }
        );
    }

    #[test]
    fn lines_are_compared_without_case_diacritics_notes_or_markers() {
        let names = resolved_names(
            "- michal sobczyk\n• MATEUSZ MUSZARSKI\n3) Janusz Goldas (+1?)\n\n  \n4. Tomek",
            &roster(),
        );
        assert_eq!(
            names,
            [
                "Michał Sobczyk",
                "Mateusz Muszarski (FB)",
                "Janusz Gołdas",
                "?"
            ]
        );
    }

    #[test]
    fn placeholders_never_match_and_players_past_the_limit_are_reserves() {
        let mut players: Vec<Player> = (1..=16).map(|i| player(i, &format!("P{i}"), 0)).collect();
        players.push(Player {
            kind: PlayerKind::Placeholder,
            ..player(99, "_Orlikfy", 2)
        });
        let list: String = (1..=16).map(|i| format!("P{i}\n")).collect::<String>() + "_Orlikfy";

        let lines = resolve(&list, &players, &HashMap::new());

        assert_eq!(lines[16].resolution, Resolution::Unknown);
        assert_eq!(checked_ids(&lines), (1..=14).collect::<Vec<_>>());
    }
}
