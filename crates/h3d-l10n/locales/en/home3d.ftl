# home3d's English pack: the reference every other pack is compared with, and the fallback of each of their
# messages (journal/D-017). An identifier names where the text appears, its first word the area
# (`menu-`, `settings-`…); a variable is in snake_case, as the `t!` call names it.

# The pack's language, in its own words: how the settings list it.
language-name = English

# The decimal separator of numbers, as the app writes them (`h3d_l10n::number`).
number-decimal-separator = .

## The menus

menu-file = File
menu-edit = Edit
menu-view = View
menu-settings = Settings…
# Beside home3d's name on the menu bar.
menu-version = v{ $version }
file-new = New
file-open = Open…
file-demos = Demos
file-demo-sample = A sample house
file-demo-roofs = Roofs
file-import-assets = Import assets…
file-save = Save
file-save-as = Save as…
file-export = Export…
file-export-drawing = Export drawing…
file-import-report = Import report…
edit-delete-selection = Delete the selection
edit-duplicate-selection = Duplicate the selection
edit-clean-up-walls = Clean up walls
edit-align-with-below = Align with the storey below
edit-materials = Materials…
edit-copy-above = Copy to the storey above
edit-copy-below = Copy to the storey below
edit-copy-to-level = Copy to the level
edit-copy-walls-below = Copy the walls of the storey below
edit-copy-walls-below-hint = Its outer walls, without their doors and windows, those drawn here already passed over; a wall reaching the top of its storey reaches the top of this one
view-reset = Reset views
view-orbit = Orbit
view-walk = Walk
view-storeys = Storeys…
view-plan-content = Plan content
view-roof-plan = Roof plan
view-elements = Elements…
view-diagnostics = Diagnostics…
# The Level menu, before a project is open; then named after the level shown.
level-menu = Level
level-menu-shown = Level: { $level }
level-import-underlay = Import underlay…
history-undo = Undo
history-redo = Redo
# `edit`: the edit's own name.
history-undo-named = Undo: { $edit }
history-redo-named = Redo: { $edit }
views-3d = 3D view
views-plan = Plan view
views-both = 3D and plan

## The plan's families, as View > Plan content lists them

family-underlays = Underlays
family-rooms = Rooms
family-slab-openings = Slab openings
family-stairs = Stairs
family-walls = Walls
family-openings = Doors and windows
family-objects = Objects
family-roofs = Roofs
family-dimensions = Dimensions
family-texts = Texts
family-identifiers = Identifiers
family-beyond = Beyond the cut
family-cut = Walls cut
family-cut-slab = Slabs cut

## The windows' titles

window-elements = Elements
window-diagnostics = Diagnostics
window-import-report = Import report
window-storeys = Storeys
window-materials = Materials
window-export-drawing = Export drawing
window-message = Message

## The status bar

status-no-project = Open a project from the File menu, or one of its demos
status-3d = 3D view: drag to turn, two fingers or a right drag to pan, pinch or scroll to zoom; tap to select
status-plan = In the plan, tap to select, drag to pan, pinch or scroll to zoom; Edit mode to change it
# `count` elements copied to the level named `level`.
news-copied = Copied { $count } { $count ->
        [one] element
       *[other] elements
    } to { $level }
news-exported = Exported { $file }
news-saved-as = Saved as { $file }
# `cause`: the system's or the browser's own words.
error-not-kept = not kept in this browser: { $cause }
error-not-saved = cannot be saved: { $cause }
failure-read = { $file }: cannot be read: { $cause }
failure-written = { $file }: cannot be written: { $cause }
failure-not-listed = the projects kept cannot be listed: { $cause }
# `count` projects, their `names` joined.
failure-not-removed = { $count ->
        [one] { $names }: not removed: { $cause }
       *[other] { $names }: not removed: { $cause }
    }
failure-nothing-kept = { $name }: cannot be read back: nothing kept under this name
failure-not-kept = { $name }: not kept in this browser: { $cause }
failure-not-renamed = { $name }: not renamed: { $cause }
failure-files-unreadable = { $name }: its files cannot be read: { $cause }
failure-model-unreadable = { $name }: its model cannot be read: { $cause }
# Between two messages on the status bar's one line.
list-separator = {"; "}
failure-not-read-back = { $name }: cannot be read back: { $cause }

## Saving, and the question before changes are lost

saving-in-browser = Saving in this browser…
saving-failed = Not saved in this browser
saving-unsaved = Changes not saved
saving-kept-as = Saved in this browser as { $name }
saving-once-edited = Saved in this browser once edited
saving-not-yet = Not saved in this browser yet
# `date`: when, in the viewer's time.
saving-last-saved = Last saved { $date }
saving-save-again = Save again
ask-title = Save the changes?
ask-body = The project open has changes that are not saved.
ask-save-first = Save first
ask-export-first = Export first
# `action`: what the user asked for, which would lose the changes.
ask-discard = { $action ->
        [open] Open the other project without saving
        [new] Begin a new project without saving
       *[quit] Quit without saving
    }

## The projects a browser keeps

kept-menu = In this browser
kept-autosave = Autosave
kept-autosave-hint = Save in this browser after every edit, rather than on Save
kept-none = No project kept yet.
kept-manage = Manage…
kept-window = Projects in this browser
kept-date-unknown = date unknown
kept-rename = Rename…
kept-select-all = Select all
kept-select-none = Select none
kept-delete-selected = Delete the selected…
# `count` projects chosen; `name`, the one's when there is one.
kept-delete-title = { $count ->
        [one] Delete { $name }?
       *[other] Delete { $count } projects?
    }
kept-delete-warning = This cannot be undone. Export a project first to keep a copy.
kept-delete-button = { $count ->
        [one] Delete project
       *[other] Delete projects
    }
kept-name = Name
kept-save-as-title = Save a copy in this browser
kept-save-as-button = Save a copy
kept-save-as-busy = A save is under way: try again once it is done.
kept-new-name = New name
kept-rename-button = Rename
kept-name-empty = A name cannot be empty.
kept-name-taken = { $name } is already taken.

## A project opening

loading-opening = Opening { $name }
loading-reading = Reading the file…
loading-fetching = Reading from this browser…
loading-importing = Importing from Live Home 3D…
loading-project = Reading the project…
loading-building = Building the 3D view…
# `seconds`: already written with its decimals.
loading-seconds = { $seconds } s

## The settings window

