# Roadmap

Work top to bottom. A milestone is finished when its "done" line is true.

## Milestone 1: Prove it runs on a phone

- [x] Port the sim to Rust, with seeded random numbers and tests
- [x] Spatial grid for neighbour search
- [x] Native renderer, touch controls and a chase camera in Godot
- [x] Stress test built into the app
- [x] Android APK built by GitHub Actions
- [x] 15 minute stress test on a real phone (Nishant, 22 December 2026: runs fine. Phone model and numbers still to record.)

**Done:** the stress test says PASS on that phone, meaning 1,000 creatures and no minute below 30 fps. If it fails, lower the render scale, then shadows, then plant count, and test again.

## Milestone 2: Make it a game

- [x] The multiverse: 3D map, laws, universes that live on in the background, shifting reality, split timelines
- [x] Bring over from the web version: law sliders
- [ ] Bring over from the web version: species senses, powers, rifts, rewind
- [ ] Level loader, conditions, win and lose screens, stars
- [ ] Will, costs and earning it back
- [ ] Chapter 1, all six levels, with teaching built in
- [ ] `cargo run --example balance` (to be written)
- [x] Sound and haptics, with switches in More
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

- [ ] Godot desktop exports, desktop layout, keyboard play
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
