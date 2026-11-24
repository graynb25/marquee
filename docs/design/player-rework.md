# Player rework: quality menu, subtitles, control bar polish

Status: design direction for maintainer approval. No behavior is changed by this document.
Scope: one build slice after approval. No new IPC. No new Rust surface.

## 1. Goals and explicit non-goals

Goals:

1. Make the Q control a real quality menu. For Jellyfin sources it lists PlaybackVariants. For P-Stream sources it lists the picker rows from the detail page and switches between them with streamIndex through the existing extension_plan path.
2. Add a subtitle menu with Off plus one row per language. It enables, disables, and picks language for every plan that carries captions.
3. Treat audio honestly. The player switches only what the plan carries. If the WebView cannot switch audio tracks, the control is present but disabled with a reason.
4. Make the control bar read as one considered group: transport, volume, time, menus, view. Time uses tabular Inter. Buffering, error, idle overlay, resume, and the quality switch confirmation chip each have one state and one string.
5. Keep every switch inside existing paths: Jellyfin variant switch stays client side, P-Stream row switch replans with a new streamIndex, Plex burn-in subtitle switch keeps the existing replan path.

Non-goals for this slice:

1. No full reskin of the player chrome, the top bar, or the error and ended panels.
2. No new transcode profiles, no bitrate picker for Plex HLS, no hls.js level picker. Plex HLS still exposes one variant.
3. No new keyboard model beyond the additions named in section 3.
4. No audio track switching inside the WebView. No libmpv work. No Jellyfin image subtitle burn-in.
5. No changes to the detail page picker, the permission sheet, or the extension host.
6. No new IPC commands and no new plan fields.

## 2. Menu information architecture

Principle: direct buttons for the two things viewers change mid title, one gear for nothing in this slice. There is no settings gear in the bar. Quality and subtitles stay as direct buttons because both are per title and time sensitive. A gear would add a second tap to the most common mid playback choice and hide the current state. If a settings menu arrives later, it owns player wide preferences such as default quality and caption styling, never the current title choice.

Bar order, left to right:

Play/Pause, Back 10s, Forward 10s, Volume group, Time readout, flexible spacer, Quality (Q badge), Subtitles (CC), Audio (disabled in this slice, see below), Picture in picture, Fullscreen.

Grouping: transport is one visual group of three. Volume is one group of button plus slider. Time is text, not a button. The right cluster is menus first (Quality, Subtitles, Audio), then view actions (PiP, Fullscreen). The scrubber stays full width above the row.

### Quality menu, Jellyfin and Plex media server sources

Source of rows: plan.variants. The checked row is activeVariantId.

Header: QUALITY.
Rows: one per variant, label is variant.label exactly as planned. Examples: 1080p, 720p, 480p, Original. The current row shows a check in --ember.
Badge on the Q button: variant height 2160 or above shows 4K, else height plus p (1080p, 720p, 480p). HLS plan with no height shows HLS. No variants shows Q.
Footer: none when two or more rows. One line hint when exactly one row: This source has one quality.
Absent menu: when plan.variants is empty and kind is not HLS, the Q button stays visible but disabled. Reason is in the copy deck.

Jellyfin behavior: selecting a row is client side only. Same plan, same URL family, new activeVariantId, video load, resume from saved position. No replan.
Plex behavior: selecting a row within the returned variants works the same client side way. The single variant HLS case shows the menu with one row plus the one quality hint. No profile restart in this slice.

### Quality menu, P-Stream sources (youplex pack and all pstream resolve packs)

Source of rows: the resolve result the detail page already shows. Each playable file row becomes one menu row. Rows carry extensionId, extensionName, streamIndex, sourceLabel, kind, needsProxy, and caption count. The menu does not carry URLs. Switching replans through extension_plan with the stored extensionId, tmdbId, type, season, episode, the new streamIndex, and the original embedIndex (null for file rows).

Header: SOURCE.
Row layout, two lines:
Line 1: sourceLabel plus quality token where known. Examples from the pack: NetMirror 1080P, Aether HLS, VidCore 720P, CNO 1080P, OneShows 720P. When the pack gives no quality token, line 1 is sourceLabel plus kind: NetMirror MP4.
Line 2, muted: transport note plus caption note. Transport is Via proxy or Direct. Caption note is Subtitles (n) or No subtitles. Example: Via proxy, Subtitles (2).
Badges on rows: kind tag (MP4 or HLS), Via proxy or Direct, and a playing check on the active row in --ember.
Badge on the Q button: the active row short label. Known height or token: 1080P, 720P, HLS. Unknown: the count form 1 of 6. Never Original for P-Stream in this design. Original misleads because rows are separate plans, not renditions of one file.

