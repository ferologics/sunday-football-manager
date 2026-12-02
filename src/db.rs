use crate::models::{Match, NewPlayer, Player, PlayerKind, ELO_DEFAULT};
use sqlx::{Executor, PgPool, Postgres};
use std::collections::HashMap;

/// Get all players ordered by Elo (descending)
pub async fn get_all_players(pool: &PgPool) -> Result<Vec<Player>, sqlx::Error> {
    sqlx::query_as::<_, Player>(
        "SELECT id, name, elo, tags, kind, aliases, matches_played, created_at FROM players ORDER BY elo DESC",
    )
    .fetch_all(pool)
    .await
}

/// Get players by IDs
pub async fn get_players_by_ids(pool: &PgPool, ids: &[i32]) -> Result<Vec<Player>, sqlx::Error> {
    sqlx::query_as::<_, Player>(
        "SELECT id, name, elo, tags, kind, aliases, matches_played, created_at FROM players WHERE id = ANY($1)",
    )
    .bind(ids)
    .fetch_all(pool)
    .await
}

/// Create a new player
pub async fn create_player(pool: &PgPool, player: &NewPlayer) -> Result<Player, sqlx::Error> {
    let elo = match player.kind {
        PlayerKind::Placeholder => ELO_DEFAULT,
        _ => player.elo.unwrap_or(ELO_DEFAULT),
    };
    let tags = player.tags.as_deref().unwrap_or("");

    sqlx::query_as::<_, Player>(
        "INSERT INTO players (name, elo, tags, kind) VALUES ($1, $2, $3, $4)
         RETURNING id, name, elo, tags, kind, aliases, matches_played, created_at",
    )
    .bind(&player.name)
    .bind(elo)
    .bind(tags)
    .bind(player.kind)
    .fetch_one(pool)
    .await
}

/// Get a player by ID
pub async fn get_player(pool: &PgPool, id: i32) -> Result<Option<Player>, sqlx::Error> {
    sqlx::query_as::<_, Player>(
        "SELECT id, name, elo, tags, kind, aliases, matches_played, created_at FROM players WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

/// Update a player's name, kind, tags and aliases (a placeholder's Elo resets to ELO_DEFAULT)
pub async fn update_player(
    pool: &PgPool,
    id: i32,
    name: &str,
    kind: PlayerKind,
    tags: &str,
    aliases: &[String],
) -> Result<Option<Player>, sqlx::Error> {
    sqlx::query_as::<_, Player>(
        "UPDATE players
         SET name = $1, kind = $2, tags = $3, aliases = $6,
             elo = CASE WHEN $2 = 'placeholder' THEN $4 ELSE elo END
         WHERE id = $5
         RETURNING id, name, elo, tags, kind, aliases, matches_played, created_at",
    )
    .bind(name)
    .bind(kind)
    .bind(tags)
    .bind(ELO_DEFAULT)
    .bind(id)
    .bind(aliases)
    .fetch_optional(pool)
    .await
}

/// Update player Elo and match count after a match
pub async fn update_player_elo<'e, E>(executor: E, id: i32, new_elo: f32) -> Result<(), sqlx::Error>
where
    E: Executor<'e, Database = Postgres>,
{
    sqlx::query("UPDATE players SET elo = $1, matches_played = matches_played + 1 WHERE id = $2")
        .bind(new_elo)
        .bind(id)
        .execute(executor)
        .await?;
    Ok(())
}

/// Delete a player
pub async fn delete_player(pool: &PgPool, id: i32) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM players WHERE id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

/// How many of the last `last_n` matches each player played
pub async fn recent_games(pool: &PgPool, last_n: i64) -> Result<HashMap<i32, i64>, sqlx::Error> {
    let rows: Vec<(i32, i64)> = sqlx::query_as(
        "SELECT player_id, count(*) FROM (
             SELECT team_a || team_b AS ids FROM matches
             ORDER BY played_at DESC, created_at DESC LIMIT $1
         ) recent, unnest(recent.ids) AS player_id
         GROUP BY player_id",
    )
    .bind(last_n)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().collect())
}

/// Get all matches ordered by date (most recent first)
pub async fn get_all_matches(pool: &PgPool) -> Result<Vec<Match>, sqlx::Error> {
    sqlx::query_as::<_, Match>(
        "SELECT id, played_at, team_a, team_b, score_a, score_b, elo_snapshot, created_at
         FROM matches ORDER BY played_at DESC, created_at DESC",
    )
    .fetch_all(pool)
    .await
}

/// Create a new match record
pub async fn create_match<'e, E>(
    executor: E,
    team_a_ids: &[i32],
    team_b_ids: &[i32],
    score_a: i32,
    score_b: i32,
    elo_snapshot: serde_json::Value,
) -> Result<Match, sqlx::Error>
where
    E: Executor<'e, Database = Postgres>,
{
    sqlx::query_as::<_, Match>(
        "INSERT INTO matches (team_a, team_b, score_a, score_b, elo_snapshot)
         VALUES ($1, $2, $3, $4, $5)
         RETURNING id, played_at, team_a, team_b, score_a, score_b, elo_snapshot, created_at",
    )
    .bind(team_a_ids)
    .bind(team_b_ids)
    .bind(score_a)
    .bind(score_b)
    .bind(elo_snapshot)
    .fetch_one(executor)
    .await
}
