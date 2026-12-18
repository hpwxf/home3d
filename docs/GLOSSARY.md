# Glossary — `home3d`

Terms the journal, the code and the plan use, with the French word the working documents use, so that a
translation always gives the same word. A new term goes here when an entry first needs it.

## Journal and plan

| English | French | Meaning |
|---|---|---|
| step (of the plan) | étape | a stage of `PLAN.md`; a stair's step is « marche » (Building) |
| lot | lot | a unit of work within a step (`0a`, `1c`) |
| revision | révision | a dated change to a journal entry, `Rn` |
| progress file | fichier d'avancement | `docs/plan/avancement/etape-N.md` |
| parallel line | ligne parallèle | a branch from `master`, worked wherever (another working tree, another machine), landing on `master` by rebase |
| working tree | arbre de travail | a checkout of the repository on disk; several may share one repository |
| acceptance test | test d'acceptation | a test that checks one "Done when" criterion of a lot, written before the code |
| reserve | réserve | a review finding neither fixed nor dismissed: recorded, with its reason, until a later lot treats it |
| review | revue | a reading of a lot's diff by someone with no part in it, before the lot closes (`docs/plan/review.md`) |
| hermetic (test, check) | hermétique | depending only on the files git lists for a commit, not on the environment (history, CI's variables, ignored files) |
| provisional identifier | identifiant provisoire | an ADR's name on a line (`D-new-<slug>`, `R-new-<word>`), numbered when the line lands |

## Languages

| English | French | Meaning |
|---|---|---|
| language pack | pack de langue | a language's messages, one Fluent file (`crates/h3d-l10n/locales/<language>/home3d.ftl`), built in or added from text |
| message | message | a text of the app in a pack, named by an identifier (`settings-title`), with its variables (`$language`) |
| fallback | repli | English, read for any message the language chosen lacks or fails to format |
| automatic (language) | automatique | the setting following the browser's preferred languages, the system's natively |

## The app

The words the app shows, as the French pack writes them (`crates/h3d-l10n/locales/fr/home3d.ftl`).

| English | French | Meaning |
|---|---|---|
| settings | réglages | what holds across projects, in File > Settings… |
| edit mode | mode édition | the plan's mode where tools change the model (D-009) |
| tool | outil | what a tap does in the edit mode |
| selection | sélection | the elements selected, a set (D-009) |
| undo, redo | défaire, refaire | the history's two ways; « annuler » is kept for Cancel |
| cancel | annuler | closes a question without doing it |
| save | enregistrer | writes the project: a file, or kept in the browser |
| keep (in the browser) | garder | a project held in the browser's storage, listed in File > In this browser |
| autosave | enregistrement automatique | the browser keeps the project after every edit |
| export, import | exporter, importer | a file written for elsewhere, or read from elsewhere (a drawing, assets, an LH3D project) |
| sample house | maison exemple | the synthetic house the app opens from File |
| plan content | contenu du plan | the families the plan draws, chosen in View |
| orbit, walk | orbite, visite | the 3D view's two cameras; « caméra de visite » for the walk camera |
| diagnostics | diagnostics | the window of figures about the app and the project |
| import report | rapport d'import | what an LH3D import kept, changed or skipped |
| split, merge with | couper, fusionner avec | the edit mode's tools acting on the wall or room selected |
| force merge | forcer la fusion | merging walls out of line, confirmed |
| gap (in the walls) | interstice | where a fill leaks; « jour » is a stair's well |
| overhang | débord | how far a roof side runs past its eaves' line |
| edge (of a slab, of a roof side) | chant (d'une dalle), rive (d'un toit) | the face across a slab's or a roof side's thickness |
| a storey's rank (its technical name) | R+0, R+1, R-1 (rang) | a storey counted from the ground storey (R+0, "L+0" in English), the one nearest elevation 0; the name a storey gets when it has none, "L+1", "L-1" in English |
| host (of an opening, a roof window) | support | the wall or roof an element lies in, hidden with it |
| backspace, escape, shift, delete (keys) | Retour arrière, Échap, Maj, Suppr | the keys as a French keyboard names them |

## Assets

| English | French | Meaning |
|---|---|---|
| asset | asset, objet de bibliothèque | an object of our own (door, socket, furniture), built with Blender (D-004) |
| source (of an asset) | source | what an asset is built from: `assets/src/<category>/…/<name>/` |
| export | export | the `.glb` file Blender writes from a source |
| manifest | manifeste | `assets/MANIFEST`, the hash of each asset's sources at its last export |
| library | bibliothèque | a directory tree of exports, its folders the categories (D-011) |
| catalogue | catalogue | the library as the app shows it: categories, pictures, a search |
| embedded asset | asset embarqué | an asset built into the binary and the wasm, always at hand |
| imported asset | asset importé | an asset the user adds from the disk, kept by the app; a project using it carries a copy |
| level of detail | niveau de détail | `low`, an asset as committed and drawn on the web; `high`, built locally for the native app (`assets-hd/`) |
| kit | kit | a door's or window's export whose parts, named by their role, the core assembles for an opening |
| hanging | pose (d'un vantail) | a leaf's hinges' end and the face it opens to, together |
| sprite | sprite | LH3D's upright picture of a tree, replaced on import by a tree of the library |

## Building

| English | French | Meaning |
|---|---|---|
| storey | étage, niveau | a horizontal level of a building, with its height |
| wall | mur | a parametric element: an axis, a thickness, a height |
| outer wall | mur extérieur | a wall with one face looking out of its storey and the other in: the storey's envelope (`align::outer_side`) |
| opening | ouverture, baie | a hole in a wall, possibly filled by a door or a window |
| slab | dalle | a floor or ceiling element bounded by a polygon |
| floor slab | dalle de plancher | a storey's structural slab under its floor, held by the storey rather than its level; selected by its storey's identifier (D-009) |
| room | pièce | a named region of a storey; its floor lies over the storey's floor slab, at the storey's floor or a floor offset above or below it, and it has no slab of its own (D-005) |
| roof, roof side | toit, pan de toit | |
| panel | panneau | a flat panel of an outline and a thickness, as LH3D's `WallPanel`: a solar panel on a roof (`Panel`) |
| roof window | fenêtre de toit | a window or a glazed bay laid in a roof's slope, or upright in a gable: imported in space (`RoofWindow`), or placed on a side's slope (`SlopeWindow`) |
| plan (view) | plan, vue en plan | a horizontal cut seen from above |
| section | coupe | a vertical cut |
| elevation | élévation, façade | an exterior vertical view, uncut; a storey's: its floor's height above the site; a roof's (LH3D's Elevation, the side panel's field): its base above its level's floor |
| sheet | planche, feuille | a page of paper holding a view to scale, its frame and its title block; made at export, never stored (D-014) |
| title block | cartouche | the sheet's box naming the project, the view, its level, the scale and the date |
| scale | échelle | a length on paper over the length it draws, written 1:50 (« 1/50 ») |
| print style | style d'impression | the pens a sheet draws each family and cut surface with, apart from the screen's colours |
| pen, line weight | épaisseur de trait | a line's printed width in millimetres, from ISO 128's series (0.13, 0.18, 0.25, 0.35, 0.5, 0.7) |
| poché | poché | the fill of what a section or a plan cuts (walls black, slabs and roofs grey) |
| cut plane | plan de coupe | the vertical plane a section cuts the solids with, placed by two points in plan and the side looked at |
| section line | trait de coupe | the cut plane's trace in the plan, named A, B…, its arrows to the side looked at |
| chained dimensions | cotation chaînée | dimensions end to end along a façade, through its corners and its openings' edges, then its overall length |
| seen beyond (in a section) | vu au-delà | what a section shows past its cut plane, not cut, drawn thin over a white fill (D-014) |
| level mark | cote de niveau | a storey's floor elevation written beside a section or an elevation (+0.00) |
| technical network | réseau technique | electricity, water, telecom, drainage, heating, ventilation… as a graph of runs |
| run | tronçon | a segment of a technical network between two nodes |
| fixture | appareil, terminal | a network's end point (socket, switch, tap, drain) |
| located note | note localisée | a note anchored to a point or an element, with attachments (photos) |
| underlay | image de fond | a scanned plan or photo placed under the plan view |
| level | niveau | the site or a storey: what elements belong to, with an elevation (D-005) |
| site | terrain | the level outside the building: fences, low walls, the site underlay, outdoor objects |
| measurement, dimension line | cote, ligne de cote | a distance between two points, drawn with its value |
| slab opening | trémie | a hole in a floor drawn by hand; a stair's void in the slab above is derived from the stair (D-003) |
| stair | escalier | straight, L or U: flights of steps from the floor it stands on to the next storey's (`Stair`, D-005) |
| flight | volée | an unbroken run of a stair's steps, between its foot, a landing and its top |
| step (of a stair) | marche | one level of a stair: its tread and the riser below it (not a step of the plan, « étape ») |
| riser | contremarche | the upright face of a step; also the one between two floors of a split level |
| tread, going | dessus de marche, giron | the flat of a step, walked on; how far it reaches in plan from one riser to the next |
| landing | palier | the flat between two flights of a stair, or at its top |
| well (of a stair) | jour (d'escalier) | the space between the two flights of a U stair |
| waist (of a stair) | paillasse | the slab under a flight's steps, its thickness taken square to its slope (D-008) |
| split level | demi-niveau | a storey whose floor lies at several heights: a room's floor offset above or below its storey's, a riser where they meet (D-005) |
| floor offset | décalage du sol | how far a room's floor lies above its storey's floor, below where negative (D-005) |
| floor zone | zone de sol | the floor a room's offset raises or lowers: its outline, out to the faces of the walls it runs along (D-005) |
| doorway | baie de passage | the wall's thickness under a door, a floor of its own at the higher of its two sides (D-005) |
| free text | texte libre | a text written on a level's plan, sized in metres on the plan (`Text`, D-005) |
| sectional (door, leaf) | sectionnelle (porte) | a leaf of horizontal sections hinged together, running up side rails to lie under the ceiling: a garage door (D-005) |
| panel layout | calepinage (des panneaux) | a grid of solar panels laid on a roof side's slope, the panels derived from it (D-005); in the schema, unused since solar panels are objects (9t) |
| slope frame | repère du versant | a sloped roof side's frame: along its edge as stored, up the slope, out of the roof, in which its windows and panels are placed (D-005) |
| pitch | pente | a roof side's angle with the horizontal |
| gable | pignon | a roof side that stays vertical; LH3D's roof closes it with a slab of its own, home3d with walls rising to the slopes' underside |
| apex (of a wall) | sommet (d'un mur) | the point along a wall where its top turns, a gable's wall rising to it under the ridge (D-005) |
| rake | rive | the sloped edge of a roof over a gable, reaching past it by the side's overhang |
| roof segment | segment (de pan de toit) | one of the parts a roof side stacks from the eaves up, each a slope, a gable (the first only), a vertical side or an open side, starting at its own height (LH3D's, `docs/research/lh3d-roofs.md`; D-005) |
| open side, hole (of a roof side) | pan ouvert | a roof side's segment left open, no wall closing it: LH3D's hole (D-005) |
| vertical side (of a roof) | pan vertical | a roof side's segment at 90°, over another: a slab of the roof's own, as a Dutch gable's (D-008) |
| gambrel, mansard, jerkinhead, Dutch gable | toit à la Mansart (deux pans), toit à la Mansart (quatre pans), croupe faîtière, pignon à croupe hollandais | roofs whose sides stack two segments: two slopes, the lower steeper (on two sides, or on all four); a gable under a slope (a hipped gable's top); a slope under a vertical side (D-008) |
| saltbox | toit à pans inégaux | a gable roof whose two slopes differ in pitch, its ridge off centre (lot 11h) |
| wing (of a building, of a roof) | aile | a stretch of an outline between two sides facing each other across it, no shorter than it is wide (an L's, a T's arms); a shorter one is a bay, « avancée » (D-009) |
| template (of a roof) | modèle (de toit) | a rule giving each side of a roof its kind and segments from its edge: gable, hip, gambrel… (D-009) |
| quarter turn (of a roof) | quart de tour | each side of a roof of four taking what the side before it held: a gable roof's ridge turned (D-009) |
| auto roof, custom roof | toit automatique, toit personnalisé | in LH3D, a roof over the external walls that follows them; a roof whose outline is drawn (Pro) |
| soffit, fascia | sous-face (soffite), bandeau | the underside of a roof's overhang; the board along its eaves |
| dormer | lucarne | a small roof of its own standing on a slope, round a window |
| loft wall | mur de combles | in LH3D, a wall under a roof whose height follows the sloped ceiling |
| hip, hip roof | arêtier, toit en croupe | the edge rising from a corner where two sloped sides meet; a roof sloped on every side (D-008) |
| shed roof | toit à un pan, appentis | a roof of one sloped side, the others gables (D-008) |
| ridge | faîtage | the top edge where two sloped sides meet, level (D-008) |
| straight skeleton, wavefront | squelette droit, front d'onde | the lines a polygon's edges trace moving inwards square to themselves, each at its own speed (weighted), a gable's at none: a roof's hips, valleys and ridges, the wavefront being the polygon at a height (D-008) |
| valley | noue | the edge falling to an inner corner where two sloped sides meet (D-008) |
| eaves | égout (de toit) | the lower edge of a sloped side, past the walls by its overhang (D-008) |
| roof plan | plan de toiture | the tops of a project's roofs seen from above: their eaves, ridges, hips and valleys, what one roof hides of another dashed (D-014) |
| imported shape | forme importée | geometry kept from LH3D, drawn instead of what our own code generates until its element is edited; read-only (D-005) |
| footprint | emprise (d'un mur) | a wall's polygon in plan, after its joins (D-007) |
| join, node | raccord, nœud | where walls meet: L, T, X or Y; corners derived from geometry (D-007) |
| glazing | vitrage | the glass of a window, drawn in plan as a double line (French drawing) |
| hinge side, swing | côté des paumelles, sens d'ouverture | which jamb a door turns on, and to which side it opens |
| mullion | meneau | the bar between two leaves of a window |
| sliding (leaf) | coulissant | a leaf that slides along the wall rather than swing |
| fixed glazing | châssis fixe | a window with no leaf: its frame and glass, which open neither way (D-005) |
| jamb | tableau, jambage | the side of an opening, where a leaf hangs or closes |
| leaf | vantail | the moving part of a door or window |
| sash | ouvrant | a window's leaf: a frame of a narrow profile holding its glass |
| profile (of a sash) | profilé | a sash's or frame's member, its width seen from the front, kept when a kit stretches |
| rail | rail | the track a sliding leaf runs on |
| pole of inaccessibility | pôle d'inaccessibilité | the point inside a polygon farthest from its outline, where a room's label goes |
| family (of a drawing) | famille | a family of primitives shown or hidden together: walls, rooms, dimensions… (a layer until 9za; not the project's layers) |
| layer | calque | what the user names and puts elements on (an existing state, the electricity…), shared by every level; each element on one, Main the first (journal/D-013) |
| eye | œil | the switch of what is shown, open or shut: a level's in plan (2D) and in 3D, an element's or a group's in the Elements window |
| reference object | objet de référence | an object placed to size a space (the car in the garage) |
| reveal | embrasure | the faces of a wall around an opening, across its thickness: jambs, sill and head (D-008) |
| sill, head | appui, linteau | the bottom and the top of an opening; a sill's height, the field the app shows, is « allège » |
| solid | solide | an element in 3D, as meshes derived from the model; closed for walls and slabs (D-008) |
| material | matériau | what a surface is made of: a name and a colour, its opacity below 1 for glass, and possibly a texture (D-005) |
| texture, tile size | texture, taille du motif | a picture repeated over a surface; the size one copy of it covers, metres (D-005, R6) |
| surface (of a solid) | surface | what a part of a solid is (a wall's face, a reveal, a slab, a room's floor, a roof…), for its colour (D-008) |
| material slot | emplacement de matériau | one surface of one element that names its material (a wall's face or top, a room's floor, a slab's or a roof side's top, underside or edge), what the materials' picker sets (D-009) |
| sheet face | face d'une plaque | a slab's or a roof side's top, underside or edge (D-005) |
| orbit camera, walk camera | caméra orbitale, caméra de visite | turning round the house from outside; walking at eye height through it (D-008) |
| edit | modification | a change of the model, a value the core applies with its consequences, undone as one step (D-009) |
| history, undo, redo | historique, annuler, rétablir | the edits applied, taken back and applied again in order (D-009) |
| edit mode, tool | mode édition, outil | the plan's state where gestures change the model; what a gesture does in it: select, draw a wall… (D-009); the tools that are not Select grouped under Add (Ajouter) |
| status bar | barre d'état | the line along the window's bottom saying what the last action did and what to do with the tool chosen (D-010) |
| views, divider | vues, séparateur | the 3D view and the plan, shown alone or both; the bar between both, dragged to share the room (D-010) |
| menu bar, settings window | barre de menus, fenêtre des réglages | the menus over the views (File, Edit, View, Level); the modal window holding what holds across projects (D-010) |
| hidden (element) | masqué (élément) | marked by the user to be drawn in no 3D view, and greyed or not drawn in the plan as set (D-005) |
| see-through (walls), category (of the Elements list) | transparents (murs), catégorie (de la liste des éléments) | the walls' fill drawn translucent in the edit mode, a setting, their outline kept (D-010); the elements of one kind, under a heading whose bin deletes them at once (D-009) |
| cut, merge; the Split tool | couper, fusionner ; l'outil Split | the wall selected cut in two where tapped, the room selected cut along a line from edge to edge (the Split tool); a room touching the one selected merged into it, or a wall in line with the one selected, end to end (Merge with…), D-009 |
| gap, leak (of a region) | brèche, fuite (d'une région) | where the walls around a tap leave the region open: the narrowest crossing that would close it (D-009) |
| handle | poignée | a part of the selection a drag moves or turns: a wall's end, a polygon's corner, an object's turning handle (D-009) |
| selection, Select several, selection rectangle | sélection, Sélectionner plusieurs, rectangle de sélection | the elements selected, a set in the order added, the last shown in the panels; Select tapped again, chosen already, becomes Select several: a tap adds or takes out and a drag draws a rectangle selecting what it holds whole, as shift does (D-009) |
| snapping, reach | magnétisme, portée | a point drawn or dragged put on a nearby target (an end, a face, a step of angle or length); how far it looks (D-009) |
| forced direction, square | direction imposée, d'équerre | a direction the front end asks of a point drawn from another, before every target: square to the wall drawn before or to the plan's axes, or along an angle typed (D-009) |
| chain (of walls); alignment: left, axis, right (face) | chaîne (de murs) ; alignement : gauche, axe, droite (face) | walls drawn by the Wall tool one after another, each from the last point; the line of a wall its points give: its left or right face, looking from its start to its end, or its axis (D-009) |
| free stretch | portion libre | a stretch of a wall where an opening goes through its whole thickness, between the faces of the walls joined to it; less its other openings, where a new one is fitted, shrunk where narrower (D-009) |
| keep (a project), export | conserver, exporter | a browser holding a project itself, when the user saves it, or after every edit with autosave on; the bundle written as a file the user takes elsewhere, a download into Files on the iPad (D-002) |
| autosave, saved date, manage (the projects kept) | sauvegarde automatique, date de sauvegarde, gérer | autosave: the browser keeping a project after every edit, a setting off by default; the saved date: when it was last kept, the browser's record, not the project's; Manage: the window removing several projects kept or renaming one (D-002) |
| cleanup (of walls) | nettoyage (des murs) | an edit putting imported walls right: ends joined, duplicates merged, walls nearly in line aligned, stubs removed (D-009) |
| stub (wall) | tronçon | a wall shorter than its thickness between two others, as LH3D leaves a jog in a façade (D-009) |