settings-title = Settings
settings-language = Language:
# Automatic: the language the browser (the system, natively) prefers, among the packs; `language` is its name.
settings-language-automatic = Automatic ({ $language })
settings-doors-and-windows = Doors and windows:
settings-symbols-french = French symbols
settings-symbols-lh3d = Live Home 3D's look
settings-keyboard = Keyboard:
settings-hidden-in-plan = Hidden elements in the plan:
settings-hidden-greyed = Greyed, still selectable
settings-hidden-gone = Gone from the plan
settings-walls-see-through = Walls see-through in the edit mode
settings-assets-directory = Assets directory
settings-assets-directory-hint = a folder of .glb exports
settings-detailed-directory = Detailed assets directory
settings-detailed-directory-hint = assets-hd, from cargo xtask assets --detail
settings-read-again = Read again

## Shared

close = Close
cancel = Cancel

## Shared by the tools and the side panel

duplicate = Duplicate
# `text`: what was typed.
not-a-length = not a length: { $text }
not-an-angle = not an angle: { $text }
not-a-coordinate = not a coordinate: { $text }
# Between the items of a list in a sentence.
list-comma = {", "}
# A file named, and why it went nowhere.
file-why = { $file }: { $why }
# The site, as a level is named in a sentence.
level-site = site
# `what` laid on a roof of the level `level`, not the one shown.
laid-elsewhere = { $what } placed on a roof of the { $level }, and kept there

## The edit mode's panel

edit-mode = Edit mode
tool-add = Add
tool-add-hint = Then a kind, to add one
tool-select = Select
tool-select-several = Select several
tool-select-hint = Tap again to select several: a tap adds or takes out, a drag draws a rectangle selecting what it holds; shift does as much
tool-split = Split
tool-merge = Merge with…
tool-force-merge = Force merge
tool-split-merge-disabled = Select a wall or a room first
tool-align-with-below = Align with below
tool-align-with-below-hint = Line the selected wall up on the wall of the storey below under it
# `kind`: the kind a button adds, or narrows Select to.
tool-kind = { $kind ->
        [wall] Wall
        [door] Door
        [window] Window
        [opening] Opening
        [room] Room
        [slab-opening] Slab opening
        [slab] Slab
        [object] Object
        [stair] Stair
        [roof] Roof
        [measure] Measure
       *[text] Text
    }
# What a point snapped to, beside it in the plan.
snap-name = { $target ->
        [end] end
        [corner] corner
        [side] side
        [axis] axis
        [face] face
        [square] square
       *[step] step
    }
snap-name-below = { $target ->
        [end] end
        [corner] corner
        [side] side
        [axis] axis
        [face] face
        [square] square
       *[step] step
    } below

## The Wall tool

wall-tool = Wall tool
wall-thickness = Wall thickness (m)
wall-height = Wall height (m)
wall-alignment = Alignment
wall-by-left = Left
wall-by-left-hint = The points give the wall's left face, looking along it: the wall lies right of them
wall-by-axis = Axis
wall-by-axis-hint = The points give the wall's axis: the wall lies astride them
wall-by-right = Right
wall-by-right-hint = The points give the wall's right face, looking along it: the wall lies left of them
wall-by-kept = The walls being drawn keep the line they started with
wall-right-angle = Right angle
wall-right-angle-hint = Each wall square to the one before, the first to the plan's axes; shift does as much
wall-next-length = Next length (m)
wall-next-angle = Next angle (°)
wall-point-x = x (m)
wall-point-y = y (m)
wall-aim-first = aim the wall first: point or drag where it goes
wall-no-chain = a length goes on from the last point drawn: tap where the wall starts first
wall-too-sharp = the corner is too sharp for walls drawn by a face: turn less, or draw them by their axis
wall-inside = the wall would run inside another wall along it: start it on that wall's face, or change its alignment
# `which`: the wall drawn, the one before it, or the first of the chain, closing it.
wall-too-short = { $which ->
        [new] the wall would be too short for its thickness at this corner: tap farther on
        [before] the wall before would be too short for its thickness at this corner: turn less sharply here
       *[first] the first wall would be too short for its thickness at this corner: turn less sharply here
    }
wall-values-thickness = Thickness (m)
wall-values-start-height = Start height (m)
wall-values-end-height = End height (m)
wall-values-length = Length (m)
wall-values-apex-height = Apex height (m)
wall-up-to-roof = Up to the roof
wall-up-to-roof-hint = Its top follows the underside of the roof over it, whatever its pitch; its heights hold where the roof does not reach
wall-up-to-roof-none = No roof lies over this wall, on its level or the level above

## The Door, Window and Opening tools

# `kind`: door, window or opening.
opening-tool = { $kind ->
        [door] Door tool
        [window] Window tool
       *[opening] Opening tool
    }
# `size`: width, height or sill.
opening-tool-size = { $kind ->
        [door] Door
        [window] Window
       *[opening] Opening
    } { $size ->
        [width] width
        [height] height
       *[sill] sill
    } (m)
opening-roof-window-width = Roof window width (m)
opening-roof-window-length = Roof window length (m)
opening-off-wall-window = tap on a wall, or on a roof's slope, to place it there
opening-off-wall = tap on a wall to place it there
opening-wall-hidden = this wall is hidden: show it first
opening-no-room = no room for { $kind ->
        [door] a door
        [window] a window
       *[opening] an opening
    } on this wall
opening-wall-too-low = this wall is too low for { $kind ->
        [door] a door
        [window] a window
       *[opening] an opening
    }
opening-fit-moved = moved beside what stands where tapped
# `width`, `height`: metres, written already.
opening-fit-narrowed = narrowed to { $width } m to fit its stretch of wall
opening-fit-lowered = lowered to { $height } m, the wall's height
# `changes`: what was changed to fit, listed.
opening-fitted = { $kind ->
        [door] Door
        [window] Window
       *[opening] Opening
    } { $changes }
opening-width = Width (m)
opening-height = Height (m)
opening-sill = Sill (m)
opening-needs-size = an opening needs a width and a height
opening-no-room-for-copy = no room for a copy beside it on its wall

## The Room, Slab opening and Slab tools

