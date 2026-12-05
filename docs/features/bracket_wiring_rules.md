# Bracket Wiring Rules

This document explains how tournament brackets are wired together in the badminton tournament API. This information is essential for frontend developers implementing bracket visualization and for AI agents working with tournament data.

## Overview

When a bracket is generated via `POST /tournaments/{tournament_id}/brackets/generate`, the system creates a complete tournament structure where each match knows which match it advances to. This wiring is stored in the `next_match_id` and `next_match_slot` fields of each match.

## Data Structure

### Match Fields for Wiring

Each match returned from `GET /tournaments/{tournament_id}/matches` contains:

```json
{
  "id": "uuid",
  "next_match_id": "uuid|null",        // ID of the match the winner advances to
  "next_match_slot": "pair_a|pair_b|null",  // Which slot the winner occupies
  "round_id": {
    "id": "uuid",                      // Round ID
    "name": "string"                   // Round name (e.g., "Final", "Semifinal")
  }
}
```

Match payloads do not include round `sequence`. Fetch the relevant rounds (for example `GET /phases/{phase_id}/rounds`, or the minimized `/public/phases/{phase_id}/rounds` viewer variant) and build a round-ID-to-sequence map when ordering is needed.

### Round Sequencing

Bracket generation treats higher sequence numbers as later rounds:

- Lower sequence = earlier round (for example, Quarterfinal = 1, Semifinal = 2)
- Highest sequence in the championship progression = Final
- Winners advance from lower-sequence rounds toward higher-sequence rounds

Internally, generation sorts rounds in descending sequence so it can create the Final first and then wire earlier rounds back toward it.

## Wiring Algorithm

### Core Logic

1. **Round Ordering**: Rounds are sorted by `sequence` descending (Final first, then Semifinal, Quarterfinal, etc.)

2. **Match Pairing**: For each round, matches advance to the next round using this formula:
   - `target_match_idx = current_match_idx / 2`
   - `target_slot = current_match_idx % 2 == 0 ? "pair_a" : "pair_b"`

3. **Final Matches**: Matches in the final round have `next_match_id = null` and `next_match_slot = null`

The formula assumes adjacent round sizes are compatible with binary pairing (normally each earlier round has twice as many matches as the next round). Current generation does not validate malformed `match_count` combinations; incompatible inputs can leave non-final matches unwired or map multiple feeders to the same slot. Treat valid binary round sizing as an input contract until explicit validation or bye semantics are decided.

### Step-by-Step Example

For an 8-player bracket (Quarterfinal → Semifinal → Final):

```
Round 1 (Quarterfinal): 4 matches (indices 0,1,2,3)
Round 2 (Semifinal):    2 matches (indices 0,1)
Round 3 (Final):        1 match  (index 0)
```

Wiring calculations:
- QF Match 0 → SF Match 0, slot "pair_a" (0/2=0, 0%2=0)
- QF Match 1 → SF Match 0, slot "pair_b" (1/2=0, 1%2=1)
- QF Match 2 → SF Match 1, slot "pair_a" (2/2=1, 2%2=0)
- QF Match 3 → SF Match 1, slot "pair_b" (3/2=1, 3%2=1)
- SF Match 0 → Final Match 0, slot "pair_a" (0/2=0, 0%2=0)
- SF Match 1 → Final Match 0, slot "pair_b" (1/2=0, 1%2=1)
- Final Match 0 → null (no next match)

## Frontend Implementation Guide

### Building the Bracket Tree

1. **Fetch matches**: `GET /tournaments/{tournament_id}/matches`
2. **Fetch rounds**: `GET /phases/{phase_id}/rounds` for each relevant phase and map `round.id` to `sequence`
3. **Group by round**: Sort matches by the mapped round sequence ascending for earliest-to-final display order
4. **Build connections**: Use `next_match_id` to create parent-child relationships
5. **Layout visualization**: Position rounds horizontally with matches flowing left to right

### Pseudocode for Bracket Construction

