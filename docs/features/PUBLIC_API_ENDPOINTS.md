# Public API Endpoints Documentation

> Document for building a public, unauthenticated tournament schedule viewer.

## Overview

The **Schedule Page** (`/schedule` route) is the primary display intended for public consumption. It shows matches organized by court or group in a read-only format without edit capabilities.

## Required GET Endpoints

### 1. List Phases

```
GET {API_BASE_URL}/tournaments/{tournamentId}/phases
```

**Query Parameters:**

- `page` (number) - Page number
- `page_size` (number) - Items per page
- `search` (string, optional) - Search filter

**Used in:** MatchesPage, SchedulePage

---

### 2. List Matches

```
GET {API_BASE_URL}/tournaments/{tournamentId}/matches
```

**Query Parameters:**

- `page` (number) - Page number
- `page_size` (number) - Items per page
- `phase_id` (string, optional) - Filter by phase
- `round_id` (string, optional) - Filter by round
- `status` (string, optional) - Filter by status
- `court_id` (string, optional) - Filter by court
- `pair_id` (string, optional) - Filter by player pair
- `player_id` (string, optional) - Filter by player
- `community_id` (string, optional) - Filter by community
- `date` (string, optional) - Filter by date

**Used in:** GroupPhaseView, KnockoutPhaseView, KnockoutListView, KnockoutBracketView, ScheduleCourtView, ScheduleGroupView, SchedulePhaseView

---

### 3. Get Match Detail

```
GET {API_BASE_URL}/tournaments/{tournamentId}/matches/{id}
```

**Path Parameters:**

- `id` (string) - Match ID

**Used in:** DetailMatch, UpdateMatch

---

### 4. List Courts

```
GET {API_BASE_URL}/tournaments/{tournamentId}/courts
```

**Query Parameters:**

- `page` (number) - Page number
- `page_size` (number) - Items per page
- `search` (string, optional) - Search filter
- `include_deleted` (boolean, optional) - Include soft-deleted items

**Used in:** GroupPhaseView, ScheduleCourtView

---

### 5. List Communities

```
GET {API_BASE_URL}/tournaments/{tournamentId}/communities
```

**Query Parameters:**

- `page` (number) - Page number
- `page_size` (number) - Items per page
- `search` (string, optional) - Search filter
- `include_deleted` (boolean, optional) - Include soft-deleted items

**Used in:** GroupPhaseView

---

### 6. List Player Pairs

```
GET {API_BASE_URL}/tournaments/{tournamentId}/player-pairs
```

**Query Parameters:**

- `page` (number) - Page number
- `page_size` (number) - Items per page
- `search` (string, optional) - Search filter
- `community_id` (string, optional) - Filter by community
- `include_deleted` (boolean, optional) - Include soft-deleted items

**Used in:** GroupPhaseView, KnockoutListView, KnockoutBracketView, ScheduleCourtView, ScheduleGroupView

---

### 7. List Groups

```
GET {API_BASE_URL}/tournaments/{tournamentId}/groups
```

**Query Parameters:**

- `page` (number) - Page number
- `page_size` (number) - Items per page
- `search` (string, optional) - Search filter

**Used in:** ScheduleGroupView

---

### 8. List Rounds

```
GET {API_BASE_URL}/phases/{phaseId}/rounds
```

**Query Parameters:**

- `page` (number) - Page number
- `page_size` (number) - Items per page
- `search` (string, optional) - Search filter

**Used in:** KnockoutBracketView

---

## Response Types

All list endpoints return a paginated response:

```typescript
interface ListResponse<T> {
  data: {
    items: T[];
    total: number;
    page: number;
    page_size: number;
  };
}
```

Detail endpoints return:

```typescript
interface DetailResponse<T> {
  data: T;
}
```

## Environment Configuration

The base URL is configured via environment variable:

```
VITE_API_BASE_URL=https://your-api-domain.com/api/v1
```

## Implementation Notes

1. **Authentication Removal**: Current implementation uses `getAuthHeaders()` for authentication. For public access, remove auth headers from requests.

2. **Data Structure**: The schedule view requires coordinating data from multiple endpoints:
   - Fetch phases first to populate tabs
   - Fetch matches filtered by selected phase
   - Fetch courts/groups for organizing the schedule display
   - Fetch player pairs for match card rendering

3. **Page Hierarchy**:

   ```
   SchedulePage
   └── SchedulePhaseView
       ├── ScheduleCourtView (group/knockout phases)
       └── ScheduleGroupView (group phases only)
           └── KnockoutBracketView (knockout phases)
   ```

4. **View Modes**:
   - **Court View**: Grid layout showing matches by time slot and court
   - **Group View**: Matches organized by group
   - **Bracket View**: Tournament bracket visualization for knockout phases
