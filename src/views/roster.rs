use crate::auth::is_authenticated;
use crate::models::{NewPlayer, Player, PlayerKind, Tag};
use crate::views::layout::{base, render_tags, AuthState};
use crate::{db, AppState};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    response::{Html, IntoResponse},
};
use axum_extra::extract::{cookie::CookieJar, Form};
use maud::{html, Markup};
use std::sync::Arc;

/// Roster page - player management
pub async fn page(State(state): State<Arc<AppState>>, jar: CookieJar) -> impl IntoResponse {
    let players = db::get_all_players(&state.db).await.unwrap_or_default();
    let logged_in = is_authenticated(&jar, &state);
    let auth = AuthState::new(state.auth_password.is_some(), logged_in);

    let content = html! {
        h2 { "Roster Management" }

        // Add player form
        details open {
            summary { "Add New Player" }
            form hx-post="/api/players" hx-target="#player-list" hx-swap="innerHTML" hx-on--after-request="if(event.detail.successful) this.reset()" {
                div class="grid" {
                    input type="text" name="name" placeholder="Player name" required disabled[!logged_in];
                    input type="number" name="elo" placeholder="Starting Elo" value="1200" min="800" max="2000" disabled[!logged_in];
                    (kind_select(PlayerKind::Regular, !logged_in))
                }
                fieldset {
                    legend { "Tags" }
                    div class="checkbox-grid" {
                        (tag_checkboxes(&[], !logged_in))
                    }
                }
                button type="submit" disabled[!logged_in] hx-indicator="#add-spinner" {
                    "Add Player"
                    span id="add-spinner" class="htmx-indicator spinner" {}
                }
                @if !logged_in {
                    p class="secondary login-hint" { "Login to add players" }
                }
            }
        }

        hr;

        // Player list
        h3 { "Current Roster (" (players.len()) " players)" }
        div id="player-list" {
            (render_player_list(&players, logged_in))
        }
    };

    Html(base("Roster", "roster", &auth, content).into_string())
}

/// Dropdown of player kinds
fn kind_select(selected: PlayerKind, disabled: bool) -> Markup {
    html! {
        select name="kind" aria-label="Kind" disabled[disabled] {
            @for kind in PlayerKind::ALL {
                option value=(kind) selected[kind == selected] { (kind) }
            }
        }
    }
}

/// Checkbox per tag, checked for the tags in `selected`
fn tag_checkboxes(selected: &[Tag], disabled: bool) -> Markup {
    html! {
        @for tag in Tag::ALL {
            label {
                input type="checkbox" name="tags" value=(tag) checked[selected.contains(&tag)] disabled[disabled];
                (tag)
            }
        }
    }
}

/// Render the player list (used for full page and htmx updates)
fn render_player_list(players: &[Player], logged_in: bool) -> Markup {
    if players.is_empty() {
        return html! {
            p { "No players yet. Add your first player above!" }
        };
    }

    html! {
        div class="table-container" {
            table {
                thead {
                    tr {
                        th { "Name" }
                        th { "Elo" }
                        th { "Tags" }
                        th { "Matches" }
                        th { "Actions" }
                    }
                }
                tbody {
                    @for player in players {
                        (render_player_row(player, logged_in))
                    }
                }
            }
        }
    }
}

/// A roster row
fn render_player_row(player: &Player, logged_in: bool) -> Markup {
    html! {
        tr id=(format!("player-{}", player.id)) {
            td {
                (player.name)
                @if player.kind != PlayerKind::Regular {
                    span class="kind-badge" { (player.kind) }
                }
                @if !player.aliases.is_empty() {
                    br;
                    small class="secondary" { "aka " (player.aliases.join(", ")) }
                }
            }
            td { (format!("{:.0}", player.elo)) }
            td { (render_tags(&player.tags)) }
            td { (player.matches_played) }
            td {
                div class="row-actions" {
                    button
                        class="secondary outline"
                        hx-get=(format!("/api/players/{}/edit", player.id))
                        hx-target="closest tr"
                        hx-swap="outerHTML"
                        disabled[!logged_in]
                    {
                        "Edit"
                    }
                    button
                        class="secondary outline"
                        hx-delete=(format!("/api/players/{}", player.id))
                        hx-target="#player-list"
                        hx-swap="innerHTML"
                        hx-confirm=(format!("Delete {}?", player.name))
                        disabled[!logged_in]
                    {
                        "Delete"
                    }
                }
            }
        }
    }
}

