# FL Studio smoke test (M2)

Result 2026-12-02: all checks passed (owner, VST3).

The plug-in has no editor yet (M4); FL Studio shows its generic parameter view.

## Setup

1. Build the bundle: `cargo run --release -p orthogon-tools -- bundle`.
2. Copy `target/bundled/Orthogon.vst3` (a folder) to `C:\Program Files\Common Files\VST3`.
3. FL Studio: *Options → Manage plugins → Find installed plugins*. Orthogon by Zinc should appear
   as a VST3 effect.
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

Please report the FL Studio version and, for any failed check, what you heard or saw.

## Zero-latency engine (added in M3; to be run in M5)

Moved to the M5 validation at the owner's decision; not yet run.

| # | Action | Expected |
|---|---|---|
| 11 | Set *Engine* to *Zero latency* while playing. | After about half a second a short fade (~40 ms); FL Studio's delay compensation for the track drops to 0. |
| 12 | With *Zero latency*, change *Focus* or *Accuracy edge (zero latency)* while playing. | The change takes effect after 0.2–1 s with a smooth 20 ms crossfade, no clicks. |
| 13 | Insert a second Orthogon on a kick track with *Monitor = Reference* (same engine settings), and fold the master to mono. | Kick and sub keep their phase relation: the mono low end is as full as with both plug-ins removed from the chain. |
| 14 | Repeat checks 1, 5, 6, 7 and 9 with *Zero latency*. | Same results. |
| 15 | With *Zero latency* and Width 100 %, toggle the effect slot's switch, then Orthogon's *Bypass* parameter, with the master folded to mono. | Orthogon's *Bypass*: the widening fades out and the mono low end does not change (phase-aligned bypass). Note whether FL Studio's slot switch behaves the same (it drives the parameter) or gives the untouched input (it removes the plug-in). |