region-room-tool = Room tool
region-slab-tool = Floor slab tool
region-fill = Fill from the walls
region-draw-corners = Draw corners
region-slab-by-corners = Drawn corner by corner
region-slab-rests-below = Rests on the walls below too
region-slab-rests = Rests on these walls
region-remove-slab = Remove the slab
region-no-slab = No floor slab on this level
region-slab-thickness = Thickness (m)
region-site-no-slab = the site has no floor slab: show a storey
region-tap-inside-closed = tap inside walls that close all round
region-tap-inside-or-on = tap inside or on the walls
region-storey-below = the storey below
# `below`: the storey below's name.
region-slab-there-below = Slab already there under these walls and { $below }'s: for a room's floor, tap inside the walls with the Room tool
region-slab-there = Slab already there under these walls: for a room's floor, tap inside the walls with the Room tool
region-slab-set-below = Floor slab set under the outer faces of these walls and of { $below }'s, on which it rests; the floor seen in a room is the Room tool's
region-slab-set = Floor slab set under the outer faces of these walls; the floor seen in a room is the Room tool's
region-sides-cross = its sides cross: take back a corner (Backspace) or start again
region-slab-removed = Floor slab removed: lay it again with this tool
# A gap in the walls: its `width` (with its unit), its middle at `x`, `y` (metres), where it `lies`.
region-gap = { $width } at ({ $x }, { $y }) m{ $lies ->
        [across] { " " }between these walls and { $below }'s
        [below] { " " }on { $below }'s walls
       *[here] {""}
    }
# `count` gaps, listed in `gaps`; `elsewhere`: whether one lies on the storey below's walls.
region-leak = the walls leak through { $count ->
        [one] a gap of { $gaps }
       *[other] { $count } gaps: { $gaps }
    }, marked in red: close { $count ->
        [one] it
       *[other] them
    }{ $elsewhere ->
        [yes] { " " }where { $count ->
            [one] it lies
           *[other] they lie
        }, then tap again, or draw the floor's corners (Draw corners)
       *[no] , then tap again
    }
room-floor-offset = Floor offset (m)

## The Roof tool

roof-tool = Roof tool
roof-over-walls = Over the walls
roof-over-room = Over a room
roof-over-regions = Over regions
roof-rectangle = A rectangle
roof-by-corners = By its corners
roof-done = Done
roof-done-hint = Roof the outline drawn, or the regions chosen
roof-done-disabled = Tap three corners or more first, or a region
roof-shape-gable = Gable
roof-shape-hip = Hip
roof-shape-shed = Shed
roof-shape-flat = Flat
roof-shape-gambrel = Gambrel
roof-shape-mansard = Mansard
roof-shape-jerkinhead = Jerkinhead
roof-shape-dutch-gable = Dutch gable
roof-shape-saltbox = Saltbox
roof-template = Template
roof-level-ridges = Ridges at one height
roof-level-ridges-hint = A narrower wing's slopes made steeper until its ridge meets the highest at the pitch below (the widest wing's), never past 75°, a bay shorter than it is wide left as it is; unchecked, or where the roof would not close so, every wing at that pitch, a narrower one's ridge lower
roof-ridges-not-levelled = Ridges left at two heights: the roof does not close with them at one
roof-apply-template = Apply to the roof
roof-apply-template-hint = The roof selected made again from the template and the pitch below, its ridge kept, each side keeping its overhang, thickness and materials, its windows where they still fit and its panels where it still slopes
roof-apply-template-disabled = Select a roof first
roof-template-removed = { $windows ->
        [0] { $panels ->
                [0] { "" }
                [one] Template applied: the side's panels removed, the side no longer sloped
               *[other] Template applied: { $panels } sides' panels removed, those sides no longer sloped
            }
        [one] Template applied: a window that no longer fits removed{ $panels ->
                [0] { "" }
                [one] , and the panels of a side no longer sloped
               *[other] , and the panels of { $panels } sides no longer sloped
            }
       *[other] Template applied: { $windows } windows that no longer fit removed{ $panels ->
                [0] { "" }
                [one] , and the panels of a side no longer sloped
               *[other] , and the panels of { $panels } sides no longer sloped
            }
    }
roof-pitch = Pitch (°)
roof-overhang = Overhang (m)
roof-thickness = Thickness (m)
roof-side-pitch = Side pitch (°)
roof-side-overhang = Side overhang (m)
roof-side-thickness = Side thickness (m)
roof-window = Roof window
roof-window-width = Width (m)
roof-window-length = Length up the slope (m)
roof-window-off-slope = a roof window must lie within its slope: tap further from its edges, or make it smaller
roof-on-a-storey = a roof stands on a storey: show one
roof-tap-inside-room = tap inside a room
roof-tap-inside-walls = tap inside or on the walls, which must close all round
roof-walls-leak = the walls leak through a gap of { $width } m at ({ $x }, { $y }): close it to roof them
roof-rectangle-flat = a rectangle needs a width and a length: tap its opposite corner, off the first's line
roof-outline-crosses = the outline crosses itself: take back a corner
# `refused`: the generator's reason, in its own words.
roof-no-gable = no gable roof over this outline ({ $refused }): Hip roofs it
roof-no-walls = no walls here nor below: draw the roof by its corners
roof-regions-apart = the regions chosen are not joined, or the walls changed: choose regions side by side again
roof-previous-side = Previous side
roof-next-side = Next side
roof-side-of = Side { $side } of { $count }
roof-every-slope-pitch = Pitch of every slope (°)
roof-corner-of = Corner { $corner } of { $count }
roof-no-corner = No corner chosen
roof-remove-corner = Remove the corner
roof-remove-corner-hint = Joins the two sides meeting at the corner chosen, the first's settings kept; a corner is chosen by a tap on it in the edit mode
roof-sloped-side = Sloped side
roof-gable-side = Gable side
# `code`: the kind's number in the LH3D file.
roof-side-hole = An open side: left open, no wall closing it
roof-upright-side = Vertical side
roof-upright-over-another = A vertical side stands over another segment: as a side's first, it is a gable
roof-no-pitch = Only a sloped side has a pitch
roof-open-side = Open side
roof-gable-first-only = A gable stands on the floor, closed by walls: only a side's first segment; over another, a vertical side is the roof's own
roof-lower-segment = Lower segment
roof-higher-segment = Higher segment
roof-segment-of = Segment { $segment } of { $count }, from the eaves
roof-add-segment-above = Add a segment above
roof-add-segment-below = Add a segment below
roof-remove-segment = Remove the segment
roof-segment-height = Segment height (m)
roof-top-segment-no-height = The top segment rises as far as the roof does
roof-side-other = A side of a kind Live Home 3D gave ({ $code }), not built here: a gable once the roof is edited
roof-same-for-every-side = Same for every side
roof-same-for-every-side-hint = This side's overhang and thickness for every side, its pitch for every sloped one
roof-elevation = Elevation (m)
roof-turn-quarter = Turn a quarter
roof-turn-quarter-hint = Each side takes what the side before it held, its segments and windows with it: a gable roof's ridge turned
roof-turn-quarter-disabled = A roof built here of four sides; edit an imported roof's side first
roof-close-gables = Close the gables with walls
roof-close-gables-hint = Walls along each gable up to the roof's underside, raising those there: a door or a window goes in them as in any wall
roof-close-gables-disabled = A roof built here with a gable side; edit an imported roof's side first
# `edit`: the edit's name, said as done.
roof-gables-closed = { $edit }: they rise to the roof, following it if it changes
roof-made-gables = The roof is built from its sides now: { $count } of a kind Live Home 3D gave made gables, or vertical sides over another segment
roof-closing-openings-gone = The walls closing a gable no longer there were given back: { $count ->
        [one] { $count } door or window in the walls the closing had put removed
       *[other] { $count } doors or windows in the walls the closing had put removed
    }

