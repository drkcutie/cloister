# Manual checklist: the Cat, the Garden, celebrations and sound on Android

The Compose screens, the art and the sound have no automated tests (spec #33). The rules behind
them do: `./gradlew :core:test` (celebrations, sound, Settings sections, the Blocklists page, the
Garden and the Cat) and `:sync:test` against the local Supabase. Run this on an emulator.

## Setup

1. Start the local Supabase and build against it:
   `./gradlew :app:assembleDebug -Pcloister.anonKey=<anon key>` (the default API URL reaches it from the emulator).
2. Install, onboard and sign in. On the "Your Cat" step, name the Cat (or skip it and name it later).
3. Sign the same account in on a desktop too, for the cross-Device checks.

## Settings

- [ ] Settings lists five pages: Workday, Blocking, Cloister, Cat & Garden, Devices & Account, each with its line.
- [ ] Workday: changing Workdays, Workday Start, Shutdown Time or the target says when a looser value takes
      effect, and a loosened change is listed under "Waiting to take effect".
- [ ] Blocking: paste `https://www.espn.com/nba?x=1`: "espn.com is in Social from now." `localhost:3000` is refused calmly.
- [ ] Blocking: "Choose an installed app" lists the phone's apps by name; search narrows it; choosing one blocks it at once.
- [ ] Blocking: a suggestion adds in one tap and disappears; removing an entry shows "Takes effect tomorrow" and a
      pending line; Move puts it on the other list now and off the old one tomorrow.
- [ ] Cloister: the sharing switch is off by default; turning it on lets a Friend open your Garden from your name
      (on their Device), turning it off hides it at once. A Friend who shares has "Open their Garden".
- [ ] Cat & Garden: renaming the Cat shows on the desktop too; the sound switch is on by default.
- [ ] Devices & Account: every Device with its status; this phone marked; enforcement setup and sign-out.

## The Garden and the Cat

- [ ] The Garden tab shows the same pieces, Milestones and Cat pose as the desktop's Garden for the same account.
- [ ] During a Deep Session the Cat sleeps in the corner of the session screen, breathing slowly.
- [ ] At the Depth Rating the Cat is awake. On the Shutdown Ritual overlay it is curled up.

## Celebrations and sound

- [ ] A Deep Session that earns a piece: after the Depth Rating, the piece settles in with the stone sound.
      Nothing plays or sounds while the Block runs.
- [ ] The same piece, already celebrated on the desktop, plays once on the phone when it next opens; never twice.
- [ ] "Shutdown complete" in the app's ritual: the lamps light, the Cat curls up, the bell sounds. The Weekly
      Review step looks over the week's new pieces once per week.
- [ ] One tap or Back dismisses a celebration. Day and Night both look right.
- [ ] With Developer options, Animator duration scale off: celebrations fade, the Cat holds still.
- [ ] With TalkBack on: each celebration is announced in words ("Deep Session ended. A herb bed was added to your Garden.").
- [ ] Sound off (Cat & Garden) silences every celebration; silent mode and the volume keys apply when it is on.