Footer line under the rows: Proxy streams load through the loopback proxy. Shown only when at least one row needsProxy.
Link only packages: rows that are embed links without an embed resolver never appear in this menu. The menu lists files Marquee can play. A link only package keeps its browser handoff on the detail page and shows the menu empty state below.
Embed resolved rows: when the current playback came from an embedIndex, the menu still lists the file rows of that package when the resolve result has both files and links. The active check sits on the row whose streamIndex matches the plan. The embed link itself is not a menu row because it has no streamIndex. The menu footer in that case reads: Playing a resolved source link. Other files from this package are listed above.

Menu empty states:
No other rows (single row source): menu opens, shows the one active row with check, plus hint: This source has one option.
No playable files, link only package: menu opens, shows hint: This package finds links only. Open the source link from the detail page.
Resolve failed mid switch: menu closes, chip shows the failure, playback stays on the current row. See section 4.

### Subtitle menu

Source of rows: plan.subtitles as loaded into subtitleTracks. Burn-in rows are included and marked.

Header: SUBTITLES.
First row: Off. Checked when subtitleId is off.
Following rows: one per track, label is subtitle.label. Burn-in rows append the Burn-in tag in --ember. Example rows: Off, English, English SDH, Spanish, French Burn-in.
Behavior: text rows apply client side through the text track mode, no replan. Burn-in rows, Plex only in this build, replan with the subtitle stream id, same as today. Leaving a burn-in row replans back to direct.
Button state (maintainer decision): the CC button is always visible. When subtitleTracks is empty it is disabled, with `No subtitles for this source.` as its title and aria-disabled value. The disabled state is honest: this source has no tracks to open, and the reason sits on the control itself instead of being hidden in a copy deck note. When tracks exist the button behaves as designed below. Pressing C with no tracks announces `No subtitles for this source.` This replaces the earlier hidden-button rule.
Active indication: when a language is active, the CC button shows an active dot in --ember. Off shows no dot.

### Audio

Hidden in this slice. The plan carries no audio track list and the WebView offers no reliable audio track switch for the MP4, WebM and HLS shapes in this player. The bar has no Audio button rather than a permanently disabled one, so the controls never advertise an action the viewer can never take. Quality and Subtitles keep their bar positions, and the view actions keep their order after them. When a future plan carries audio tracks and the pipeline can switch them, the button joins the cluster beside Subtitles without moving the bar order.

## 3. Interaction spec

### Mouse

Click a bar button toggles its menu and closes the other menu. Clicking the open menu button again closes it. Click outside both menus closes any open menu and returns focus to the invoking button. Selecting a row closes the menu and returns focus to the invoking button. Hover never opens a menu. The scrubber and volume slider keep their current drag behavior. While a menu is open, the idle auto hide is suspended and controls stay visible.

### Keyboard, existing map kept

Space, K: play or pause.
J: back 10 seconds. L: forward 10 seconds.
Left, Right: seek 10 seconds. Shift plus Left or Right: seek 60 seconds.
M: mute toggle.
Q: cycle quality forward to next row. Wraps. On P-Stream sources this starts the same row switch as clicking a menu row, with the same chip and fallback.
F: fullscreen toggle.
Escape: closes menus first, then exits fullscreen, then goes back. Exact order in section 3.1.
Up, Down: volume up or down in steps of 0.05 when the volume slider is focused. Unchanged from native slider behavior. Not global.

### Additions, only two, both earned

C: subtitles toggle between Off and the last picked language. Earns its place because captions are the second most common mid playback toggle after pause, and reaching the CC menu costs two tabs plus arrows. First press with no prior pick turns on the first text track. Burn-in rows are never auto picked by C. When the only tracks are burn-in, C announces: Subtitles need a transcode restart for this title. Use the Subtitles menu.
S: cycle subtitles forward (Off, track 1, track 2, Off). Earns its place only as the discoverable counterpart to Q for viewers who cannot use a mouse. If maintainer review finds two caption keys excessive, keep C and drop S. Q stays the only quality key.

Keys that are intentionally not added: A for audio (nothing to switch), G for gear (no gear), digits for percent seek (conflicts with palette and form fields later), Shift plus Q for reverse cycle (undocumented, keep the map small).

### Focus handling

Opening a menu moves focus to the checked row. If no row is checked, focus moves to the first row. Arrow Up and Down move between rows. Home and End jump to first and last row. Enter or Space activates the focused row. Tab moves out of the menu and closes it, returning focus to the invoking button. Focus is trapped only while the menu is open and only across Tab from last row back to first row when the menu has focus. The menu container uses role menu and rows use role menuitemradio with aria-checked. The invoking button carries aria-expanded and aria-haspopup menu. The Q button label always names the current value: Quality: NetMirror 1080P. The CC button label names the current value: Subtitles: English, or Subtitles: Off.