## The Stair tool

stair-tool = Stair tool
stair-straight = Straight
stair-l = L
stair-u = U
stair-turns = Turns
stair-left = Left
stair-right = Right
stair-risers = Risers
stair-width = Stair width (m)
stair-going = Going (m)
stair-well = Well (m)
stair-way-up = Way up (°)
# `height`: centimetres, written already.
stair-riser = Riser: { $height } cm
stair-no-rise = No floor above to climb to
stair-no-rise-here = No floor above to climb to: show a storey to place a stair on it
stair-shape-straight = Shape: straight
# `turn`: left or right.
stair-shape-l = Shape: L, turning { $turn ->
        [left] left
       *[right] right
    }
stair-shape-u = Shape: U, turning { $turn ->
        [left] left
       *[right] right
    }, a well of { $well } m
stair-sizes = Width: { $width } m, going: { $going } m

## Objects

object-replace = Replace with…
object-angle = Angle (°)
object-tilt = Tilt (°)
object-above-floor = Above floor (m)

## The Measure and Text tools, and what they place

measure-tool = Measure tool
measure-next-offset = Next offset (m)
measure-offset = Offset (m)
text-tool = Text tool
text-tool-size = Text size (m)
# What a new free text says, until the side panel changes it.
text-new = Text
text-content = Content
text-size = Size (m)
text-angle = Angle (°)
room-name = Room name

## Splitting and merging

split-not-on-wall = not on the selected wall: tap it where to cut it
split-room-edge = tap the room's edge where the cut begins
split-inside-room = a cut stays inside its room
merge-no-wall = no other wall there
merge-no-room = no other room there
# `error`: why the walls do not merge as they are.
merge-force = { $error }: tap Force merge to merge them anyway

## Underlays

underlay-not-a-picture = not a picture this app reads (a PNG or a JPEG)
underlay-too-large = too large to read here ({ $width } × { $height } px): reduce it to { $longest } px or so first
underlay-unreadable = cannot be read: { $cause }
underlay-not-stored = cannot be stored: { $cause }
underlay-reduced = { " " }(reduced from { $from_width } × { $from_height } px to { $width } × { $height })
underlay-not-png = { $file }: PNG or JPEG only for an underlay; convert a PDF or a HEIC photo to one first
# `reduced`: `underlay-reduced`, or nothing.
underlay-imported = { $file }: an underlay of { $level }{ $reduced }; place it from the side panel, find it again in View > Storeys… or View > Elements
underlay-replaced = { $file }: the underlay's new picture{ $reduced }
underlay-gone = { $file }: the underlay to replace is gone
underlay-angle = Underlay angle (°)
underlay-opacity = Underlay opacity
underlay-width = Underlay width (m)
underlay-level = Underlay level
underlay-scale = Scale by two points
underlay-match = Place on two points
underlay-show-level = Show its level to place it
underlay-replace = Replace picture…
underlay-replace-hint = A new picture in its place: its middle, width and turn kept, its height following
underlay-finish-placing = Finish placing it first
underlay-outside = tap a point of the picture: this one lies outside it
underlay-too-near = too near the first point: tap another, farther from it
underlay-second-moved = The second point moved there
underlay-placing = Placing the underlay
underlay-distance = Distance (m)
underlay-apply-distance = Apply the distance
underlay-take-back = Take back a point
underlay-distance-number = type the distance in metres: a number
status-underlay-scale-first = Scale: tap a first point of the picture, whose distance to another you know; Select or Escape to stop
status-underlay-scale-second = Scale: tap a second point of the picture; Select or Escape to stop
status-underlay-scale-distance = Scale: type the distance between the two points in the side panel, then Enter; a tap on the picture moves the second point; Select or Escape to stop
# `rank`: first or second.
status-underlay-match-picture = Place: tap a { $rank ->
        [first] first
       *[second] second
    } point of the picture; Select or Escape to stop
status-underlay-match-plan = Place: tap where that point goes in the plan: a wall's corner, a point of the storey below's underlay; Select or Escape to stop

## The edit mode's tools, as the status bar explains them

# `kind`: the kind Select is narrowed to (`wall`, `door`…), named with its article.
kind-indefinite = { $kind ->
        [wall] a wall
        [door] a door
        [window] a window
        [opening] an opening
        [room] a room
        [slab-opening] a slab opening
        [slab] a floor slab
        [object] an object
        [stair] a stair
        [roof] a roof
        [measure] a measurement
       *[text] a text
    }
status-select-several = Select several: tap an element to add it to the selection or take it out, drag a rectangle to add what it holds, tap nothing to clear; Delete removes them all
status-select-several-narrowed = Select several: tap an element to add it to the selection or take it out, drag a rectangle to add what it holds, tap nothing to clear; Delete removes them all; only { $kind }, the rest passed by
status-add = Add: choose what to add, among the kinds under Add and Select
status-select-narrowed = Select: tap { $kind } to select it, the rest passed by; tap its kind again to select any element
# `then`: what the selection allows besides.
status-select = Select: tap an element to select it, tap Select again to select several; drag a wall, an opening, an object or a handle to move it; { $then ->
        [wall-below] Split, Merge with… and Align with below act on the wall selected
        [wall] Split and Merge with… act on the wall selected
        [room] Split and Merge with… act on the room selected
        [object] drag the object's handle to turn it, by 15°
       *[none] select a wall or a room to Split it
    }
