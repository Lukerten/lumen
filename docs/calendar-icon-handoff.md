# Calendar app icon: designer handoff

## The brief in one paragraph

Lumen is a Linux desktop shell (a Quickshell status bar on Wayland, typically Hyprland). Calendar is its standalone calendar app: a window with a month and week view, an agenda sidebar and an event editor. It needs an app icon that shows up in launchers, the application menu, the task switcher and the desktop entry. Name: **Calendar**. There is no existing logo or brand mark to match.

## What we need back

| # | Deliverable | Spec |
|---|---|---|
| 1 | Full-colour master | SVG, `viewBox="0 0 512 512"`, transparent background |
| 2 | Symbolic icon | SVG, single colour (black, with opacity for shading), 16 px grid, for panels and menus |
| 3 | PNG exports | 16, 22, 24, 32, 48, 64, 128, 256, 512 px, transparent background |
| 4 | Source file | Figma or Inkscape file the SVGs came from |

Plus a short note on the colours used (hex values) and anything that needs a font.

## File and naming rules

Install paths follow the freedesktop icon theme layout, so the files drop into `share/icons/hicolor` unchanged:

- `scalable/apps/calendar.svg` (full colour master)
- `scalable/apps/calendar-symbolic.svg` (symbolic)
- `16x16/apps/calendar.png` through `512x512/apps/calendar.png`, one folder per size

SVG rules:
- No embedded raster images. Convert text to outlines.
- No baked-in drop shadows or glows in the SVG or the PNGs. Launchers add their own.
- Keep the SVG simple (few groups, no filters that a basic renderer would drop).

## Where the files go in the repo

Everything lives under the calendar app, so the nix build (which reads from `tools/`) picks it up:

```
tools/apps/calendar/assets/
  icons/hicolor/
    scalable/apps/calendar.svg            # full-colour master
    scalable/apps/calendar-symbolic.svg   # symbolic
    16x16/apps/calendar.png
    22x22/apps/calendar.png
    24x24/apps/calendar.png
    32x32/apps/calendar.png
    48x48/apps/calendar.png
    64x64/apps/calendar.png
    128x128/apps/calendar.png
    256x256/apps/calendar.png
    512x512/apps/calendar.png
  source/                                 # Figma or Inkscape file, if kept in git
```

- The `icons/hicolor/` tree is the freedesktop icon theme layout, so it can be copied as-is into `$out/share/icons/`.
- Put the source file in `source/` only if it is small enough for git. Otherwise, send it separately and leave the folder out.
- The files are in place and staged in git. The flake only copies git-tracked files into the build, so any new asset must be tracked (`git add`) before `nix build` can see it.

## Visual constraints

- **Works in any colour scheme.** The app and the bar take their colours from a Base16 palette that the user chooses, so the full-colour icon must not depend on one fixed palette. Use one neutral base and at most one accent. The symbolic version must be recolourable: one colour, nothing else.
- **Dark first, but readable on light.** Lumen's default look is dark, but users pick their own palette. Check both backgrounds.
- **Small sizes first.** Test at 16 and 24 px. Mark-level detail (tiny numerals, thin strokes, dense grids) will not survive there. Set minimum stroke weights for the 16 px symbolic version.
- **Shape.** Let the designer decide between a square-ish page, a rounded tile, or a free glyph. Lumen's UI uses rounded corners (default radius 10), so a rounded silhouette would fit the rest of the system.
- **Keep it generic.** Avoid the look of other products: the red date tile, the Google "31" tile, or any other vendor's calendar iconography. Do not use trademarked marks or fonts.
- **Text.** Avoid text in the icon. At 16 px it will not be legible. If a date numeral is used, keep it to one or two digits at a large size.

## Grid and padding

- Design the full-colour master on a 48-unit grid, with a 2-unit margin on every side and key edges on whole units.
- Keep the main shape inside the live area so the icon does not look bigger than its neighbours in a launcher.

## Where it gets used

1. **Desktop entry** (`nix/packages/calendar.nix`). The entry is named "Calendar" and currently uses the placeholder icon name `x-office-calendar`. Once the icon is installed, set `icon = "calendar"` there.
2. **Window** (`tools/apps/calendar/ui/app.slint`). The window title is "Calendar". Icons on the window itself are not set by the app today.
3. **Lumen bar and menus.** The calendar overview in the bar opens the same app; it may show the icon later.

The install step is in `nix/packages/calendar.nix` (`postInstall` copies `assets/icons/hicolor` into `$out/share/icons/`), and the desktop entry uses `icon = "calendar"`.

## Acceptance checklist

- [ ] Full-colour SVG renders correctly in a plain SVG viewer (no missing outlines or filters).
- [ ] Symbolic SVG is one colour and recolours cleanly.
- [ ] PNGs exist at all nine sizes and look right at 16 and 24 px.
- [ ] Looks right on a dark background and a light one.
- [ ] Uses no text, no trademarked marks, no third-party calendar iconography.
- [ ] Source file is included and the colours are listed.

## Open questions for the product owner

- Is the accent colour fixed (for example, a specific hex) or should it follow the user's Base16 accent?
- Should there be a wordmark variant for the bar, or only the app icon?
- Is a light-theme variant needed, or is the dark-first design enough for now?
