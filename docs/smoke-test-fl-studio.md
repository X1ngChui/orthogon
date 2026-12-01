# FL Studio smoke test (M2)

The plug-in has no editor yet (M4); FL Studio shows its generic parameter view.

## Setup

1. Build the bundles: `cargo run --release -p orthogon-tools -- bundle`.
2. Copy `target/bundled/Orthogon.vst3` (a folder) to `C:\Program Files\Common Files\VST3` and
   `target/bundled/Orthogon.clap` to `C:\Program Files\Common Files\CLAP`.
3. FL Studio: *Options → Manage plugins → Find installed plugins*. Orthogon by Zinc should appear
   as a VST3 effect (and as a CLAP effect if your FL Studio version supports CLAP).
4. Make a pattern with a sustained bass note (40–80 Hz, e.g. a sine or 3xOsc), route it to a
   mixer track, and insert Orthogon (VST3) on that track.

## Checks

| # | Action | Expected |
|---|---|---|
| 1 | Play. Width 100 %, then 0 %. | 100 %: the bass sounds wide on headphones. 0 %: centred. No clicks while changing. |
| 2 | Switch the master to mono (*Mixer → Master → Stereo separation fully mono*, or a mono utility). | The bass level does not change with Width (Level law 0). |
| 3 | Automate Width with an automation clip, including fast jumps. | Smooth changes, no clicks. |
| 4 | Change *Accuracy edge* (e.g. 20 → 40 Hz) while playing. | A short fade (~40 ms); the track stays in time with the other tracks afterwards (FL re-syncs delay compensation, possibly only after stop/play). |
| 5 | Toggle the effect slot's bypass / Orthogon's *Bypass* parameter while playing. | Click-free; the bypassed bass stays in time with the other tracks. |
| 6 | Loop the pattern with a note held across the loop point. | No gap or dropout at the loop point. |
| 7 | While playing, click elsewhere in the playlist/pattern (jump). Stop, then play. | No old audio leaks out after the jump or at play start. |
| 8 | Set the audio buffer very small (e.g. 64 or less) and large (e.g. 2048) in *Options → Audio settings*. | No crackles or behaviour change. |
| 9 | Save the project with non-default settings, close FL Studio, reopen the project. | All Orthogon settings restored. |
| 10 | Export to WAV with a bass note ending at the very end of the song. | The note's end is not cut off. |
| 11 | Repeat 1, 5 and 9 with the CLAP version (if available). | Same results. |

Please report the FL Studio version and, for any failed check, what you heard or saw.