status-split-wall = Split: tap the selected wall where to cut it; Select or Escape to stop
status-split-cutting = Split: tap inside the room to bend the cut, on its edge to end it; Backspace takes back a point, Escape ends it
status-split-room = Split: tap the room's edge where the cut begins; Select or Escape to stop
status-force-merge = Force merge: tap it to merge the walls anyway, straight from the far end of one to the other's; a tap in the plan tries another wall
status-merge-wall = Merge with…: tap a wall in line with the selected one, end to end, to merge it in; Select or Escape to stop
status-merge-room = Merge with…: tap a room touching the selected one to merge it in; Select or Escape to stop
status-door = Door: tap a wall to place a door there
status-window = Window: tap a wall, or a roof's slope, to place a window there
status-opening = Opening: tap a wall to place an opening there
# `object`: the catalogue's label of the object chosen.
status-object = Object: tap where the { $object } goes
status-object-none = Object: choose one in the catalogue
status-stair-no-rise = Stair: no floor above to climb to
status-stair-started = Stair: tap the way it climbs; its shape and risers are in the side panel
status-stair = Stair: tap where it starts, the middle of its first riser
# `region`: the Room, Slab opening or Slab tool.
status-region-drawing = { $region ->
        [room] Room
        [slab-opening] Slab opening
       *[slab] Slab
    }: tap the next corner; the first closes the outline, the last ends it; Backspace takes one back
status-region-corners = { $region ->
        [room] Room
        [slab-opening] Slab opening
       *[slab] Slab
    }: tap its corners one by one
status-room-fill = Room: tap in a space walls enclose to fill a room there
# `below`: the storey below's name.
status-slab-fill-below = Slab: tap inside the walls to lay the storey's floor slab under the outer faces of its walls and of those below on { $below }, on which it rests (a room gives the floor seen); drag its corners to move them
status-slab-fill = Slab: tap inside the walls to lay the storey's floor slab under their outer faces (a room gives the floor seen); drag its corners to move them
status-roof-room = Roof: tap inside a room to roof it, on the storey's top; with no wall under it, on its floor
status-roof-walls = Roof: tap inside the walls to roof them, along their outer faces, on the storey's top; on a storey without walls, those below, on its floor
status-roof-regions-more = Roof: tap more regions to add them, one chosen to let it go; Done roofs them
status-roof-regions = Roof: tap the regions the walls enclose to roof together (a garage and its utility room), then Done
status-roof-rectangle-second = Roof: tap the opposite corner; Escape drops the first
status-roof-rectangle = Roof: tap a corner of the rectangle to roof, then the opposite one
status-roof-corners-more = Roof: tap the next corner; the first, or Done, closes the outline, the last ends it; Backspace takes one back
status-roof-corners = Roof: tap the outline's corners one by one; on the storey's top where its walls stand under it, else on its floor
status-text = Text: tap where a text goes; the side panel changes what it says, its size and its angle
status-measure = Measure: tap where the measurement starts
status-measure-end = Measure: tap where it ends; Escape or a tap on its start drops it
status-measure-line = Measure: tap where its line goes, or type its offset then Enter; Escape or another tool drops it
status-wall = Wall: tap where the wall starts; shift or Right angle squares it
status-wall-chaining = Wall: tap where it ends, or type its length then Enter; tap the last point to stop, the first to close; shift or Right angle squares it
# The point the next tap would take: `x`, `y` in metres, written already; `target`, what it snapped to.
status-wall-at = { $base }. At ({ $x }, { $y }) m
status-wall-on = { $base }. At ({ $x }, { $y }) m, on { $target ->
        [end] a wall's end
        [corner] a corner
        [side] an opening's side
        [axis] a wall's axis
        [face] a wall's face
        [square] a right angle, by the centimetre
       *[step] a step of 15° and 1 cm
    }
status-wall-on-below = { $base }. At ({ $x }, { $y }) m, on { $target ->
        [end] a wall's end
        [corner] a corner
        [side] an opening's side
        [axis] a wall's axis
        [face] a wall's face
        [square] a right angle, by the centimetre
       *[step] a step of 15° and 1 cm
    }, on the storey below

## The project, its levels and elements

project-new = New project
# A bundle's file name, when the project has none.
project-file-stem = project
project-not-one = { $file }: not a project (a .{ $extension } bundle or a Live Home 3D .lhzd)
no-project-open = No project open.
level-site-name = Site
# A storey without a name, and a new storey: its technical name, `rank` its rank from the ground, signed (+1, -1).
level-storey-rank = L{ $rank }
# `kind`: an element's kind, as the element list and the side panel name it.
element-kind = { $kind ->
        [wall] Wall
        [door] Door
        [window] Window
        [opening] Opening
        [room] Room
        [slab-opening] Slab opening
        [roof] Roof
        [roof-window] Roof window
        [object] Object
        [dimension] Dimension
        [panel] Panel
        [underlay] Underlay
        [stair] Stair
        [text] Text
       *[floor-slab] Floor slab
    }
element-kinds = { $kind ->
        [wall] Walls
        [door] Doors
        [window] Windows
        [opening] Openings
        [room] Rooms
        [slab-opening] Slab openings
        [roof] Roofs
        [roof-window] Roof windows
        [object] Objects
        [dimension] Dimensions
        [panel] Panels
        [underlay] Underlays
        [stair] Stairs
        [text] Texts
       *[floor-slab] Floor slabs
    }
# `why`: the importer's words.
report-left-out = { $count } × { $why }: left out
report-wall-joins = Wall joins: { $within } of { $corners } corners within 1 cm of LH3D's

## What the side panel says of the selection

# Lengths with their unit, numbers written already.
describe-area = Area: { $area } m²
describe-length = Length: { $length }
describe-thickness = Thickness: { $thickness }
describe-height = Height: { $height }
describe-height-apex = { $start } up to { $apex } then { $end }
describe-height-range = { $start } to { $end }
describe-width = Width: { $width }
describe-sill = Sill: { $sill }
describe-size-3 = Size: { $x } × { $y } × { $z } m
describe-size-2 = Size: { $x } × { $y } m
describe-sectional = Sectional leaf
describe-fixed = Fixed glazing
describe-leaves = Leaves: { $count }{ $sliding ->
        [yes] , sliding
       *[no] {""}
    }
describe-hinges = Hinges: { $end ->
        [start] start side
       *[end] end side
    }
describe-opens = Opens to: { $face ->
        [left] left face
       *[right] right face
    }
describe-picture = Picture: { $file }
describe-risers = Risers: { $flights }
describe-riser-height = Riser height: { $height } cm of a { $rise } m rise
describe-free-text = Free text
describe-letters = Letters: { $size } m high
describe-lh3d-shape = Shaped as Live Home 3D drew it, until a side changes
describe-not-built = Not built: { $refused }
describe-on-slope = On its slope: { $width } by { $length } m

## The side panel