```javascript
function buildBracket(matches, rounds) {
  // Round records come from the rounds endpoints and contain id/name/sequence.
  const roundById = new Map(rounds.map(round => [round.id, round]));

  // Group matches by round sequence using the lookup map.
  const matchesBySequence = {};
  matches.forEach(match => {
    const round = roundById.get(match.round_id.id);
    if (!round) return;
    if (!matchesBySequence[round.sequence]) matchesBySequence[round.sequence] = [];
    matchesBySequence[round.sequence].push(match);
  });

  // Sort rounds by sequence ascending for earliest-to-final display order.
  const sortedSequences = Object.keys(matchesBySequence)
    .map(seq => parseInt(seq))
    .sort((a, b) => a - b);

  // Build bracket structure.
  return sortedSequences.map(sequence => {
    const roundMatches = matchesBySequence[sequence];
    return {
      name: roundMatches[0].round_id.name,
      sequence,
      matches: roundMatches.map(match => ({
        id: match.id,
        nextMatchId: match.next_match_id,
        nextSlot: match.next_match_slot,
        // ... other match data
      }))
    };
  });
}
```

### Visual Layout Tips

- **Round spacing**: Each round should be positioned horizontally with consistent spacing
- **Match alignment**: Matches should align vertically with their target matches
- **Connection lines**: Draw lines from each match to its `next_match_id` using the slot position
- **Final positioning**: The final match should be centered horizontally

## Special Cases

### Third Place Match

When `include_third_place_match: true` in bracket generation:
- A separate "3rd Place" round is created with `sequence = max_sequence + 1`
- Losers of verified semifinal matches advance to the third-place match
- The third-place match has `next_match_id = null` and no winner-driven incoming edge

Runtime routing does not trust the `"3rd Place"` display name. It verifies the semifinal shape from the winner-wiring graph and maps losers deterministically: the semifinal feeding championship `pair_a` supplies third-place `pair_a`, and the semifinal feeding championship `pair_b` supplies third-place `pair_b`. Completion order therefore does not affect slot assignment. A third-place candidate must be unique. Duplicate or otherwise malformed topology is never guessed; under the documented deferred exception, completion/walkover records the core result and winner advancement without third-place routing and then returns the topology conflict so repair is required. The absence of a candidate is treated as a bracket without third place configured.

Because the third-place round is terminal but receives a higher sequence than the championship Final, round sequence alone is not a complete semantic round identity. The current implementation uses sequence only as part of the conservative generated-bracket topology check. Prefer generated brackets over manual additions in phases with third-place matches; DG-05 still owns the final schema-backed semantic identity contract.

### Second Place Slots

`second_place_slots` is stored on the phase for later second-place ranking/advancement decisions. It does not itself create additional bracket matches.

## API Endpoints

### Generate Bracket
```
POST /tournaments/{tournament_id}/brackets/generate
```
Creates a complete bracket with all wiring pre-configured.

### Get Match List
```
GET /tournaments/{tournament_id}/matches
```
Returns all matches with wiring information (`next_match_id`, `next_match_slot`).

### Get Single Match
```
GET /tournaments/{tournament_id}/matches/{id}
```
Returns individual match with wiring information.

## Error Handling

- **Missing target**: If `next_match_id` references a non-existent match, the API returns a match-not-found error.
- **Invalid or incomplete wiring**: Manual creation rejects invalid `next_match_slot` values and requires `next_match_id`/`next_match_slot` to be supplied together according to the phase and round rules.
- **Circular references**: Generated brackets are acyclic by construction. Manual multi-match circular wiring is not currently detected as a separate validation error.

## Testing Data

For testing bracket visualization, use these sample match IDs and wiring:

```json
{
  "rounds": [
    {"id": "qf-round", "name": "Quarterfinal", "sequence": 1},
    {"id": "sf-round", "name": "Semifinal", "sequence": 2},
    {"id": "final-round", "name": "Final", "sequence": 3}
  ],
  "matches": [
    {
      "id": "qf-1",
      "next_match_id": "sf-1",
      "next_match_slot": "pair_a",
      "round_id": {"id": "qf-round", "name": "Quarterfinal"}
    },
    {
      "id": "qf-2",
      "next_match_id": "sf-1",
      "next_match_slot": "pair_b",
      "round_id": {"id": "qf-round", "name": "Quarterfinal"}
    },
    {
      "id": "sf-1",
      "next_match_id": "final-1",
      "next_match_slot": "pair_a",
      "round_id": {"id": "sf-round", "name": "Semifinal"}
    },
    {
      "id": "final-1",
      "next_match_id": null,
      "next_match_slot": null,
      "round_id": {"id": "final-round", "name": "Final"}
    }
  ]
}
```

## Summary

The bracket wiring system uses a simple mathematical formula to determine match progression:
- Even-indexed matches advance to "pair_a" slots
- Odd-indexed matches advance to "pair_b" slots
- Target match is calculated by integer division by 2
- Final matches have no next match

This creates a predictable, hierarchical bracket structure that can be easily visualized and navigated in frontend applications.
