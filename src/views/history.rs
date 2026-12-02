use crate::auth::is_authenticated;
use crate::models::{EloSnapshot, Match, Player, PlayerKind};
use crate::views::layout::{base, render_elo_delta, render_participation, AuthState};
use crate::{db, AppState};
use axum::{
    extract::State,
    response::{Html, IntoResponse},
};
use axum_extra::extract::cookie::CookieJar;
use maud::{html, Markup};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

fn last_match_player_ids(matches_chrono: &[&Match]) -> HashSet<i32> {
    matches_chrono
        .last()
        .map(|m| {
            m.team_a
                .iter()
                .chain(m.team_b.iter())
                .copied()
                .collect::<HashSet<_>>()
        })
        .unwrap_or_default()
}

/// Build Elo timeline from matches for each player
fn build_elo_timeline(matches: &[Match], players: &[Player]) -> serde_json::Value {
    // Matches are ordered newest first, reverse for chronological
    let matches_chrono: Vec<_> = matches.iter().rev().collect();
    let labels: Vec<String> = matches_chrono
        .iter()
        .map(|m| m.played_at.format("%Y-%m-%d").to_string())
        .collect();
    let last_match_player_ids = last_match_player_ids(&matches_chrono);
    let player_ids: HashSet<i32> = players.iter().map(|p| p.id).collect();

    // Track Elo points per player, aligned to the global match-date label list.
    // Key by player ID so chart data remains stable even if names collide.
    let mut player_history: HashMap<i32, Vec<Option<f32>>> = HashMap::new();

    // Calculate starting Elo for each player by working backwards
    let mut starting_elo: HashMap<i32, f32> = players.iter().map(|p| (p.id, p.elo)).collect();

    // Subtract all deltas (effective = delta * participation) to get starting Elo
    for m in matches {
        let snapshot: HashMap<i32, EloSnapshot> =
            serde_json::from_value(m.elo_snapshot.clone()).unwrap_or_default();
        for (player_id, change) in &snapshot {
            if let Some(elo) = starting_elo.get_mut(player_id) {
                let effective_delta = change.delta * change.participation;
                *elo -= effective_delta;
            }
        }
    }

    for (match_index, m) in matches_chrono.iter().enumerate() {
        let snapshot: HashMap<i32, EloSnapshot> =
            serde_json::from_value(m.elo_snapshot.clone()).unwrap_or_default();

        // Update Elo for players in this match (using effective delta)
        for (player_id, change) in &snapshot {
            let effective_delta = change.delta * change.participation;
            let new_elo = change.before + effective_delta;
            if player_ids.contains(player_id) {
                let history = player_history
                    .entry(*player_id)
                    .or_insert_with(|| vec![None; labels.len()]);
                history[match_index] = Some(new_elo);
            }
        }
    }

    // Convert to chart.js format
    let mut datasets: Vec<serde_json::Value> = Vec::new();
    let colors = [
        "#3498db", "#e74c3c", "#2ecc71", "#9b59b6", "#f39c12", "#1abc9c", "#e67e22", "#34495e",
        "#16a085", "#c0392b", "#8e44ad", "#27ae60", "#d35400", "#2980b9", "#f1c40f", "#7f8c8d",
        "#95a5a6", "#d63031", "#00b894", "#0984e3", "#6c5ce7", "#fd79a8",
    ];

    // Placeholders get no line: their Elo never changes
    let charted = players.iter().filter(|p| p.kind != PlayerKind::Placeholder);
    for (i, player) in charted.enumerate() {
        if let Some(history) = player_history.get(&player.id) {
            let in_last_match = last_match_player_ids.contains(&player.id);
            let color = colors[i % colors.len()];
            datasets.push(json!({
                "label": player.name,
                "data": history,
                "borderColor": color,
                "backgroundColor": color,
                "fill": false,
                "hiddenByDefaultGuest": player.kind == PlayerKind::Guest && !in_last_match,
                "inLastMatch": in_last_match,
                "spanGaps": true,
                "tension": 0.1
            }));
        }
    }

    json!({
        "labels": labels,
        "datasets": datasets,
    })
}

