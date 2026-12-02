# FL Studio smoke test

Result 2026-12-02: all checks passed (owner, VST3).

Checks 1–10 were run for M2 with FL Studio's generic parameter view; parameter names have changed since (naming rule, D45). Checks 11–17 cover the editor (M4) and are part of the M5 validation.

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

## Editor and presets (added in M4; to be run in M5)

The zero-latency checks planned for M5 were dropped with that engine (decision D46).

| # | Action | Expected |
|---|---|---|
| 11 | Open the editor at Windows display scales 100 % and 150 %; try every editor size in the gear menu. | Sharp text and controls at every size; the window resizes in FL Studio's plug-in frame. |
| 12 | Play the bass line; move Width and the Mono/Stereo priority slider. | Scope: a line at 0 %, close to a circle at 100 %; the M meter stays level at "Mono first". |
| 13 | Switch the monitor to Mono, save the project, reopen it. | While Mono is on, the Output section is outlined in amber; after reopening the monitor is Stereo. |
| 14 | Load factory presets with the arrows and the list; change a value. | Settings change; an asterisk appears after a change; the latency (top right) does not change. |
| 15 | "…" → Save as…, type a name, press Enter; then Rename… and Delete…. | Typing reaches the name field (not FL Studio's shortcuts); the file appears in `Documents\Zinc\Orthogon\Presets`; rename and delete work. |
| 16 | Save the project with a user preset loaded, reopen it. | The preset name is shown again, without an asterisk. |
| 17 | Toggle Orthogon's *Bypass*, then the effect slot's switch, while playing. | Both click-free; the bypassed bass stays in time with the other tracks. |
