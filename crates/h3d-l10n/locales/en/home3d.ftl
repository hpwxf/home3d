# home3d's English pack: the reference every other pack is compared with, and the fallback of each of their
# messages (journal/D-new-localisation). An identifier names where the text appears, its first word the area
# (`menu-`, `settings-`…); a variable is in snake_case, as the `t!` call names it.

# The pack's language, in its own words: how the settings list it.
language-name = English

## The menus

menu-file = File
menu-edit = Edit
menu-view = View
menu-settings = Settings…
# Beside home3d's name on the menu bar.
menu-version = v{ $version }
file-new = New
file-open = Open…
file-open-sample = Open the sample house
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

status-no-project = Open a project from the File menu, or the sample house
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
