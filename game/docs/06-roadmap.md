# Roadmap

Work top to bottom. A milestone is finished when its "done" line is true.

## Milestone 1: Prove it runs on a phone

- [ ] Vite and TypeScript project in `game/`
- [ ] Port sim, renderer and controls from the prototype
- [ ] Seeded random numbers and a determinism test
- [ ] Spatial grid for neighbour search
- [ ] Capacitor Android build installed on a real mid-range phone

**Done:** 30 fps with 250 creatures for 15 minutes on that phone. If not after tuning, stop and decide on Godot 4.

## Milestone 2: Make it a game

- [ ] Level loader, conditions, win and lose screens, stars
- [ ] Will, costs and earning it back
- [ ] Chapter 1, all six levels, with teaching built in
- [ ] `npm run balance`
- [ ] Sound and haptics
- [ ] Local saves

**Done:** three new players finish chapter 1 without help and want to continue.

## Milestone 3: Accounts and sync

- [ ] Supabase dev project and first migration
- [ ] Anonymous sign-in, account linking, account deletion
- [ ] Offline queue and merge
- [ ] Leaderboard

**Done:** progress survives a reinstall, and playing offline on two devices loses nothing.

## Milestone 4: Play Store closed test

- [ ] Chapter 2
- [ ] Icon, screenshots, descriptions, privacy policy
- [ ] Release checklist for Google Play
- [ ] 20 testers invited

**Done:** 14 days in a row with 12 or more testers, and crashes fixed.

## Milestone 5: Launch on Android

- [ ] Chapters 3 to 5
- [ ] Purchase, if that is the chosen model
- [ ] Production request and staged rollout

## Milestone 6: Windows, iOS, macOS

- [ ] Tauri builds, desktop layout, keyboard play
- [ ] iOS build, TestFlight, App Store

## Open decisions

| Decision | Suggested | Needed by |
| --- | --- | --- |
| Game name and package ID | Search stores and trademarks first | Milestone 4 |
| Repo: stay here or move to its own | Its own repo once milestone 1 passes | Milestone 2 |
| Price | Two chapters free, one unlock purchase | Milestone 4 |
| Test phone | A mid-range Android you own | Milestone 1 |
| Languages | English, then Hindi and Marathi | Milestone 5 |
| Licence of this public repo | Decide before game code is public | Milestone 1 |