side-no-project = No project yet: open a .h3d or a Live Home 3D .lhzd from File, or drop one here.
side-id = Id: { $id }
side-delete = Delete
side-copy-id = Copy id
side-hide = Hide
side-show = Show
side-hidden-with-host = Hidden with its host
side-slab-not-hidden = The floor slab: no element to hide
side-elements = { $count } elements
# `count` elements of the `kind`.
side-kind-count = { $count } × { $kind }
side-one-element = One element's: select it alone
side-flip-hinges = Flip hinges
side-sectional-no-hinges = A sectional leaf has no hinges
side-sliding-no-hinges = Sliding leaves have no hinges
side-two-leaves = Two leaves hang from both jambs
side-flip-side = Flip side
side-sliding-no-face = Sliding leaves open to neither face
side-fixed-no-hinges = Fixed glazing has no hinges
side-fixed-no-face = Fixed glazing opens to neither face
side-fixed-no-slide = Fixed glazing does not slide
side-leaves = Leaves:
side-sectional-one = A sectional leaf is one
side-mesh-hanging = The 3D shows this hanging
side-mesh-hanging-hint = Say that the mesh in 3D hangs as set here, so that flips turn it too
side-sliding = Sliding
side-sectional-runs-up = A sectional leaf runs up, not along
side-sectional = Sectional
side-sectional-hint = A garage door of horizontal sections, running up under the ceiling
side-sectional-door-only = Only a door has a sectional leaf
side-panel = Side panel
side-show-panel = Show the side panel
side-fold-panel = Fold the side panel, leaving its room to the views
side-several-layers = Several
side-layer = Layer

## The Elements window

elements-no-project = No project.
elements-find = Find
elements-find-hint = identifier or name
elements-by-category = By category
elements-by-storey = By storey
elements-by-layer = By layer
elements-hidden-first = Hidden first
# `kinds`: a kind's plural, in lower case; `level`: the level's or the layer's name.
elements-kinds-of = { $kinds } of { $level }
elements-shown-kinds = Shown: { $kinds }
elements-shown-kinds-of = Shown: { $kinds } of { $level }
elements-heading = { $count ->
        [one] { $kind }
       *[other] { $kinds }
    } ({ $count })
elements-delete-kind = Delete the { $count } { $count ->
        [one] { $kind }
       *[other] { $kinds }
    }
elements-delete-selected = Delete the { $count } selected
elements-delete-one = Delete { $kind } { $id }
elements-shown-one = Shown: { $kind } { $id }
elements-sure = Sure ?
# Accessible names: a level's or a layer's eye, a group's fold.
elements-shown-level = Shown: { $level }
elements-fold = Fold { $name }
elements-more = { $count } more: narrow the search

## The Storeys window

storeys-underlay-unnamed = Underlay { $id }
storeys-underlay-shown = Shown: underlay { $name }
storeys-underlay-hint = Hide this underlay, or show it: its hidden mark, an edit
storeys-add-above = Add a storey above
storeys-add-under = Add a storey under
storeys-remove = Remove this storey
storeys-remove-hint = With all it holds; the storeys above come down. Undo brings it back.
storeys-site-shown = The site is shown: choose a storey to set it.
storeys-layers = Layers
# An eye's name: `view` the plan or the 3D view.
storeys-layer-in = Layer { $layer } in { $view ->
        [plan] plan
       *[three-d] 3D
    }
storeys-level-in = { $level } in { $view ->
        [plan] plan
       *[three-d] 3D
    }
storeys-show-or-hide = Show { $name }, or hide it
storeys-layer-chosen-hint = What is added goes on the layer chosen
storeys-add-layer = Add a layer
storeys-remove-layer = Remove this layer
storeys-remove-layer-hint = Its elements go to the first layer. Undo brings it back.
storeys-one-layer = A project keeps one layer
storeys-layer-name = Layer name
storeys-layer-needs-name = A layer needs a name: it keeps its own
storeys-new-layer = Layer { $number }
storeys-follow = Follow the level shown
storeys-follow-hint = In plan, the site and the storey below faint; in 3D, the storeys up to the one shown
storeys-storey-name = Storey name
storeys-storey-needs-name = A storey needs a name: it keeps its own
storeys-elevation = Storey elevation (m)
storeys-height = Storey height (m)
storeys-added = Storey added, with no floor slab yet: draw one with the edit mode's Slab tool

## The Materials window

