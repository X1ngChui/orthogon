# FL Studio smoke test

M5 validation: run all checks 1–19 with the build from commit `f6910d7` (main, M4) or later, in the editor (not FL Studio's generic parameter view).

- M2 result (2026-12-02, checks 1–10, generic parameter view): all passed. Since then the parameter names and IDs, the saved-state format and the editor changed (D45, D49–D53), so checks 1–10 are run again.
- M5 result: *pending*.

Projects saved with builds before the first release do not restore their Orthogon settings (D52: the parameter IDs were renamed and the saved-state format reset); start the M5 checks with a new project.

## Setup

1. Build the bundle: `cargo run --release -p orthogon-tools -- bundle`.
2. Close FL Studio. Delete any older `Orthogon.vst3` in `C:\Program Files\Common Files\VST3`, then
   copy `target/bundled/Orthogon.vst3` (a folder) there.
3. FL Studio: *Options → Manage plugins → Find installed plugins*. Orthogon by Zinc should appear
   as a VST3 effect.
4. Make a pattern with a sustained bass note (40–80 Hz, e.g. a sine or 3xOsc), route it to a
   mixer track, and insert Orthogon (VST3) on that track.

## Checks

| # | Action | Expected |
|---|---|---|
| 1 | Play. Width 100 %, then 0 %. | 100 %: the bass sounds wide on headphones. 0 %: centred. No clicks while changing. |
| 2 | Set Level anchor to Mono. Switch the master to mono (*Mixer → Master → Stereo separation fully mono*, or a mono utility). | The bass level does not change with Width. |
| 3 | Automate Width with an automation clip, including fast jumps. | Smooth changes, no clicks. |
| 4 | Change *Low reach* (Advanced; e.g. 20 → 40 Hz) while playing. | A short fade (~40 ms) once the knob rests; the track stays in time with the other tracks afterwards (FL re-syncs delay compensation, possibly only after stop/play). |
| 5 | Toggle the effect slot's bypass / Orthogon's *Bypass* parameter while playing. | Click-free; the bypassed bass stays in time with the other tracks. |
| 6 | Loop the pattern with a note held across the loop point. | No gap or dropout at the loop point. |
| 7 | While playing, click elsewhere in the playlist/pattern (jump). Stop, then play. | No old audio leaks out after the jump or at play start. |
| 8 | Set the audio buffer very small (e.g. 64 or less) and large (e.g. 2048) in *Options → Audio settings*. | No crackles or behaviour change. |
| 9 | Save the project with non-default settings (including Low reach and the editor size), close FL Studio, reopen the project. | All Orthogon settings restored, and the same latency in the Advanced drawer. |
| 10 | Export to WAV with a bass note ending at the very end of the song. | The note's end is not cut off. |

Please report the FL Studio version and, for any failed check, what you heard or saw.

## Editor and presets (added in M4; to be run in M5)

The zero-latency checks planned for M5 were dropped with that engine (decision D46).

| # | Action | Expected |
|---|---|---|
| 11 | Open the editor at Windows display scales 100 % and 150 %; try every editor size in the gear menu. | Sharp text and controls at every size; the window resizes in FL Studio's plug-in frame. |
| 12 | Play the bass line; move Width and the Level anchor slider; hover over each control. | Scope: a line at 0 %, close to a circle at 100 %; the M meter stays level with the anchor at Mono. Hovering or dragging the slider shows its value (e.g. "Mono 40 %"); it snaps to the centre. Every help text in the bottom bar fits on one line, clear of Advanced and Bypass. |
| 13 | Hold *Mono* (Output) for a second, release. Then click it once; then click it again. | Held: the mono sum while held, normal output on release. Click: it stays on, with an amber outline around Output and "Monitoring: Mono" in the top bar. Second click: normal output. |
| 14 | Click *Mono* (it stays on). Close and reopen the editor. Click it again, save the project, close FL Studio, reopen the project. | After reopening the editor or the project the output is normal and nothing is outlined. Mono is not among the parameters FL Studio offers for automation. |
| 15 | Open Advanced; drag *Low reach* quickly from 20 Hz to 8 Hz and back to 30 Hz while playing. | The latency next to the knob follows the drag. No crackles; one short fade after the knob rests; FL's delay compensation shows only the final latency. |
| 16 | Load factory presets with the arrows and the list; change a value. | Settings change; an asterisk appears after a change; the latency (Advanced, next to Low reach) does not change. |
| 17 | "…" → Save as…, type a name, press Enter; then Rename… and Delete…. | Typing reaches the name field (not FL Studio's shortcuts); the file appears in `Documents\Zinc\Orthogon\Presets`; rename and delete work. |
| 18 | Save the project with a user preset loaded, reopen it. | The preset name is shown again, without an asterisk. |
| 19 | Toggle Orthogon's *Bypass*, then the effect slot's switch, while playing. | Both click-free; the bypassed bass stays in time with the other tracks. |