### Escape ordering

1. If the quality menu is open, close it and focus the Q button. Announce nothing.
2. Else if the subtitle menu is open, close it and focus the CC button. Announce nothing.
3. Else if fullscreen is active, exit fullscreen.
4. Else go back to the title. Persist progress first, same as today.
When both menus cannot be open at once, order 1 then 2 is deterministic. Opening one always closes the other.

### Screen reader and live region

Menu open and close are exposed through aria-expanded. Row changes announce through the existing chip region with role status. Quality switch announces: Switched to NetMirror 1080P. Failure announces: That option did not start. Still playing NetMirror 720P. Caption change announces: Subtitles: English, or Subtitles off. Resume still announces: Resumed from 12:04.

## 4. Switching behavior

### Jellyfin variant switch (client side)

1. Save position and play state. Persist when past 1 second.
2. Set buffering true, show the Buffering pill, keep the last frame under the vignette.
3. Set activeVariantId, reload the video element, seek to saved position on loadedmetadata, restore play state.
4. Show chip: Switched to 720p. Chip lifetime 3 seconds. Replaced by any newer chip, never stacked.

Failure: video error event on the new variant shows the media error panel with Try again and Back. Try again reloads the same variant at the saved position. The previous variant is not auto restored because the plan is unchanged and the viewer can pick it from the menu. Typed message: This quality did not load. Try again or pick another quality.

### P-Stream row switch (replan with streamIndex)

No new IPC. The player reuses extensionPlan with the stored selection fields plus the new streamIndex and the original embedIndex. The page never supplies a URL. Rust reloads the resolve result and plans the indexed file.

Precondition: the player holds the selection that opened this playback: extensionId, tmdbId, type, season, episode, embedIndex, titleId. For file rows embedIndex is null. If the selection is missing, the menu rows are shown but disabled with reason: This title opened without source details. Go back and press Play again.

Switch sequence:

1. Capture position from videoEl.currentTime and play state (playing and not ended). Persist progress when past 1 second. Mark the pending resume as the captured position and the pending play intent as the captured play state. Auto play pending is false.
2. Close the menu. Set the Q button to a busy state: badge shows ellipsis dots and aria-disabled true, but focus stays on the button. Show inline loading in the bar area, not a full screen loader: chip reads Switching to NetMirror 1080P with a spinner. Set buffering true.
3. Call extensionPlan with startPositionSec set to the captured position rounded to the second. Keep the current video and audio playing until the new plan returns would be ideal but the element cannot hold two sources cleanly, so pause the visible frame at switch start and keep the last frame under the vignette. Do not destroy the hls instance until the new plan resolves.
4. On plan return: clear subtitle tracks, load the new plan subtitles, set duration from the new plan, seek on loadedmetadata to the captured position, restore play or paused state, move the active check to the new row, update the Q badge, show chip Switched to NetMirror 1080P.
5. Subtitle choice across a row switch: carry the picked language when the new row has a track with the same lang. Else fall back to Off and announce: Subtitles are not on this option. Exact string is in the copy deck.

Loading state rules: the chip is the only loading indicator for a row switch. The center spinner pill appears only when buffering exceeds 800 ms, to avoid a flash on fast local files. The scrubber stays interactive but seeking during the switch is ignored until loadedmetadata of the new plan. A seek attempt during switch announces: Hold on. The new option is still opening.

Failure: any extensionPlan rejection or a media error within 5 seconds of the switch keeps the current row playing. Steps:

1. Keep the old plan object, old active row, old position, old play state. Do not clear the video element.
2. Close the loading chip. Show failure chip for 5 seconds: That option did not start. Still playing NetMirror 720P.
3. Announce the typed message through app.announce with the diagnostics id hidden. Typed messages:
   Source timeout: That option timed out. Still playing current option.
   Rejected by host: That option was refused. Still playing current option.
   No playable file in the new row: That option has no playable file. Still playing current option.
   Offline: You are offline. Still playing current option.
4. Return focus to the Q button. Leave the menu closed so the viewer sees the still playing state. The failed row stays selectable. Repeated selection retries the same plan call.

Timeout: 15 seconds on plan plus 5 seconds on first frame. Past that, treat as source timeout above.

### Plex burn-in subtitle switch (existing replan, unchanged shape)

