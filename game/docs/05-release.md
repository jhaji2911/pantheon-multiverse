# Release

Order: **Android, then Windows, then iOS and macOS.** Android is first because it is the goal, needs no Mac and has the longest wait. Store rules were checked on 22 December 2026 where a link is given. Check them all again before submitting.

## Google Play

**Start early.** A personal developer account created after 13 November 2023 must run a closed test with at least 12 testers, opted in for 14 days in a row, before it can apply for production. Recruit about 20, because people drop out. https://support.google.com/googleplay/android-developer/answer/14151465

New apps must target Android 16 (API level 36) or higher. https://support.google.com/googleplay/android-developer/answer/11926878

- [ ] Developer account: one-time $25 fee and identity check (Nishant)
- [ ] App name and package ID decided. The package ID can never change.
- [ ] Signed Android App Bundle, with Play App Signing on
- [ ] Upload key stored in a password manager, never in the repo
- [ ] Icon 512x512, feature graphic 1024x500, phone screenshots
- [ ] Short and full description
- [ ] Privacy policy at a public address
- [ ] Data safety form, matching what the app really sends
- [ ] Content rating questionnaire, target audience 13+
- [ ] Account deletion inside the app and from a web page
- [ ] Internal test, then closed test, then production request
- [ ] Staged rollout: 10%, 50%, 100%, watching crash rate between steps

## Windows

- [ ] Tauri installer
- [ ] Code signing, or the Microsoft Store, so Windows does not warn players
- [ ] Optional: itch.io or Steam

## iOS and macOS

- [ ] Apple Developer Program, $99 a year
- [ ] A Mac with Xcode, or a hosted macOS build service
- [ ] App Privacy answers and account deletion in the app
- [ ] TestFlight before release
- [ ] macOS: Mac App Store, or signed and notarised for direct download

Apple can reject apps that feel like a wrapped website. Answer that with offline play, haptics, proper safe areas and no browser-like screens.

## Only Nishant can do these

Create the developer accounts, pay fees, verify identity, accept store agreements, hold signing keys and press the final publish button.
