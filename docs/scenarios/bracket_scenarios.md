# Tournament Structure Scenarios

This document describes various tournament structures and how the Bracket & Standings API handles them. Each scenario demonstrates the flexibility of the API design through different group configurations, advancement rules, and bracket structures.

---

## Key API Features Enabling Flexibility

- **`second_place_slots` parameter**: Controls how many runner-ups advance directly to knockout phase
- **Separate phase creation**: Can create group, playoff, and knockout phases independently
- **Manual seeding**: Admin controls exactly which pairs go into which bracket slots
- **Second-place rankings computation**: Server automatically ranks runner-ups and determines advancement status
- **Atomic bracket generation**: `POST /brackets/generate` creates entire brackets with proper wiring

---

## Scenario 1: Balanced Groups, Full Runner-Up Advancement

### Configuration

- **128 players → 64 pairs → 16 groups (4 pairs each)**
- **Advancement**: Top 2 from each group advance
- **Knockout**: 16 group winners + 16 runner-ups = 32 pairs

### Group Structure

| Group Type | Count | Pairs per Group | Total Pairs | Matches per Group | Total Matches |
| ---------- | ----- | --------------- | ----------- | ----------------- | ------------- |
| All        | 16    | 4               | 64          | 6 (4C2)           | 96            |

### API Usage

**Bracket Generation:**

```json
POST /brackets/generate
{
  "phase_id": "...",
  "format": "single_elimination",
  "rounds": [
    { "name": "Round of 32", "sequence": 1, "match_count": 16 },
    { "name": "Round of 16", "sequence": 2, "match_count": 8 },
    { "name": "Quarterfinal", "sequence": 3, "match_count": 4 },
    { "name": "Semifinal",    "sequence": 4, "match_count": 2 },
    { "name": "Final",        "sequence": 5, "match_count": 1 }
  ],
  "points_to_win": 21,
  "second_place_slots": 16  // All runner-ups advance
}
```

**Second-Place Rankings Result:**

- All 16 runner-ups: `advancement: "direct_knockout"`
- None go to playoff or elimination

**Seeding:**

- 16 group winners → knockout slots 1-16
- 16 runner-ups → knockout slots 17-32
- All slots filled immediately, no playoff needed

---

## Scenario 2: Uneven Groups with Playoff Phase

### Configuration

- **58 players → 29 pairs → 10 groups (9×3 pairs, 1×2 pairs)**
- **Advancement**: Complex multi-stage
- **Knockout**: 16 pairs total

### Group Structure

| Group Type | Count | Pairs per Group | Total Pairs | Matches per Group | Total Matches |
| ---------- | ----- | --------------- | ----------- | ----------------- | ------------- |
| Large      | 9     | 3               | 27          | 3 (3C2)           | 27            |
| Small      | 1     | 2               | 2           | 1 (2C2)           | 1             |
| **Total**  | 10    | -               | 29          | -                 | 28            |

### Advancement Logic

- **9 group winners** → direct to knockout (9 pairs)
- **3 highest runner-ups** (from 9 large groups) → direct to knockout (3 pairs)
- **6 remaining runner-ups** (from 9 large groups) → to playoff (6 pairs)
- **2 pairs from small group** (both advance since only 2 pairs) → to playoff (2 pairs)
- **Playoff**: 8 pairs → 4 winners advance to knockout
- **Final knockout**: 9 + 3 + 4 = 16 pairs

### API Usage

**Knockout Bracket Generation:**

```json
POST /brackets/generate
{
  "phase_id": "...",
  "format": "single_elimination",
  "rounds": [
    { "name": "Round of 16", "sequence": 1, "match_count": 8 },
    { "name": "Quarterfinal", "sequence": 2, "match_count": 4 },
    { "name": "Semifinal",    "sequence": 3, "match_count": 2 },
    { "name": "Final",        "sequence": 4, "match_count": 1 }
  ],
  "points_to_win": 21,
  "second_place_slots": 3  // Only 3 runner-ups advance directly
}
```

**Playoff Bracket Generation:**

```json
POST /brackets/generate
{
  "phase_id": "...",
  "format": "single_elimination",
  "rounds": [
    { "name": "Playoff", "sequence": 1, "match_count": 4 }
  ],
  "points_to_win": 21,
  "second_place_slots": 0  // No runner-ups from playoff advance
}
```

**Second-Place Rankings Result:**

- Ranks 1-3: `advancement: "direct_knockout"` (3 pairs)
- Ranks 4-9: `advancement: "playoff"` (6 pairs)
- Rank 10 (small group): `advancement: "playoff"` (1 pair)

**Seeding Workflow:**

