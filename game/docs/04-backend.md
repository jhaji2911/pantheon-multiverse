# Backend

## Decision: Supabase

| | Supabase | Firebase |
| --- | --- | --- |
| Data | Postgres, SQL, easy to leave | Firestore documents, tied to Google |
| Leaderboards | One indexed query | Needs extra structure |
| Access rules | Row level security, in migrations | Security rules language |
| Offline sync | We write it | Built in |
| Push, crash reports | Separate service | Built in, strong |

Supabase fits because progress and leaderboards are relational and the game keeps its own local save anyway. If crash reports or push are wanted later, Firebase Crashlytics and Messaging can be added alone.

**Cost note (checked 22 December 2026):** the free plan includes 50,000 monthly active users and a 500 MB database, but pauses a project after a week without activity. Use free for development and move to Pro, from $25 a month, before public launch. https://supabase.com/pricing

## Sign-in

1. First launch: anonymous sign-in, no form. Play starts at once, even offline.
2. Later, in settings: "Save your progress" links Google or Apple to the same user.
3. If an iOS build offers Google sign-in, offer Sign in with Apple too.
4. Settings has **Delete my account**, which removes the user and all their rows.

## Data

The schema is in `supabase/migrations/0001_init.sql`.

- `profiles`: display name only. No email, birthday or location.
- `level_progress`: best result per level. Saved through `submit_level`, which never lowers a result.
- `leaderboard`: public view of names and star totals, nothing else.

## Cheating

The client runs the simulation, so a modified app can lie. For launch that only affects star totals. The database rejects impossible values and only accepts writes through `submit_level`. Before the daily leaderboard ships, send the player's action log and replay it on the server. This is another reason the sim must be deterministic.

## Setup, when milestone 3 starts

1. Create two projects, `multiverse-dev` and `multiverse-prod`, in a region near most players. Mumbai suits an India-first launch.
2. Turn on anonymous sign-ins, with a CAPTCHA or rate limit to stop fake accounts.
3. Apply migrations to dev, run the access tests, then prod.
4. Put the project URL and publishable key in build settings. The service-role key never goes in the app or the repo.