materials-select = Select a wall, a room or a roof to set its materials.
materials-palette = The palette's colour
materials-from-colour = New from this colour
materials-from-colour-hint = A plain material of the colour beside, set on the surface
materials-from-picture = New from a picture…
materials-from-picture-hint = A PNG or JPEG picture, repeated every metre over the surface
materials-added = Material { $name } added
materials-roof-imported = This roof keeps Live Home 3D's faces and their materials until it is edited: its sides' materials show once it is generated.
materials-roof-none = This roof's outline and sides give no roof to dress.
materials-side-gable = Side { $side } (gable)
materials-side-slope-of = Side { $side } (its slope is side { $carrier }'s)
materials-side = Side { $side }
materials-roof-side = Roof side
# A surface, as its radio button names it.
materials-slot = { $slot ->
        [left-face] Left face
        [right-face] Right face
        [top] Top
        [floor] Floor
        [slab-top] Slab top
        [slab-under] Slab underside
        [slab-edge] Slab edge
        [roof-top] Roof top
        [roof-under] Roof underside
        [roof-edge] Roof edge
        [treads] Treads
        [risers] Risers
       *[stair-sides] Stair sides
    }
# A plain material's name: `code`, its sRGB hex code.
materials-colour-name = Colour { $code }
# A material made from a picture whose file has no name.
materials-picture = Picture
materials-picture-too-large = a picture too large to read
materials-not-a-picture = not a picture this app reads
materials-not-smaller = a picture that could not be made smaller

## The Export drawing window

export-view = View
# A scale as the export offers it, by its denominator.
export-scale = 1:{ $denominator }
# A section line placed, named by its letter.
export-section = Section { $letter }
export-plan = Plan
export-roof-plan = Roof plan
# `point`: the point of the compass the façade faces.
export-elevation = { $point ->
        [north] North
        [north-east] North-east
        [east] East
        [south-east] South-east
        [south] South
        [south-west] South-west
        [west] West
       *[north-west] North-west
    } elevation
export-square-to-wall = Elevation square to the wall
export-placing = Tap the section line's two points in the plan; it looks to the left of the first to the second.
export-place-line = Place a section line
export-landscape = Landscape
export-with-site = With the site
export-button = Export the drawing…
export-no-scale = No scale.
export-no-line = No such section line.
export-no-wall = No wall selected.
export-pdf-failed = The drawing cannot be written as PDF: { $why }
export-no-pdf = This platform writes no PDF: export the SVG, which prints to a PDF.

## The catalogue

catalogue-window = Catalogue
catalogue-imported = Imported
catalogue-assets-imported = { $file }: { $count } assets imported
catalogue-assets-hidden = ; hidden by those already there: { $names }
catalogue-keep-size = Keep its size
# `issue`: the library's words.
catalogue-directory-issue = the assets directory: { $issue }
catalogue-detailed-issue = the detailed assets: { $issue }
catalogue-gone = { $name }: no longer in the catalogue
catalogue-search = Search
catalogue-search-hint = a name, a category
catalogue-nothing-found = Nothing found
# `object`: the asset's own label.
catalogue-ceiling = the { $object } goes under a storey's ceiling: show a storey
catalogue-on-a-wall = tap on a wall to place the { $object } there
failure-asset-not-kept = { $name }: not kept for the next session: { $cause }
failure-asset-no-folder = { $name }: not kept for the next session: no folder for the app's data
failure-asset-unreadable = an asset kept cannot be read: { $cause }
failure-assets-unreadable = the assets kept cannot be read: { $cause }
failure-directory = { $directory }: { $cause }

## The walls cleaned up or aligned

# `what`: what the cleanup did, `count` times.
cleanup-part = { $count } { $what ->
        [joined] { $count ->
            [one] wall end joined
           *[other] wall ends joined
        }
        [aligned] { $count ->
            [one] joint put in line
           *[other] joints put in line
        }
        [merged] { $count ->
            [one] wall merged
           *[other] walls merged
        }
        [removed] { $count ->
            [one] stub removed
           *[other] stubs removed
        }
       *[slid] { $count ->
            [one] opening slid back
           *[other] openings slid back
        }
    }
cleanup-done = Cleaned up: { $parts }
cleanup-clean-already = The walls are clean already
align-walls-already = The walls are aligned with the storey below already
align-wall-already = The wall is aligned with the storey below already
align-not-squared = Some walls could not be squared: nothing moved
align-done = Aligned with the storey below: { $count } { $count ->
        [one] wall
       *[other] walls
    } moved{ $unsquared ->
        [yes] ; some walls could not be squared
       *[no] {""}
    }

## The views

view-needs-gpu = The 3D view needs a GPU.
view-title-3d = 3D
view-title-plan = Plan
view-title-roof-plan = Roof plan
# The north arrow's letter.
north-letter = N
drop-to-open = Drop a project to open it
dialog-projects = Projects
dialog-assets = Assets
dialog-pictures = Pictures
dialog-all-files = All files
dialog-home3d-project = home3d project

## The diagnostics

diagnostics-views = { $views ->
        [three-d] 3D
        [plan] plan
       *[both] 3D and plan
    }
diagnostics-walk = walk
diagnostics-orbit = orbit
diagnostics-orbit-every = orbit, every storey
diagnostics-first-frame = First frame: { $ms } ms
diagnostics-frame = Frame: { $mean } ms mean, { $p95 } ms p95 ({ $fps } fps)
diagnostics-measured = Measured: { $what }
diagnostics-plan-drawn = Plan drawn in { $ms } ms
diagnostics-continuous = Redraw continuously
diagnostics-textures-kept = textures kept
diagnostics-textures = textures { $ms }
diagnostics-scene = 3D scene: built in { $ms } ms (solids { $solids }, { $textures }, packing { $packing }), { $triangles } triangles
diagnostics-memory = {"  "}GPU { $gpu } MB (buffers { $gpu_buffers }, textures { $gpu_textures }); CPU { $cpu } MB (solids { $solids }, buffers { $buffers }, textures { $cpu_textures })
diagnostics-underlays = Underlays: { $count } read, GPU limit { $limit } px
diagnostics-underlay-undecoded = {"  "}{ $file }: cannot be decoded
diagnostics-mipmaps = , mipmaps { $ms } ms
diagnostics-underlay = {"  "}{ $size } px, on the GPU { $gpu }, decoded { $ms } ms{ $mipmaps }
diagnostics-capability = { $what ->
        [files] Files
        [pdf] PDF
        [tools] External tools
       *[windows] Several windows
    }: { $value ->
        [yes] yes
       *[no] no
    }

## The core's errors and problems, as the app says them (`said.rs`)

# What the model's validation finds wrong with an element, after the element's name.
problem = { $problem ->
        [id-twice] its identifier is used twice
        [layer-unnamed] a layer needs a name
        [no-such-layer] it is on a layer the project does not have
        [material-out-of-range] a material's colour and opacity must lie within [0, 1]
        [texture-size] a texture must cover a size
        [storey-height] a storey must have a positive height
        [not-a-number] it holds a value that is not a number
        [slab-outline] its floor slab's outline is not a simple polygon
        [slab-thickness] a floor slab must have a thickness
        [room-through-slab] a room's floor cannot be lowered through its storey's floor slab
        [room-over-height] a room's floor must stay under its storey's height
        [unclimbable] its risers are too high or too low to climb: give it as many as keep each between 13 and 22 cm, or change the storey's height
        [hidden-not-here] it is marked hidden, and is no element of its level
        [layered-not-here] it is put on a layer, and is no element of its level
        [outline-not-simple] its outline is not a simple polygon
        [panel-face] a panel needs a face of three points or more and a thickness
        [object-tilt] an object's tilt must stay short of 90°
        [object-size] an object's size cannot be negative
        [measurement-ends] a measurement's ends must lie apart
        [opacity] an opacity lies between 0 and 1
        [underlay-size] an underlay must have a size
        [panel-layout] panels laid on a roof need a size, a thickness, a tilt under a right angle, and one row and one column or more
        [roof-sides] a roof needs one side per edge of its outline
        [roof-window-size] a roof window needs a size
        [roof-window-outline] a roof window needs an outline of three points or more
        [stair-size] a stair needs a width and a going
        [stair-well] a stair's well is a length, none or more
        [stair-flights] a straight stair has one flight, an L or a U two, each of one riser or more
        [text-size] a text needs a size
        [text-empty] a text needs something to say
        [wall-too-short] a wall must be long enough to join
        [wall-thickness] a wall must have a thickness
        [wall-elsewhere] its wall is not in this level
        [opening-outline] an opening needs an outline
        [opening-too-long] it does not fit along its wall
        [opening-below-floor] it reaches below its level's floor
        [sectional-not-door] only a door has a sectional leaf
        [leaves] a door has one to three leaves, a window none to three
       *[openings-overlap] it overlaps another opening of its wall
    }
# Why an edit is refused.
edit-error = { $error ->
        [no-level] no such level in the project
        [cut-through-opening] the cut goes through an opening
        [cut-at-end] a cut must be inside the wall, away from its ends
        [not-a-cut] a cut must run from the room's edge to its edge, through its inside
        [not-touching] the rooms must touch, or face each other across a wall at most, to be merged
        [merge-leaves-hole] merged, the rooms would leave a hole between them
        [walls-not-in-line] the walls must be in line and end to end to be merged
        [thickness-differs] the walls must be the same thickness to be merged
        [tops-differ] the walls' tops differ where they meet
        [mesh-would-turn] each wall holds a door or a window drawn by a mesh, and they run opposite ways: one would turn round
        [joint-held] another wall stands where they join: merged, it would be left apart
        [too-far-to-merge] the walls are too far apart or too askew to be merged, even forced
        [no-storey-below] there is no storey below this one
        [no-wall-below] no wall of the storey below lies under this one, near enough to line it up on
        [cannot-align] lined up on the wall below, this wall would come apart from its neighbours or overlap one
        [roof-window-alone] a roof window goes only with its roof
        [same-wall] a wall cannot be merged with itself
        [same-room] a room cannot be merged with itself
        [no-floor-slab] this level has no floor slab
        [floors-differ] the rooms' floors lie at different heights: set them level first
        [nothing-to-copy] nothing to copy: an opening goes only with its wall, a roof window only with its roof
        [no-outer-walls] no outer wall of the storey below to copy: its walls do not close round it, or they are drawn here already
        [empty-name] a layer needs a name
        [last-layer] a project keeps one layer at least
        [no-layer] no such layer in the project
        [last-storey] a project keeps one storey at least
        [storeys-out-of-order] a storey's floor must lie above the floor of the storey below it
        [same-level] they are on that level already
        [roof-not-generated] the roof keeps Live Home 3D's faces or is not built: edit one of its sides first
        [no-gable] the roof has no gable
        [gables-closed] its gables are closed already
        [gables-under-floor] the roof's underside does not rise above the floor along its gables
        [gables-off-floor] its gables lie off the storey's floor slab: no wall stands there
        [no-quarter-turn] only a roof of four sides turns a quarter
       *[gables-of-another] the walls along its gables close another roof's: they are that roof's
    }
# Why the generator builds no roof.
roof-refused = { $why ->
        [outline] its outline crosses itself or has a side too few or too many
        [side] a side is of a kind not built, pitched past 75° or under 0.5° but not flat, overhanging less than nothing or without a thickness, or flat beside a pitched one
        [no-slope] no side slopes: a flat roof is every side sloped at 0°
        [overhangs] its overhangs turn an edge round, or reach out past a corner too sharp
        [in-line] two sides in line slope differently: give them one pitch, or make two roofs with a wall between them
        [near-gable] a gable lies nearly in line with a sloped side: make it slope, or take the corner between them away
        [unbounded] a part of it lies between gables alone and would rise for ever
        [segment] a segment over a side's first is flat, a gable, pitched past 75° but not upright, or not above the one under it
        [open] its faces do not close: a gable along a side the outline turns in from steps it, or two sides in line slope differently
       *[window] a roof window must lie within its side's slope, apart from the others
    }
# Why an underlay is not placed by two points.
placing-error = { $error ->
        [same-picture-points] the two points of the picture are one: take two points apart
        [same-plan-points] the two points of the plan are one: take two points apart
       *[no-distance] the distance between the two points must be more than zero
    }
# `issues`: each element named, then its problem.
edit-refused = the edit would break the model: { $issues }
refusal-issue = { $element }: { $problem }
edit-roof-not-built = the roof cannot be built: { $why }
edit-no-element = no element { $id } the edit can act on in this level
edit-no-material = no material { $id } in the project
# An element a refusal names: its kind, its name if any, its level.
called-element = the { $kind ->
         [wall] wall
         [door] door
         [window] window
         [opening] opening
         [room] room
         [slab-opening] slab opening
         [roof] roof
         [roof-window] roof window
         [object] object
         [dimension] dimension
         [panel] panel
         [underlay] underlay
         [stair] stair
         [text] text
        *[floor-slab] floor slab
    } on { $level }
called-element-named = the { $kind ->
         [wall] wall
         [door] door
         [window] window
         [opening] opening
         [room] room
         [slab-opening] slab opening
         [roof] roof
         [roof-window] roof window
         [object] object
         [dimension] dimension
         [panel] panel
         [underlay] underlay
         [stair] stair
         [text] text
        *[floor-slab] floor slab
    } "{ $name }" on { $level }
called-storey = the storey "{ $name }"
called-placed = the { $kind ->
        [wall] wall
        [opening] opening
        [room] room
        [slab-opening] slab opening
        [object] object
        [roof] roof
        [dimension] dimension
        [underlay] underlay
        [stair] stair
       *[text] text
    } placed
called-unknown = an element
# Sizes on paper, millimetres, written already.
sheet-too-large = at { $scale } the view needs { $needed } mm, the paper leaves it { $room } mm
library-bad-name = { $path }: its name must be lowercase letters, digits and `-`
library-not-gltf = { $path }: not a glTF binary file
library-bad-metadata = { $path }: its description does not read
library-taken = { $path }: the name `{ $name }` is taken by { $first }
bundle-zip = not a readable zip
bundle-io = cannot read or write an entry
bundle-model = model.json is not a home3d model
bundle-not-a-project = this zip is not a home3d project
bundle-newer = written by a newer home3d (schema { $schema }, this one reads up to { $reads })
bundle-older = written by an older home3d (schema { $schema }, this one reads from { $since }): import its LH3D project again
bundle-bad-path = unexpected file in the bundle: { $path }
bundle-missing-file = the model refers to { $path }, which the bundle does not hold
lh3d-zip = not a Live Home 3D project (not a zip)
lh3d-io = cannot read an entry of the project
lh3d-no-project = not a Live Home 3D project: no project.xml
lh3d-not-utf8 = project.xml is not UTF-8
lh3d-xml = project.xml is not well-formed
lh3d-unexpected = unexpected in project.xml: { $what }

## The drawings, in the plan and on a sheet (the core's)

# A room's area, square metres, written already.
drawing-area = { $area } m²
# A split level's room: its area, then its floor's offset, metres, signed.
drawing-area-offset = { $area } m², { $offset } m
drawing-level = Level: { $level }
# A scale, by its denominator.
drawing-scale = Scale 1:{ $denominator }