1. Seed knockout with 9 winners + 3 best runner-ups (leave 4 slots empty for playoff winners)
2. Seed playoff with 6 runner-ups + 2 pairs from small group (8 pairs total)
3. Complete playoff phase
4. Seed remaining 4 knockout slots with playoff winners

---

## Scenario 3: Uneven Groups, Full Runner-Up Advancement

### Configuration

- **59 pairs → 16 groups (11×4 pairs, 5×3 pairs)**
- **Advancement**: Top 2 from each group advance
- **Knockout**: 16 group winners + 16 runner-ups = 32 pairs

### Group Structure

| Group Type | Count | Pairs per Group | Total Pairs | Matches per Group | Total Matches |
| ---------- | ----- | --------------- | ----------- | ----------------- | ------------- |
| Large      | 11    | 4               | 44          | 6 (4C2)           | 66            |
| Small      | 5     | 3               | 15          | 3 (3C2)           | 15            |
| **Total**  | 16    | -               | 59          | -                 | 81            |

### API Usage

**Bracket Generation:**

```json
POST /brackets/generate
{
  "phase_id": "...",
  "format": "single_elimination",
  "rounds": [
    { "name": "Round of 32", "sequence": 1, "match_count": 16 },
    { "name": "Round of 16", "sequence": 2, "match_count": 8 },
    { "name": "Quarterfinal", "sequence": 3, "match_count": 4 },
    { "name": "Semifinal",    "sequence": 4, "match_count": 2 },
    { "name": "Final",        "sequence": 5, "match_count": 1 }
  ],
  "points_to_win": 21,
  "second_place_slots": 16  // All runner-ups advance
}
```

**Second-Place Rankings Result:**

- All 16 runner-ups: `advancement: "direct_knockout"`
- No playoff needed despite uneven group sizes

**Seeding:**

- 16 group winners → knockout slots 1-16
- 16 runner-ups → knockout slots 17-32
- All slots filled immediately

---

## Scenario 4: Partial Runner-Up Advancement

### Configuration

- **66 pairs → 22 groups (3 pairs each)**
- **Advancement**: 22 winners + 10 best runner-ups
- **Knockout**: 32 pairs total (12 runner-ups eliminated)

### Group Structure

| Group Type | Count | Pairs per Group | Total Pairs | Matches per Group | Total Matches |
| ---------- | ----- | --------------- | ----------- | ----------------- | ------------- |
| All        | 22    | 3               | 66          | 3 (3C2)           | 66            |

### API Usage

**Bracket Generation:**

```json
POST /brackets/generate
{
  "phase_id": "...",
  "format": "single_elimination",
  "rounds": [
    { "name": "Round of 32", "sequence": 1, "match_count": 16 },
    { "name": "Round of 16", "sequence": 2, "match_count": 8 },
    { "name": "Quarterfinal", "sequence": 3, "match_count": 4 },
    { "name": "Semifinal",    "sequence": 4, "match_count": 2 },
    { "name": "Final",        "sequence": 5, "match_count": 1 }
  ],
  "points_to_win": 21,
  "second_place_slots": 10  // Only 10 runner-ups advance
}
```

**Second-Place Rankings Result:**

- Ranks 1-10: `advancement: "direct_knockout"` (10 pairs)
- Ranks 11-22: `advancement: "eliminated"` (12 pairs)

**Seeding:**

- 22 group winners → knockout slots 1-22
- 10 best runner-ups → knockout slots 23-32
- 12 runner-ups eliminated at group stage

---

## Summary Table

| Scenario | Pairs | Groups | Group Sizes | Runner-Up Slots | Playoff | Eliminated |
| -------- | ----- | ------ | ----------- | --------------- | ------- | ---------- |
| 1        | 64    | 16     | 16×4        | 16/16 (100%)    | No      | 0          |
| 2        | 29    | 10     | 9×3, 1×2    | 3/10 (30%)      | Yes     | 0          |
| 3        | 59    | 16     | 11×4, 5×3   | 16/16 (100%)    | No      | 0          |
| 4        | 66    | 22     | 22×3        | 10/22 (45%)     | No      | 12         |

---

## Key Takeaways

1. **Uneven group sizes are handled naturally** - each group computes standings independently, size doesn't matter

2. **`second_place_slots` is the control knob** - determines cutoff between direct advancement, playoff, and elimination

3. **Playoff phase is optional** - only needed when advancing pairs don't fit cleanly into knockout bracket

4. **Manual seeding provides flexibility** - admin can seed brackets in any order, leave slots empty for later phases

5. **Second-place rankings automate decision making** - server computes rankings and advancement status, admin just follows the list

6. **All scenarios use the same API endpoints** - no special cases or custom endpoints needed, just different parameter values
