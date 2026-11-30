# Stackfall visual design

## Brief
Subject: stacking falling pieces until the space fills up. Audience: one player, at a desktop or
on a phone held upright.
The design's main job is to keep the stack, the falling piece and its landing spot readable at a glance.
Everything else stays secondary.

The visual world comes from the subject's own vocabulary: **a container port**. The well is a ship's hold,
each cell is the end face of a shipping container, and a yellow gantry crane carries the falling
piece across the top of the hold and lowers it.

## Tokens

| Name | Hex | Role |
| --- | --- | --- |
| Quay concrete | `#C3C7C0` | Background: daylight quay, cool grey (not cream) |
| Hull steel | `#2A323A` | Inside the hold |
| Rim steel | `#3B454E` | Hold frame, cell guides |
| Gantry yellow | `#E8B520` | Crane, painted slot marks, the danger hazard band |
| Ink | `#1F262C` | Text on concrete |
| Chalk | `#F1F2EC` | Text on steel, ghost-piece chalk marks |

Container liveries, one per piece: cobalt `#4A7FD0`, oxide `#CC5A40`, plum `#A064B5`,
green `#4A9A5E`, teal `#2B8A88`, silver `#8A939A`, orange `#E0702A`.
Each is at least 3:1 against hull steel, the WCAG non-text contrast floor, because the stack has to
read at a glance. On concrete they only reach about 2 to 2.5:1, so every container also gets a dark edge.

**Type:** Nimbus Sans Narrow, the condensed grotesque used for container markings. It's built in as
TeX Gyre Heros Condensed, the same URW design under a license that allows bundling.
Bold is for numbers, the title and callouts. Regular is for labels and key help.
The scale follows Bringhurst's classic steps (12 / 18 / 24 / 36 / 48), relative to the cell size.
Labels are in sentence case.

**Layout:** a three-column yard. On the left: the title, the hold slot and key help. In the centre: the hold.
On the right: the next queue, score and progress. A gantry beam spans the full width above the hold,
on legs that frame it. Text is left-aligned in each column, and the side columns sit directly on the concrete
rather than in boxes. Hold and next slots are marked by painted corner ticks, like yard slots.

```
   ════════════[trolley]══════════════════════   gantry beam
 Stackfall   ║  ┏━━━━╱╱╱╱╱╱━━━━┓  ║   Next
             ║  ┃    ┌┴┐       ┃  ║   ⌜ ▣▣▣▣ ⌝
 Hold        ║  ┃    ▣▣▣       ┃  ║    ▣▣ ▣ ▣▣
 ⌜  ▣▣  ⌝    ║  ┃              ┃  ║
             ║  ┃ ▣▣ ▣▣▣▣▣▣▣▣  ┃  ║   Score
 [←][→] move ║  ┃▣▣▣▣▣▣▣▣ ▣▣▣  ┃  ║   48 210
 [Space] drop║  ┗━━━━━━━━━━━━━━┛  ║   Level 4   Lines 31
```

**Upright layout:** on a screen clearly taller than wide (a phone held upright, or a tall window),
the side columns move into a strip above the hold, between the gantry legs. A bar holds the score
with the best under it, then level, lines and any live chain, and leaves its right end for the touch
pause button. Under it are the hold slot, the next slot, and the rest of the queue in a two-by-two
block. The beam and the hold keep their shape below, sized so the hold fills the height. On the title
screen the help moves into the hold, under the start line.

```
 Score         Level Lines        [ ‖ ]
 48 210        4     31
 Best 52 900
 Hold        Next
 ⌜  ▣▣  ⌝   ⌜ ▣▣▣▣ ⌝   ▣▣  ▣
 ⌞      ⌟   ⌞      ⌟   ▣▣ ▣▣▣
 ════════[trolley]══════════
 ║ ┏━━━━╱╱╱╱╱╱━━━━┓ ║
 ║ ┃    ┌┴┐       ┃ ║
 ║ ┃    ▣▣▣       ┃ ║
```

## Principles
- **The one bold element is the crane and the containers.** The crane's trolley follows the piece,
  and its cables and spreader hold the piece, so it's always clear what you're steering.
  Everything around them is quiet.
- **Structure carries information.**
  - The hazard band on the hold's rim gets brighter, and then pulses, as the stack nears the top.
    It's the only ambient motion, and it's there to warn you.
  - Painted slot ticks mark where the held and next pieces sit.
  - Key help is drawn as keycaps.
- **Motion answers actions.**
  - Cleared rows slide out of the hold sideways, the way containers are pulled out.
  - Hard drops kick up concrete dust.
  - Locks flash a brief chalk outline.
  - There are no ambient particles, stars or glow.
- **The title screen is the one choreographed moment.** The crane lowers the name, painted on a 40 ft container
  with a real-looking owner code, down to the floor of the empty hold. It lands with a thud and dust, then the start prompt fades in.
  Reduced motion skips straight to the landed state.
- **The results slip is a manifest,** a punched form torn off a pad. Rows have dotted leaders between label and value.
  The stats are score, best, lines, level, pieces, quads, best combo and play time.
- **Plain copy.** "Bay full", "Press R to play again". Callouts read "Quad" and "Combo x2".
- **Touch controls are yard paint.** On a phone the pause button is a yellow plate with ink bars, like
  the gantry. The pause screen's Resume and the results slip's Play again are the same yellow plates;
  the other pause buttons (Restart, Sound, Music) are chalk outlines on the hold's steel, so there's one
  obvious way on. Every button is at least 48 dp tall. The key help becomes a list of gestures, and
  "Press C to hold a piece" becomes "Flick up to hold".
- `STACKFALL_REDUCED_MOTION=1` turns off screen shake and motion smoothing.

## Sound
The soundtrack belongs to the same quay.
- **Music:** a sea shanty in a lilting 6/8.
  - Tuba and a musette-tuned accordion play oom-pah-pah. The three slightly detuned reeds give it a warm wobble.
  - Bells and the odd gull sit on top.
  - The percussion is made of dock sounds: container thuds, steel clanks and chain shakers.
  - A tin whistle carries an original tune.
  - A ship sounds its horn in the distance when the bridge section starts.
- **Effects** are the yard's machinery: trolley and winch ratchets, the crane motor, containers clanking down,
  ship's bells for clears, a horn for a quad, a steam whistle for level-ups and a foghorn when the bay is full.

## Rejected
- Dusk harbour on a near-black background with a yellow accent. That's the dark-plus-single-accent default.
- Rounded glass panels for the HUD (the "card kit"), all-caps labels, and middle-dot key hints.
  They were all in the first version.
- Bay-plan row and tier numbering along the hold. It's authentic, but players don't need it.
