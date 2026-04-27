---
description: Map implemented modules to implementation_recap.md
---

This workflow scans the codebase to detect implemented modules and updates the implementation_recap.md file with current status.

## Usage

Run this workflow on-demand to check the current implementation status of all modules:

```bash
python3 scripts/map_implementation_status.py
```

## What It Does

The workflow performs the following steps:

1. **Parses migration files** - Scans `migration/src/` to extract all database table definitions
2. **Detects implemented components** - For each entity, checks for:
   - Domain model (`src/domain/models/{entity}.rs`)
   - Repository trait (`src/domain/repositories/{entity}_repository.rs`)
   - Repository implementation (`src/infrastructure/database/sea_{entity}_repository.rs`)
   - Service (`src/services/{entity}_service.rs`)
   - DTOs (`src/api/dto/{entity}_dto.rs`)
   - Handler (`src/api/handlers/{entity}_handler.rs`)
   - Routes (checks `src/api/router.rs` for `{entity}_routes` function)
3. **Groups entities by module** - Organizes entities into logical modules as defined in implementation_recap.md
4. **Calculates module status** - Determines if each module is Complete, Partial, or Missing
5. **Updates implementation_recap.md** - Directly edits the markdown file with updated status

## Module Definitions

The workflow recognizes these modules and their entities:

- **Users & Roles**: users, roles, user_roles, tournament_admins
- **Tournaments**: tournaments
- **Communities & Players**: communities, players, player_pairs, player_registrations
- **Groups & Standings**: groups, group_members, group_standings, second_place_rankings
- **Courts**: courts
- **Phases, Rounds & Matches**: phases, rounds, matches, match_sets
- **Financial Ledger**: transaction_types, ledger_periods, transactions
- **Prizes**: prize_ranks

## Special Handling

Some entities are consolidated into parent entities:
- `user_roles` → handled in `user_repository`
- `tournament_admins` → handled in `user_repository`
- `group_members` → handled in `group_repository`

These consolidated entities don't require separate files and are considered implemented if their parent entity is fully implemented.

## Output

The workflow prints a detailed report showing:
- Tables found in migrations
- Component detection status for each entity
- Module grouping results
- Module status calculations
- Summary of complete/partial/missing modules

It then directly updates `docs/implementation_recap.md` with the new status.

## When to Run

Run this workflow:
- After completing implementation of a new module
- After making significant changes to existing modules
- Before presentations to verify current status
- On-demand to check implementation progress