Kept as today: capture position, stop transcode for the old session, replan with subtitleStreamId, resume at position. Chip reads: Subtitles: French Burn-in. Leaving burn-in replans back with chip: Subtitles off. Failure keeps the old session when possible and shows: That subtitle track did not start. Still playing without subtitles.

## 5. Copy deck

All strings are final. Short sentences. Plain words. No em dash. No emoji.

Quality menu:
Header: Quality.
Single row hint: This source has one quality.
No variant data hint on the disabled Q button title: No quality options for this source.
P-Stream header: Source.
P-Stream footer with proxy rows: Proxy streams load through the loopback proxy.
P-Stream footer when playing a resolved link: Playing a resolved source link. Other files from this package are listed above.
P-Stream single row hint: This source has one option.
P-Stream link only hint: This package finds links only. Open the source link from the detail page.
P-Stream missing selection disabled reason: This title opened without source details. Go back and press Play again.
Switch start chip: Switching to {row}. Example: Switching to NetMirror 1080P.
Switch done chip: Switched to {row}. Example: Switched to NetMirror 1080P.
Switch fail chip: That option did not start. Still playing {current row}. Example: That option did not start. Still playing NetMirror 720P.
Variant fail panel title: This quality did not load.
Variant fail panel body: Try again or pick another quality.
Seek during switch: Hold on. The new option is still opening.
Subtitles fell back: Subtitles are not on this option.

Subtitle menu:
Header: Subtitles.
Off row: Off.
Burn-in tag: Burn-in.
CC button title when off: Subtitles: Off.
CC button title when on: Subtitles: {label}. Example: Subtitles: English.
No captions state (button hidden, no string in bar).
C key with burn-in only tracks: Subtitles need a transcode restart for this title. Use the Subtitles menu.
Plex burn-in on chip: Subtitles: {label} Burn-in. Example: Subtitles: French Burn-in.
Plex burn-in off chip: Subtitles off.
Burn-in fail chip: That subtitle track did not start. Still playing without subtitles.

Audio:
Disabled button title and reason: This title has one audio track.
No menu. No chip.

Control bar and states:
Time readout: {current} / {total}. Example: 12:04 / 1:28:31. Uses tabular Inter.
Buffering pill: Buffering.
Loading title: Opening the source.
Resume chip: Resumed from {time}. Example: Resumed from 12:04.
Plan error title: Playback unavailable.
Plan error body, media server titles: Check the {Plex or Jellyfin} connection in Settings, then try the item again.
Plan error body, other titles: Marquee plays only verified built-in sources. Paid services stay on the browser handoff.
Media error title: Playback stopped.
Media error decode body: This video could not be decoded. Advanced formats will use libmpv next.
Media error network body: The video could not load. Check the connection and try again.
Media error action: Try again. Secondary: Back.
Ended panel: Finished. Saved as watched at 90 percent. {runtime} played.
Replay: Replay. Back to title.

Help page additions for this slice:
Q: Switch quality or source option. Wraps to the first row.
C: Captions on or off. Remembers the last language.
S: Step through caption languages.
Esc: Close menus, then exit fullscreen, then go back.

## 6. Motion spec

Transform and opacity only. Never layout, never color fade as motion, never blur animate. Menus open with opacity 0 to 1 plus translateY 6px to 0 over 160 ms ease-out. Menus close with the reverse over 120 ms. The controls bar keeps its current 200 ms opacity plus 10px translateY show and hide. The chip fades opacity over 200 ms and never slides. The buffering pill fades in over 150 ms. The center play button scales 1.0 to 1.04 on hover only. Reduced motion: all transitions none, spinner rotation off and replaced by a static ring in --muted with the Buffering text unchanged. Focus rings appear instantly with no transition. No parallax, no poster zoom, no scrubber thumb bounce.

## 7. Edge cases