/// A roster row with the player's name, aliases, kind and tags editable
fn render_player_edit_row(player: &Player, error: Option<&str>) -> Markup {
    html! {
        tr id=(format!("player-{}", player.id)) class="edit-row" {
            td {
                input type="text" name="name" value=(player.name) aria-label="Name";
                input type="text" name="aliases" value=(player.aliases.join(", ")) placeholder="Aliases, e.g. Kuba" aria-label="Aliases";
                (kind_select(player.kind, false))
                @if let Some(error) = error {
                    small class="error" { (error) }
                }
            }
            td { (format!("{:.0}", player.elo)) }
            td {
                div class="tag-checkboxes" {
                    (tag_checkboxes(&player.tags(), false))
                }
            }
            td { (player.matches_played) }
            td {
                div class="row-actions" {
                    button
                        hx-put=(format!("/api/players/{}", player.id))
                        hx-include="closest tr"
                        hx-target="closest tr"
                        hx-swap="outerHTML"
                    {
                        "Save"
                    }
                    button
                        class="secondary outline"
                        hx-get=(format!("/api/players/{}", player.id))
                        hx-target="closest tr"
                        hx-swap="outerHTML"
                    {
                        "Cancel"
                    }
                }
            }
        }
    }
}

/// Player row (htmx endpoint, used to cancel editing)
pub async fn player_row(
    State(state): State<Arc<AppState>>,
    jar: CookieJar,
    Path(id): Path<i32>,
) -> impl IntoResponse {
    match db::get_player(&state.db, id).await {
        Ok(Some(player)) => {
            let logged_in = is_authenticated(&jar, &state);
            Html(render_player_row(&player, logged_in).into_string()).into_response()
        }
        Ok(None) => (StatusCode::NOT_FOUND, "Player not found").into_response(),
        Err(e) => {
            tracing::error!("Failed to load player: {}", e);
            (StatusCode::INTERNAL_SERVER_ERROR, "Failed to load player").into_response()
        }
    }
}

/// Player row in editing mode (htmx endpoint)
pub async fn edit_player_row(
    State(state): State<Arc<AppState>>,
    jar: CookieJar,
    Path(id): Path<i32>,
) -> impl IntoResponse {
    if !is_authenticated(&jar, &state) {
        return crate::auth::unauthorized().into_response();
    }

    match db::get_player(&state.db, id).await {
        Ok(Some(player)) => {
            Html(render_player_edit_row(&player, None).into_string()).into_response()
        }
        Ok(None) => (StatusCode::NOT_FOUND, "Player not found").into_response(),
        Err(e) => {
            tracing::error!("Failed to load player: {}", e);
            (StatusCode::INTERNAL_SERVER_ERROR, "Failed to load player").into_response()
        }
    }
}

/// Create a new player (htmx endpoint)
pub async fn create_player(
    State(state): State<Arc<AppState>>,
    jar: CookieJar,
    Form(form): Form<NewPlayerForm>,
) -> impl IntoResponse {
    if !is_authenticated(&jar, &state) {
        return crate::auth::unauthorized().into_response();
    }

    // Combine tags from checkboxes
    let tags = form.tags.unwrap_or_default().join(",");

    let new_player = NewPlayer {
        name: form.name,
        elo: form.elo,
        tags: Some(tags),
        kind: form.kind,
    };

    match db::create_player(&state.db, &new_player).await {
        Ok(player) => {
            let players = db::get_all_players(&state.db).await.unwrap_or_default();
            Html(
                html! {
                    p class="success-message" { "Added " (player.name) "!" }
                    (render_player_list(&players, true))
                }
                .into_string(),
            )
            .into_response()
        }
        Err(e) => {
            tracing::error!("Failed to create player: {}", e);
            Html(
                html! {
                    p class="error" { "Failed to create player: name may already exist" }
                }
                .into_string(),
            )
            .into_response()
        }
    }
}

