# Football Manager

A web app for organizing pickup football games. Balances teams fairly and tracks player skill over time.

## Tech Stack

- **Backend**: Rust + Axum
- **Hosting**: Render.com
- **Database**: Neon (serverless PostgreSQL)
- **Templating**: Maud (compile-time HTML)
- **Interactivity**: htmx
- **Styling**: PicoCSS

## How It Works

1. **Before the game**: Paste the group chat's sign-up list to check in who's playing today
2. **Team generation**: The app splits players into two balanced teams
3. **After the game**: Enter the score, and everyone's rating updates

## Features

### Sign-up List

On the Teams page, paste the sign-up list from the group chat (one player per line, numbered or not). The app checks in the players it names and unchecks everyone else. Each line matches, in order:

1. A player with the same name or alias ("Adrian Bielak", "Kuba" → Jakub Gwarda)
2. First name or a one-word alias, plus the start of the surname ("Mateusz S" → Mateusz Siudek, "Kuba G" → Jakub Gwarda)
3. First name alone ("Mateusz")
4. A one-word roster name the line starts with ("Filip Madej" → Filip)

When several players fit a line, the app picks the one who played the most of the last 20 matches, then the most games overall (regulars write only their first name). It highlights the line as a guess, with a dropdown to pick someone else or "not playing". Rule 4 is always a guess, since the surname isn't checked.

Case, Polish diacritics, and notes in parentheses don't matter. In a numbered list, lines without a number (like the sender's name) are skipped. Names not on the roster can be added to it, as a guest by default or as a regular (without notes like "(Orlikfy)"), or covered by a placeholder. Only the first 14 players are checked; the rest show as reserves.

The check-in list hides guests unless they're checked; turn on "Show guests" to see them all.

### Player Roles

Each player can have tags describing their style:

| Tag           | What it means                              | Weight |
| ------------- | ------------------------------------------ | ------ |
| **PLAYMAKER** | Good at passing, vision, controls the ball | 50     |
| **RUNNER**    | High stamina, covers a lot of ground       | 40     |
| **DEF**       | Solid defender                             | 20     |
| **ATK**       | Finisher, good at scoring                  | 10     |
| **GK**        | Goalkeeper (special handling)              | -      |

### Player Kinds

Each player is one of:

| Kind            | What it means                                                       |
| --------------- | ------------------------------------------------------------------- |
| **regular**     | Part of the group                                                   |
| **guest**       | From outside the group (e.g. via Orlikfy); left out of the Elo chart unless they played the last match |
| **placeholder** | Stand-in for an unknown player: always rated 1200, never gains or loses Elo, no chart line |

A placeholder counts as a 1200 player when balancing teams and when computing everyone else's Elo change.

On the Roster page, **Edit** changes a player's name, aliases, kind and tags. Aliases are other names a player signs up under ("Kuba" for Jakub Gwarda, "Seba" for Sebastian Cebula).

### Team Balancing

The app tries every possible way to split players into two teams and picks the "fairest" split.

**Cost function:**
```
player_tag_value = sum of their tag weights
cost = |avg_elo_A - avg_elo_B| + |team_tag_value_A - team_tag_value_B|
```

This balances both Elo and overall team "power". Multi-tag players (e.g., PLAYMAKER+RUNNER+DEF = 110) are naturally split between teams.

**GK handling:**
- 2 GKs → force one to each team
- 1 GK → random assignment

### Elo Ratings

Everyone starts at 1200. Win and your rating goes up; lose and it goes down.

```
expected = 1 / (1 + 10^((opponent_elo - my_elo) / 400))
actual = 1 (win), 0.5 (draw), 0 (loss)
gd_multiplier = min(1 + (goal_diff - 1) × 0.5, 2.5)
K = 32

elo_change = K × gd_multiplier × (actual - expected)
```

### Injuries & Uneven Teams

When recording a match, you can set participation for each player (100%, 75%, 50%, 25%).

**Handicap system**: Short-handed teams get credit for overcoming the odds.
- Each missing "player-equivalent" = 100 Elo handicap adjustment
- Example: 6v7 means Team A has a 100 Elo disadvantage baked into expected score
- If they draw or win despite the handicap, they gain more Elo

**Partial credit**: Injured players receive proportional Elo changes.
- 50% participation = 50% of the Elo delta
- Example: Team wins (+16), but player left at halftime → they get +8

## Development

### Prerequisites

- Rust (stable)
- A PostgreSQL database (Neon free tier works)

### Setup

```bash
# Install cargo-watch for auto-reload
just setup

# Copy env file and add your DATABASE_URL
cp .env.example .env
```

### Run Locally

```bash
just run    # or: just r
```

### Commands

```bash
just run     # Run locally
just watch   # Run with auto-reload
just check   # Check + clippy
just test    # Run tests
just clean   # Clean build artifacts
```

## Authentication

Set `AUTH_PASSWORD` env var to protect the site. When set:
- Login form appears in the header
- Add/edit/delete players requires login
- Recording match results requires login
- Viewing pages is always allowed

If not set, the site runs without auth (useful for local dev).

## Deployment

Deployed on Render with Docker. Set these env vars:
- `DATABASE_URL` - Neon connection string
- `AUTH_PASSWORD` - Shared password for the site

## Project Structure

```
src/
├── main.rs       # Entry point, router
├── db.rs         # Database queries
├── signup.rs     # Sign-up list matching
├── models.rs     # Data structures
├── balance.rs    # Team balancing algorithm
├── elo.rs        # Elo calculations
└── views/
    ├── layout.rs     # Base HTML template
    ├── match_day.rs  # Check-in, team generation
    ├── roster.rs     # Player management
    ├── record.rs     # Record match results
    └── history.rs    # Match history
```