1. Single row source: both Jellyfin single variant and P-Stream single file show the menu with the one checked row plus the one option hint. Q cycles nowhere. Pressing Q with one row shows the chip: This source has one option. No plan call.
2. Source without captions: CC button hidden. C and S announce: No subtitles for this title. The detail page keeps its Subtitles (n) tag only when n is above zero so the player never surprises.
3. HLS rows in P-Stream packs: row shows HLS kind tag plus Via proxy where true. Switch follows the P-Stream replan path, including hls.js attach and the 30 second no segment fallback that already exists. Probe failure on the new row is a row failure: fall back with That option did not start. Still playing current row.
4. Proxy versus direct rows: rows are labeled per row, never per menu. Switching from direct to proxy pauses the frame first so mixed content and header rules never touch the page. The page still never sees headers or URLs. Proxy note stays in the footer.
5. Switching while buffering: the second request is ignored while a switch is in flight. Pressing another row during the Switching chip replaces the chip text with Hold on. The new option is still opening and keeps the first target. No queue, no cancel of the in flight plan call except the existing planToken guard.
6. Switching near the end: when position is within 5 seconds of duration, the new plan starts 10 seconds earlier so the viewer lands on content, not the ended panel. Ended state never carries across a switch.
7. Resume plus switch: the plan resumePositionSec is ignored during a row switch. The captured live position wins. Initial open still uses the plan resume path unchanged.
8. Captions plus switch: text caption blobs are revoked and refetched per plan. Burn-in selection never carries to a P-Stream row because P-Stream rows have no burn-in path. It falls back to Off with the Subtitles are not on this option chip.
9. Offline mid switch: immediate failure path with You are offline. Still playing current option. No retry timer. The viewer retries by picking the row again.
10. Picker changed since playback started: streamIndex is positional. If the pack now returns fewer rows and the stored index is out of range, the switch fails with That option is no longer listed. Still playing current option. Reopen the title to refresh the list.

## 8. Open questions for the maintainer

1. Keep both C and S for captions, or keep C only and drop S from the map.
2. Is the Q badge rule right for P-Stream: quality token when known, else count form 1 of 6, never Original.
3. Should the Audio button be visible and disabled with This title has one audio track, or hidden until a plan can carry tracks.
4. Should embed link rows stay out of the quality menu entirely, or appear as disabled rows with Opens in browser as the reason.
5. Should a failed P-Stream row switch reopen the menu on the failed row, or stay closed on the still playing state as this design says.

### Decisions for this slice

1. Keep C only. S is dropped from the keyboard map. The Help page additions list C and Esc, and the existing Q entry gets the new copy.
2. Accept the Q badge rule exactly as designed: a quality token when known, else the count form such as 1 of 6. Never Original for P-Stream.
3. Audio is hidden this slice. The button is omitted from the bar, not visible and disabled. The reason stays in section 2.
4. Embed link rows stay out of the quality menu entirely.
5. A failed P-Stream row switch leaves the menu closed on the still playing state.
6. The CC button stays visible even when the plan has no caption tracks. The old rule that hid it is reversed. With no tracks the button is disabled, with `No subtitles for this source.` as its title and aria-disabled value, and C announces the same string. With tracks present the menu and C behave as designed. This is the maintainer's call from the desktop test, and it supersedes the hidden-button rule in the subtitle menu section and the old no-captions copy deck note.

## 9. Wireframes

Control bar, full width. Brackets group visual clusters.

[ Play | -10s | +10s ]  [ Vol btn + slider ]  12:04 / 1:28:31  ....  [ Q:1080P ] [ CC* ] [ Audio dim ] [ PiP ] [ Full ]

Scrubber above, full width:

--------------------------------------------------O----------------------
12:04 / 1:28:31                                            Q:1080P CC* Audio PiP Full

Quality menu, P-Stream source. * is the check in --ember.

+-------------------------------+
| SOURCE                        |
| * NetMirror 1080P      1080P  |
|   Via proxy, Subtitles (2)    |
|   NetMirror 720P        720P   |
|   Via proxy, No subtitles     |
|   Aether HLS            HLS    |
|   Direct, Subtitles (1)       |
+-------------------------------+
| Proxy streams load through    |
| the loopback proxy.           |
+-------------------------------+

Quality menu, Jellyfin source:

+-------------------------------+
| QUALITY                       |
| * Original             check  |
|   1080p                       |
|   720p                        |
|   480p                        |
+-------------------------------+

Subtitle menu:

+-------------------------------+
| SUBTITLES                     |
|   Off                         |
| * English                     |
|   English SDH                 |
|   Spanish                     |
|   French              Burn-in |
+-------------------------------+

## 10. Tokens

Use Ember tokens before one-off values. Bar surface: rgb(14 11 7 / 0.74) over --panel, border --line-strong, radius --radius-overlay, shadow --shadow-panel. Menus: same surface at 0.96, border --line-strong, radius 12px, shadow --shadow-panel. Title text --ink, secondary --ink-2, muted lines and hints --muted, section headers --muted at 10px uppercase with 0.12em tracking. Check and active dot --ember, hover wash rgb(247 239 227 / 0.09) already in the bar. Badge text 11px semibold with 0.02em tracking in --ink-2, active in --ink. Burn-in tag border rgb(247 239 227 / 0.18), text --ember. Time and counts use the tabular Inter .num class at 13px in --ink-2. Cue style stays: rgb(18 14 10 / 0.86) box, #f7efe2 text. Focus ring is 2px --ember, always visible on menu rows.