/// Form data for creating a player (with multiple tags as checkboxes)
#[derive(serde::Deserialize)]
pub struct NewPlayerForm {
    name: String,
    elo: Option<f32>,
    tags: Option<Vec<String>>,
    kind: PlayerKind,
}

/// Form data for editing a player (no checked boxes = no tags)
#[derive(serde::Deserialize)]
pub struct EditPlayerForm {
    name: String,
    /// Comma-separated
    aliases: String,
    kind: PlayerKind,
    tags: Option<Vec<String>>,
}

/// Update a player's name, aliases, kind and tags (htmx endpoint)
pub async fn update_player(
    State(state): State<Arc<AppState>>,
    jar: CookieJar,
    Path(id): Path<i32>,
    Form(form): Form<EditPlayerForm>,
) -> impl IntoResponse {
    if !is_authenticated(&jar, &state) {
        return crate::auth::unauthorized().into_response();
    }

    let player = match db::get_player(&state.db, id).await {
        Ok(Some(player)) => player,
        Ok(None) => return (StatusCode::NOT_FOUND, "Player not found").into_response(),
        Err(e) => {
            tracing::error!("Failed to load player: {}", e);
            return (StatusCode::INTERNAL_SERVER_ERROR, "Failed to load player").into_response();
        }
    };

    // On a rejected edit, the row stays in editing mode with what was submitted
    let submitted = Player {
        name: form.name.trim().to_string(),
        kind: form.kind,
        tags: form.tags.unwrap_or_default().join(","),
        aliases: parse_aliases(&form.aliases),
        ..player
    };
    let rejected =
        |error| Html(render_player_edit_row(&submitted, Some(error)).into_string()).into_response();

    if submitted.name.is_empty() {
        return rejected("Name can't be empty");
    }

    match db::update_player(
        &state.db,
        id,
        &submitted.name,
        submitted.kind,
        &submitted.tags,
        &submitted.aliases,
    )
    .await
    {
        Ok(Some(player)) => Html(render_player_row(&player, true).into_string()).into_response(),
        Ok(None) => (StatusCode::NOT_FOUND, "Player not found").into_response(),
        Err(e)
            if e.as_database_error()
                .is_some_and(|e| e.is_unique_violation()) =>
        {
            rejected("Name already taken")
        }
        Err(e) => {
            tracing::error!("Failed to update player: {}", e);
            (StatusCode::INTERNAL_SERVER_ERROR, "Failed to update player").into_response()
        }
    }
}

/// "Kuba, Kuba G" → ["Kuba", "Kuba G"], without blanks or repeats (ignoring case)
fn parse_aliases(aliases: &str) -> Vec<String> {
    let mut parsed: Vec<String> = Vec::new();
    for alias in aliases.split(',').map(str::trim) {
        if !alias.is_empty()
            && !parsed
                .iter()
                .any(|a| a.to_lowercase() == alias.to_lowercase())
        {
            parsed.push(alias.to_string());
        }
    }
    parsed
}

/// Delete a player (htmx endpoint)
pub async fn delete_player(
    State(state): State<Arc<AppState>>,
    jar: CookieJar,
    Path(id): Path<i32>,
) -> impl IntoResponse {
    if !is_authenticated(&jar, &state) {
        return crate::auth::unauthorized().into_response();
    }

    match db::delete_player(&state.db, id).await {
        Ok(true) => {
            let players = db::get_all_players(&state.db).await.unwrap_or_default();
            Html(render_player_list(&players, true).into_string()).into_response()
        }
        Ok(false) => (StatusCode::NOT_FOUND, "Player not found").into_response(),
        Err(e) => {
            tracing::error!("Failed to delete player: {}", e);
            (StatusCode::INTERNAL_SERVER_ERROR, "Failed to delete player").into_response()
        }
    }
}