/// History page - match history
pub async fn page(State(state): State<Arc<AppState>>, jar: CookieJar) -> impl IntoResponse {
    let matches = db::get_all_matches(&state.db).await.unwrap_or_default();
    let players = db::get_all_players(&state.db).await.unwrap_or_default();
    let auth = AuthState::new(
        state.auth_password.is_some(),
        is_authenticated(&jar, &state),
    );

    // Build player ID → name map for display
    let player_names: HashMap<i32, String> =
        players.iter().map(|p| (p.id, p.name.clone())).collect();

    let chart_data = build_elo_timeline(&matches, &players);
    let chart_data_json = serde_json::to_string(&chart_data).unwrap_or_else(|_| "{}".to_string());

    let content = html! {
        h2 { "Match History" }

        // Elo evolution graph
        @if !matches.is_empty() {
            h3 { "Elo Evolution" }
            div class="chart-container" {
                canvas id="elo-chart" {}
            }
            div style="display: flex; flex-wrap: wrap; gap: 1rem; margin-top: 0.5rem; margin-bottom: 1rem;" {
                label style="display: inline-flex; align-items: center; gap: 0.5rem; margin: 0;" {
                    input id="toggle-last-match-only" type="checkbox" checked;
                    "Only show last match players"
                }
                label style="display: inline-flex; align-items: center; gap: 0.5rem; margin: 0;" {
                    input id="toggle-old-guests" type="checkbox";
                    "Show older guests"
                }
            }

            script src="https://cdn.jsdelivr.net/npm/chart.js" {}
            script {
                (maud::PreEscaped(format!(r#"
                    const fullChartData = {chart_data};
                    function visibleDatasets(showOlderGuests, lastMatchOnly) {{
                        return fullChartData.datasets.filter(dataset => {{
                            if (!showOlderGuests && dataset.hiddenByDefaultGuest) {{
                                return false;
                            }}
                            if (lastMatchOnly && !dataset.inLastMatch) {{
                                return false;
                            }}
                            return true;
                        }});
                    }}

                    const ctx = document.getElementById('elo-chart').getContext('2d');
                    const oldGuestsToggle = document.getElementById('toggle-old-guests');
                    const lastMatchOnlyToggle = document.getElementById('toggle-last-match-only');
                    const chart = new Chart(ctx, {{
                        type: 'line',
                        data: {{
                            labels: fullChartData.labels,
                            datasets: visibleDatasets(false, true),
                        }},
                        options: {{
                            responsive: true,
                            maintainAspectRatio: false,
                            plugins: {{
                                legend: {{
                                    position: 'bottom',
                                    labels: {{
                                        usePointStyle: true,
                                        padding: 15
                                    }},
                                    onClick: function(e, legendItem, legend) {{
                                        const index = legendItem.datasetIndex;
                                        const ci = legend.chart;
                                        const meta = ci.getDatasetMeta(index);
                                        meta.hidden = meta.hidden === null ? !ci.data.datasets[index].hidden : null;
                                        ci.update();
                                    }}
                                }},
                                tooltip: {{
                                    mode: 'index',
                                    intersect: false
                                }}
                            }},
                            scales: {{
                                x: {{
                                    type: 'category',
                                    title: {{
                                        display: true,
                                        text: 'Match Date'
                                    }}
                                }},
                                y: {{
                                    title: {{
                                        display: true,
                                        text: 'Elo Rating'
                                    }}
                                }}
                            }},
                            interaction: {{
                                mode: 'nearest',
                                axis: 'x',
                                intersect: false
                            }}
                        }}
                    }});

                    function updateDatasetVisibility() {{
                        chart.data.datasets = visibleDatasets(
                            oldGuestsToggle.checked,
                            lastMatchOnlyToggle.checked,
                        );
                        chart.update();
                    }}

                    oldGuestsToggle.addEventListener('change', updateDatasetVisibility);
                    lastMatchOnlyToggle.addEventListener('change', updateDatasetVisibility);
                "#, chart_data = chart_data_json)))
            }

            hr;
        }

        // Match log
        h3 { "Match Log" }
        @if matches.is_empty() {
            p { "No matches recorded yet." }
        } @else {
            @for m in &matches {
                (render_match(m, &player_names))
            }
        }
    };

    Html(base("History", "history", &auth, content).into_string())
}

/// Render a single match as a collapsible card
fn render_match(m: &Match, player_names: &HashMap<i32, String>) -> Markup {
    let result_text = if m.score_a > m.score_b {
        "Team A wins"
    } else if m.score_b > m.score_a {
        "Team B wins"
    } else {
        "Draw"
    };

    // Parse Elo snapshot (ID-keyed format)
    let snapshot: HashMap<i32, EloSnapshot> =
        serde_json::from_value(m.elo_snapshot.clone()).unwrap_or_default();

    html! {
        details {
            summary {
                strong { (m.played_at.format("%Y-%m-%d")) }
                " - "
                (m.score_a) " : " (m.score_b)
                " (" (result_text) ")"
            }

            div class="team-grid" {
                // Team A
                div {
                    h4 { "Team A" }
                    ul class="player-list" {
                        @for player_id in &m.team_a {
                            @let name = player_names.get(player_id).map(|s| s.as_str()).unwrap_or("Unknown");
                            li {
                                (name)
                                @if let Some(change) = snapshot.get(player_id) {
                                    " "
                                    @let effective_delta = change.delta * change.participation;
                                    (render_elo_delta(effective_delta))
                                    (render_participation(change.participation))
                                }
                            }
                        }
                    }
                }

                // Team B
                div {
                    h4 { "Team B" }
                    ul class="player-list" {
                        @for player_id in &m.team_b {
                            @let name = player_names.get(player_id).map(|s| s.as_str()).unwrap_or("Unknown");
                            li {
                                (name)
                                @if let Some(change) = snapshot.get(player_id) {
                                    " "
                                    @let effective_delta = change.delta * change.participation;
                                    (render_elo_delta(effective_delta))
                                    (render_participation(change.participation))
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::build_elo_timeline;
    use crate::models::{Match, Player, PlayerKind};
    use chrono::{NaiveDate, Utc};
    use serde_json::json;

    #[test]
    fn old_guests_are_hidden_and_placeholders_left_out() {
        let players = vec![
            Player {
                id: 1,
                name: "Alice".to_string(),
                elo: 1220.0,
                tags: String::new(),
                kind: PlayerKind::Guest,
                aliases: vec![],
                matches_played: 1,
                created_at: Utc::now(),
            },
            Player {
                id: 2,
                name: "Bob".to_string(),
                elo: 1210.0,
                tags: String::new(),
                kind: PlayerKind::Guest,
                aliases: vec![],
                matches_played: 2,
                created_at: Utc::now(),
            },
            Player {
                id: 3,
                name: "_Orlikfy".to_string(),
                elo: 1200.0,
                tags: String::new(),
                kind: PlayerKind::Placeholder,
                aliases: vec![],
                matches_played: 1,
                created_at: Utc::now(),
            },
        ];

        let matches = vec![
            Match {
                id: 2,
                played_at: NaiveDate::from_ymd_opt(2026, 1, 14).unwrap(),
                team_a: vec![2, 3],
                team_b: vec![],
                score_a: 1,
                score_b: 0,
                elo_snapshot: json!({
                    "2": {"before": 1200.0, "delta": 10.0},
                    "3": {"before": 1200.0, "delta": 0.0},
                }),
                created_at: Utc::now(),
            },
            Match {
                id: 1,
                played_at: NaiveDate::from_ymd_opt(2025, 12, 17).unwrap(),
                team_a: vec![1, 2],
                team_b: vec![],
                score_a: 1,
                score_b: 0,
                elo_snapshot: json!({
                    "1": {"before": 1200.0, "delta": 20.0},
                    "2": {"before": 1200.0, "delta": 0.0},
                }),
                created_at: Utc::now(),
            },
        ];

        let chart = build_elo_timeline(&matches, &players);
        let datasets = chart["datasets"].as_array().unwrap();

        let alice = datasets.iter().find(|d| d["label"] == "Alice").unwrap();
        let bob = datasets.iter().find(|d| d["label"] == "Bob").unwrap();

        assert_eq!(datasets.len(), 2, "the placeholder gets no line");
        assert_eq!(alice["hiddenByDefaultGuest"], json!(true));
        assert_eq!(bob["hiddenByDefaultGuest"], json!(false));
        assert_eq!(alice["inLastMatch"], json!(false));
        assert_eq!(bob["inLastMatch"], json!(true));
    }

    #[test]
    fn chart_uses_global_chronological_labels() {
        let players = vec![
            Player {
                id: 1,
                name: "Alice".to_string(),
                elo: 1220.0,
                tags: String::new(),
                kind: PlayerKind::Regular,
                aliases: vec![],
                matches_played: 1,
                created_at: Utc::now(),
            },
            Player {
                id: 2,
                name: "Bob".to_string(),
                elo: 1210.0,
                tags: String::new(),
                kind: PlayerKind::Regular,
                aliases: vec![],
                matches_played: 2,
                created_at: Utc::now(),
            },
        ];

        // Newest-first, matching db::get_all_matches.
        let matches = vec![
            Match {
                id: 2,
                played_at: NaiveDate::from_ymd_opt(2026, 1, 14).unwrap(),
                team_a: vec![1, 2],
                team_b: vec![],
                score_a: 1,
                score_b: 0,
                elo_snapshot: json!({
                    "2": {"before": 1200.0, "delta": 10.0},
                }),
                created_at: Utc::now(),
            },
            Match {
                id: 1,
                played_at: NaiveDate::from_ymd_opt(2025, 12, 17).unwrap(),
                team_a: vec![2],
                team_b: vec![],
                score_a: 1,
                score_b: 0,
                elo_snapshot: json!({
                    "1": {"before": 1200.0, "delta": 20.0},
                    "2": {"before": 1200.0, "delta": 0.0},
                }),
                created_at: Utc::now(),
            },
        ];

        let chart = build_elo_timeline(&matches, &players);

        assert_eq!(
            chart["labels"],
            json!(["2025-12-17", "2026-01-14"]),
            "labels should stay globally chronological"
        );

        let datasets = chart["datasets"].as_array().unwrap();
        let alice = datasets.iter().find(|d| d["label"] == "Alice").unwrap();
        assert_eq!(alice["data"], json!([1220.0, null]));
    }
}
