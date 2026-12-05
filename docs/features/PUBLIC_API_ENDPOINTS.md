# Public API Endpoints

This document describes the intentionally unauthenticated viewer and QR-check-in API. Public clients must use the dedicated `/public` prefix for tournament data. Separate compatibility and operational endpoints (`/`, `/auth/login`, disabled `/auth/register`, `/auth/logout`, and `/health*`) are also unauthenticated, but every other unprefixed tournament resource endpoint is administrative: it requires authentication, enforces tournament-scoped authorization, and may return full administrative data. The [Endpoint Policy Matrix](../endpoint_policy_matrix.md) is canonical for the complete public surface.

## Access and response policy

- No authentication header is required or honored differently on `/public` endpoints.
- Responses are minimized for display use. Financial fields, player phone numbers, administrative notes, creator metadata, registration state in broad lists, and creation/update/deletion timestamps are omitted unless explicitly documented.
- Soft-deleted rows are never returned. `include_deleted` is not supported and has no effect on public endpoints. Deleted related display data is suppressed: unrenderable embedded rows are omitted, nullable match relation objects can serialize as `null`, and unavailable player community labels can fall back to `"Unknown"` without exposing the deleted name.
- Nested IDs are validated against their parent tournament or phase. Cross-tournament access is rejected.
- QR registration always records `registered_by` as `self` (`Player`), even if a bearer token is supplied.
- QR registration is rate limited with Redis-backed distributed limits. Authentication mutations are rate limited separately.

## Schedule-viewer endpoints

### Tournament detail

```text
GET {API_BASE_URL}/public/tournaments/{tournamentId}
```

Returns the minimized tournament display object: `id`, `name`, `started_at`, `ended_at`, and `status`.

### List phases

```text
GET {API_BASE_URL}/public/tournaments/{tournamentId}/phases
```

Query parameters: `page`, `page_size`, `search`.

### List matches

```text
GET {API_BASE_URL}/public/tournaments/{tournamentId}/matches
```

Query parameters: `page`, `page_size`, `phase_id`, `round_id`, `status`, `court_id`, `pair_id`, `player_id`, `community_id`, `date`.

Invalid `status` values return `400 Bad Request` rather than silently widening the result set.

### Get match detail

```text
GET {API_BASE_URL}/public/tournaments/{tournamentId}/matches/{id}
```

The match must belong to `{tournamentId}`.

### List courts

```text
GET {API_BASE_URL}/public/tournaments/{tournamentId}/courts
```

Query parameters: `page`, `page_size`, `search`.

### List communities

```text
GET {API_BASE_URL}/public/tournaments/{tournamentId}/communities
```

Query parameters: `page`, `page_size`, `search`.

### List player pairs

```text
GET {API_BASE_URL}/public/tournaments/{tournamentId}/player-pairs
```

Query parameters: `page`, `page_size`, `search`, `community_id`.

### List players

```text
GET {API_BASE_URL}/public/tournaments/{tournamentId}/players
```

Query parameters: `page`, `page_size`, `search`, `community_id`.

### List groups

```text
GET {API_BASE_URL}/public/tournaments/{tournamentId}/groups
```

Query parameters: `page`, `page_size`, `search`.

### List rounds

```text
GET {API_BASE_URL}/public/phases/{phaseId}/rounds
```

Query parameters: `page`, `page_size`, `search`. The parent phase and tournament must be active.

### Group standings

```text
GET {API_BASE_URL}/public/tournaments/{tournamentId}/groups/{groupId}/standings
GET {API_BASE_URL}/public/tournaments/{tournamentId}/groups/standings
```

The first form returns standings for one group after validating that the group belongs to `{tournamentId}`. The second returns all active groups with their standings.

### Second-place rankings

```text
GET {API_BASE_URL}/public/tournaments/{tournamentId}/second-place-rankings
```

Returns minimized second-place ranking display data.

## QR player registration endpoints

### Player detail

```text
GET {API_BASE_URL}/public/tournaments/{tournamentId}/player-registrations/{playerId}
```

Returns the minimized player detail and registration state needed before QR check-in. Its `community` display value is nullable when no active community label is available.

### Self-registration

```text
POST {API_BASE_URL}/public/tournaments/{tournamentId}/player-registrations/{playerId}/register
```

Optional JSON body:

```json
{
  "device_info": "optional client device label; values over 512 bytes are rejected"
}
```

The response omits `registered_by` and does not echo `device_info`. Registration attribution is always `self`.

## Response envelope

Successful public endpoints return HTTP 200 with the standard success envelope. List endpoints return:

```typescript
interface ListResponse<T> {
  message: string;
  data: {
    items: T[];
    total: number;
    page: number;
    limit: number;
  };
}
```

Detail and mutation endpoints return:

```typescript
interface DetailResponse<T> {
  message: string;
  data: T;
}
```

The QR registration mutation also returns HTTP 200; it is not a 201/204 exception under [ADR-0005](../adr/0005-preserve-http-200-success-compatibility.md).

## Viewer migration notes

Clients migrating from the former unprefixed anonymous-read contract should:

1. Prefix viewer/schedule requests with `/public` without otherwise changing the path suffix.
2. Remove `include_deleted` from public list requests; deleted rows are never exposed.
3. Handle minimized response objects rather than administrative timestamps, notes, financial fields, phone numbers, or broad-list registration state.
4. Continue using the unprefixed endpoints only for authenticated administrative workflows.
5. Treat invalid match statuses as client errors because they now return `400` on both public and administrative match lists.
6. Treat `created` as a legacy not-yet-ready match status. Current creation and unseeding paths use or retain `pending`; legacy `created` rows may still exist. The complete status set is `created`, `pending`, `ongoing`, `completed`, and `walkover`.

## Implementation notes

1. Fetch phases first to populate schedule tabs.
2. Fetch matches filtered by the selected phase.
3. Fetch courts, groups, player pairs, and rounds needed to render the selected view.
4. The schedule hierarchy remains:

   ```text
   SchedulePage
   └── SchedulePhaseView
       ├── ScheduleCourtView (group/knockout phases)
       └── ScheduleGroupView (group phases only)
           └── KnockoutBracketView (knockout phases)
   ```
