# home3d's French pack: every message of the English one (`../en/home3d.ftl`), with the same variables, in the
# glossary's French terms (`docs/GLOSSARY.md`). A no-break space (U+00A0) comes before a colon, as French writes it.

language-name = Français

# The decimal separator of numbers, as the app writes them (`h3d_l10n::number`).
number-decimal-separator = ,

## The menus

menu-file = Fichier
menu-edit = Édition
menu-view = Affichage
menu-settings = Réglages…
menu-version = v{ $version }
file-new = Nouveau
file-open = Ouvrir…
file-demos = Démos
file-demo-sample = Une maison exemple
file-demo-roofs = Toits
file-import-assets = Importer des assets…
file-save = Enregistrer
file-save-as = Enregistrer sous…
file-export = Exporter…
file-export-drawing = Exporter un dessin…
file-import-report = Rapport d'import…
edit-delete-selection = Supprimer la sélection
edit-duplicate-selection = Dupliquer la sélection
edit-clean-up-walls = Nettoyer les murs
edit-align-with-below = Aligner sur l'étage du dessous
edit-materials = Matériaux…
edit-copy-above = Copier à l'étage du dessus
edit-copy-below = Copier à l'étage du dessous
edit-copy-to-level = Copier vers le niveau
edit-copy-walls-below = Copier les murs de l'étage du dessous
edit-copy-walls-below-hint = Ses murs extérieurs, sans leurs portes ni leurs fenêtres, sans ceux déjà dessinés ici ; un mur montant jusqu'en haut de son étage monte jusqu'en haut de celui-ci
view-reset = Réinitialiser les vues
view-orbit = Orbite
view-walk = Visite
view-storeys = Étages…
view-plan-content = Contenu du plan
view-roof-plan = Plan de toiture
view-elements = Éléments…
view-diagnostics = Diagnostics…
level-menu = Niveau
level-menu-shown = Niveau : { $level }
level-import-underlay = Importer une image de fond…
history-undo = Défaire
history-redo = Refaire
history-undo-named = Défaire : { $edit }
history-redo-named = Refaire : { $edit }
views-3d = Vue 3D
views-plan = Vue en plan
views-both = 3D et plan

## The plan's families, as View > Plan content lists them

family-underlays = Images de fond
family-rooms = Pièces
family-slab-openings = Trémies
family-stairs = Escaliers
family-walls = Murs
family-openings = Portes et fenêtres
family-objects = Objets
family-roofs = Toits
family-dimensions = Cotes
family-texts = Textes
family-identifiers = Identifiants
family-beyond = Au-delà de la coupe
family-cut = Murs coupés
family-cut-slab = Dalles coupées

## The windows' titles

window-elements = Éléments
window-diagnostics = Diagnostics
window-import-report = Rapport d'import
window-storeys = Étages
window-materials = Matériaux
window-export-drawing = Exporter un dessin
window-message = Message

## The status bar

status-no-project = Ouvrez un projet depuis le menu Fichier, ou l'une de ses démos
status-3d = Vue 3D : glissez pour tourner, deux doigts ou un glisser avec le bouton droit pour déplacer la vue, pincez ou faites défiler pour zoomer ; touchez pour sélectionner
status-plan = Dans le plan, touchez pour sélectionner, glissez pour déplacer la vue, pincez ou faites défiler pour zoomer ; le mode édition pour le modifier
news-copied = { $count ->
        [one] { $count } élément copié
       *[other] { $count } éléments copiés
    } vers { $level }
news-exported = { $file } exporté
news-saved-as = Enregistré sous { $file }
error-not-kept = non gardé dans ce navigateur : { $cause }
error-not-saved = enregistrement impossible : { $cause }
failure-read = { $file } : lecture impossible : { $cause }
failure-written = { $file } : écriture impossible : { $cause }
failure-not-listed = les projets gardés ne peuvent être listés : { $cause }
failure-not-removed = { $count ->
        [one] { $names } : non supprimé : { $cause }
       *[other] { $names } : non supprimés : { $cause }
    }
failure-nothing-kept = { $name } : relecture impossible : rien n'est gardé sous ce nom
failure-not-kept = { $name } : non gardé dans ce navigateur : { $cause }
failure-not-renamed = { $name } : non renommé : { $cause }
failure-files-unreadable = { $name } : ses fichiers sont illisibles : { $cause }
failure-model-unreadable = { $name } : son modèle est illisible : { $cause }
list-separator = {" ; "}
failure-not-read-back = { $name } : relecture impossible : { $cause }

## Saving, and the question before changes are lost

saving-in-browser = Enregistrement dans ce navigateur…
saving-failed = Non enregistré dans ce navigateur
saving-unsaved = Modifications non enregistrées
saving-kept-as = Enregistré dans ce navigateur sous { $name }
saving-once-edited = Enregistré dans ce navigateur dès la première modification
saving-not-yet = Pas encore enregistré dans ce navigateur
saving-last-saved = Dernier enregistrement : { $date }
saving-save-again = Réessayer
ask-title = Enregistrer les modifications ?
ask-body = Le projet ouvert a des modifications non enregistrées.
ask-save-first = Enregistrer d'abord
ask-export-first = Exporter d'abord
ask-discard = { $action ->
        [open] Ouvrir l'autre projet sans enregistrer
        [new] Commencer un nouveau projet sans enregistrer
       *[quit] Quitter sans enregistrer
    }

## The projects a browser keeps

kept-menu = Dans ce navigateur
kept-autosave = Enregistrement automatique
kept-autosave-hint = Enregistrer dans ce navigateur après chaque modification, plutôt qu'à Enregistrer
kept-none = Aucun projet gardé pour l'instant.
kept-manage = Gérer…
kept-window = Projets dans ce navigateur
kept-date-unknown = date inconnue
kept-rename = Renommer…
kept-select-all = Tout sélectionner
kept-select-none = Ne rien sélectionner
kept-delete-selected = Supprimer la sélection…
kept-delete-title = { $count ->
        [one] Supprimer { $name } ?
       *[other] Supprimer { $count } projets ?
    }
kept-delete-warning = Cette action est irréversible. Exportez d'abord un projet pour en garder une copie.
kept-delete-button = { $count ->
        [one] Supprimer le projet
       *[other] Supprimer les projets
    }
kept-name = Nom
kept-save-as-title = Enregistrer une copie dans ce navigateur
kept-save-as-button = Enregistrer une copie
kept-save-as-busy = Un enregistrement est en cours : réessayez une fois terminé.
kept-new-name = Nouveau nom
kept-rename-button = Renommer
kept-name-empty = Un nom ne peut pas être vide.
kept-name-taken = { $name } est déjà pris.

## A project opening

loading-opening = Ouverture de { $name }
loading-reading = Lecture du fichier…
loading-fetching = Lecture depuis ce navigateur…
loading-importing = Import depuis Live Home 3D…
loading-project = Lecture du projet…
loading-building = Construction de la vue 3D…
loading-seconds = { $seconds } s

## The settings window

settings-title = Réglages
settings-language = Langue :
settings-language-automatic = Automatique ({ $language })
settings-doors-and-windows = Portes et fenêtres :
settings-symbols-french = Symboles français
settings-symbols-lh3d = Aspect de Live Home 3D
settings-keyboard = Clavier :
settings-hidden-in-plan = Éléments masqués dans le plan :
settings-hidden-greyed = Grisés, toujours sélectionnables
settings-hidden-gone = Absents du plan
settings-walls-see-through = Murs transparents en mode édition
settings-assets-directory = Dossier des assets
settings-assets-directory-hint = un dossier d'exports .glb
settings-detailed-directory = Dossier des assets détaillés
settings-detailed-directory-hint = assets-hd, issu de cargo xtask assets --detail
settings-read-again = Relire

## Shared

close = Fermer
cancel = Annuler

## Shared by the tools and the side panel

duplicate = Dupliquer
not-a-length = ce n'est pas une longueur : { $text }
not-an-angle = ce n'est pas un angle : { $text }
not-a-coordinate = ce n'est pas une coordonnée : { $text }
list-comma = {", "}
file-why = { $file } : { $why }
level-site = terrain
laid-elsewhere = { $what } : sur un toit du niveau { $level }, et gardé là

## The edit mode's panel

edit-mode = Mode édition
tool-add = Ajouter
tool-add-hint = Puis un type, pour en ajouter un
tool-select = Sélectionner
tool-select-several = Sélectionner plusieurs
tool-select-hint = Touchez de nouveau pour sélectionner plusieurs éléments : un toucher ajoute ou retire, un glisser trace un rectangle qui sélectionne ce qu'il contient ; Maj fait de même
tool-split = Couper
tool-merge = Fusionner avec…
tool-force-merge = Forcer la fusion
tool-split-merge-disabled = Sélectionnez d'abord un mur ou une pièce
tool-align-with-below = Aligner sur le dessous
tool-align-with-below-hint = Aligner le mur sélectionné sur le mur de l'étage du dessous situé sous lui
tool-kind = { $kind ->
        [wall] Mur
        [door] Porte
        [window] Fenêtre
        [opening] Ouverture
        [room] Pièce
        [slab-opening] Trémie
        [slab] Dalle
        [object] Objet
        [stair] Escalier
        [roof] Toit
        [measure] Cote
       *[text] Texte
    }
snap-name = { $target ->
        [end] extrémité
        [corner] angle
        [side] tableau
        [axis] axe
        [face] face
        [square] équerre
       *[step] pas
    }
snap-name-below = { $target ->
        [end] extrémité
        [corner] angle
        [side] tableau
        [axis] axe
        [face] face
        [square] équerre
       *[step] pas
    } (dessous)

## The Wall tool

wall-tool = Outil Mur
wall-thickness = Épaisseur du mur (m)
wall-height = Hauteur du mur (m)
wall-alignment = Alignement
wall-by-left = Gauche
wall-by-left-hint = Les points donnent la face gauche du mur, en regardant dans son sens : le mur est à leur droite
wall-by-axis = Axe
wall-by-axis-hint = Les points donnent l'axe du mur : le mur est à cheval dessus
wall-by-right = Droite
wall-by-right-hint = Les points donnent la face droite du mur, en regardant dans son sens : le mur est à leur gauche
wall-by-kept = Les murs en cours de tracé gardent la ligne de départ
wall-right-angle = Angle droit
wall-right-angle-hint = Chaque mur d'équerre avec le précédent, le premier avec les axes du plan ; Maj fait de même
wall-next-length = Longueur suivante (m)
wall-next-angle = Angle suivant (°)
wall-point-x = x (m)
wall-point-y = y (m)
wall-aim-first = orientez d'abord le mur : pointez ou glissez là où il va
wall-no-chain = une longueur part du dernier point tracé : touchez d'abord le début du mur
wall-too-sharp = l'angle est trop aigu pour des murs tracés par une face : tournez moins, ou tracez-les par leur axe
wall-inside = le mur passerait dans un autre mur, le long de celui-ci : commencez-le sur la face de ce mur, ou changez son alignement
wall-too-short = { $which ->
        [new] le mur serait trop court pour son épaisseur à cet angle : touchez plus loin
        [before] le mur précédent serait trop court pour son épaisseur à cet angle : tournez moins fort ici
       *[first] le premier mur serait trop court pour son épaisseur à cet angle : tournez moins fort ici
    }
wall-values-thickness = Épaisseur (m)
wall-values-start-height = Hauteur au début (m)
wall-values-end-height = Hauteur à la fin (m)
wall-values-length = Longueur (m)
wall-values-apex-height = Hauteur du sommet (m)
wall-up-to-roof = Jusqu'au toit
wall-up-to-roof-hint = Son sommet suit le dessous du toit au-dessus, quelle que soit sa pente ; ses hauteurs valent là où le toit n'arrive pas
wall-up-to-roof-none = Aucun toit ne couvre ce mur, à son niveau ni au niveau au-dessus

## The Door, Window and Opening tools

opening-tool = { $kind ->
        [door] Outil Porte
        [window] Outil Fenêtre
       *[opening] Outil Ouverture
    }
opening-tool-size = { $size ->
        [width] Largeur
        [height] Hauteur
       *[sill] Allège
    } { $kind ->
        [door] de porte
        [window] de fenêtre
       *[opening] d'ouverture
    } (m)
opening-roof-window-width = Largeur de fenêtre de toit (m)
opening-roof-window-length = Longueur de fenêtre de toit (m)
opening-off-wall-window = touchez un mur, ou un versant de toit, pour la placer là
opening-off-wall = touchez un mur pour la placer là
opening-wall-hidden = ce mur est masqué : affichez-le d'abord
opening-no-room = pas de place pour une { $kind ->
        [door] porte
        [window] fenêtre
       *[opening] ouverture
    } sur ce mur
opening-wall-too-low = ce mur est trop bas pour une { $kind ->
        [door] porte
        [window] fenêtre
       *[opening] ouverture
    }
opening-fit-moved = déplacée à côté de ce qui occupe l'endroit touché
opening-fit-narrowed = rétrécie à { $width } m pour tenir dans sa portion de mur
opening-fit-lowered = abaissée à { $height } m, la hauteur du mur
opening-fitted = { $kind ->
        [door] Porte
        [window] Fenêtre
       *[opening] Ouverture
    } { $changes }
opening-width = Largeur (m)
opening-height = Hauteur (m)
opening-sill = Allège (m)
opening-needs-size = une ouverture a besoin d'une largeur et d'une hauteur
opening-no-room-for-copy = pas de place pour une copie à côté, sur son mur

## The Room, Slab opening and Slab tools

region-room-tool = Outil Pièce
region-slab-tool = Outil Dalle de plancher
region-fill = Remplir depuis les murs
region-draw-corners = Dessiner les coins
region-slab-by-corners = Dessinée coin par coin
region-slab-rests-below = Repose aussi sur les murs du dessous
region-slab-rests = Repose sur ces murs
region-remove-slab = Retirer la dalle
region-no-slab = Pas de dalle de plancher à ce niveau
region-slab-thickness = Épaisseur (m)
region-site-no-slab = le terrain n'a pas de dalle de plancher : affichez un étage
region-tap-inside-closed = touchez à l'intérieur de murs fermés sur tout le tour
region-tap-inside-or-on = touchez à l'intérieur des murs ou sur eux
region-storey-below = l'étage du dessous
region-slab-there-below = Dalle déjà présente sous ces murs et ceux de { $below } : pour le sol d'une pièce, touchez à l'intérieur des murs avec l'outil Pièce
region-slab-there = Dalle déjà présente sous ces murs : pour le sol d'une pièce, touchez à l'intérieur des murs avec l'outil Pièce
region-slab-set-below = Dalle de plancher posée sous les faces extérieures de ces murs et de ceux de { $below }, sur lesquels elle repose ; le sol vu dans une pièce relève de l'outil Pièce
region-slab-set = Dalle de plancher posée sous les faces extérieures de ces murs ; le sol vu dans une pièce relève de l'outil Pièce
region-sides-cross = ses côtés se croisent : retirez un coin (Retour arrière) ou recommencez
region-slab-removed = Dalle de plancher retirée : reposez-la avec cet outil
region-gap = { $width } en ({ $x }, { $y }) m{ $lies ->
        [across] { " " }entre ces murs et ceux de { $below }
        [below] { " " }sur les murs de { $below }
       *[here] {""}
    }
region-leak = les murs fuient par { $count ->
        [one] un interstice de { $gaps }
       *[other] { $count } interstices : { $gaps }
    }, { $count ->
        [one] marqué
       *[other] marqués
    } en rouge : { $count ->
        [one] fermez-le
       *[other] fermez-les
    }{ $elsewhere ->
        [yes] { " " }là où { $count ->
            [one] il se trouve
           *[other] ils se trouvent
        }, puis touchez de nouveau, ou dessinez les coins du sol (Dessiner les coins)
       *[no] , puis touchez de nouveau
    }
room-floor-offset = Décalage du sol (m)

## The Roof tool

roof-tool = Outil Toit
roof-over-walls = Sur les murs
roof-over-room = Sur une pièce
roof-over-regions = Sur des zones
roof-rectangle = Un rectangle
roof-by-corners = Par ses coins
roof-done = Terminer
roof-done-hint = Couvrir le contour tracé, ou les zones choisies
roof-done-disabled = Touchez d'abord trois coins ou plus, ou une zone
roof-shape-gable = Pignons
roof-shape-hip = Croupes
roof-shape-shed = Appentis
roof-shape-flat = Plat
roof-shape-gambrel = Mansart (deux pans)
roof-shape-mansard = Mansart (quatre pans)
roof-shape-jerkinhead = Croupe faîtière
roof-shape-dutch-gable = Pignon à croupe hollandais
roof-shape-saltbox = Pans inégaux
roof-template = Modèle
roof-level-ridges = Faîtages au même niveau
roof-level-ridges-hint = Les pans d'une aile plus étroite raidis jusqu'à ce que son faîtage rejoigne le plus haut à la pente ci-dessous (celui de l'aile la plus large), jamais au-delà de 75°, une avancée moins longue que large laissée telle quelle ; décoché, ou là où le toit ne se fermerait pas ainsi, chaque aile à cette pente, le faîtage d'une aile plus étroite plus bas
roof-ridges-not-levelled = Faîtages laissés à deux hauteurs : le toit ne se ferme pas avec eux au même niveau
roof-apply-template = Appliquer au toit
roof-apply-template-hint = Le toit sélectionné refait d'après le modèle et la pente ci-dessous, son faîtage gardé, chaque pan gardant son débord, son épaisseur et ses matériaux, ses fenêtres là où elles tiennent encore et ses panneaux s'il reste en pente
roof-apply-template-disabled = Sélectionnez d'abord un toit
roof-template-removed = { $windows ->
        [0] { $panels ->
                [0] { "" }
                [one] Modèle appliqué : les panneaux du pan retirés, le pan n'étant plus en pente
               *[other] Modèle appliqué : les panneaux de { $panels } pans retirés, ces pans n'étant plus en pente
            }
        [one] Modèle appliqué : une fenêtre qui ne tient plus retirée{ $panels ->
                [0] { "" }
                [one] , et les panneaux d'un pan qui n'est plus en pente
               *[other] , et les panneaux de { $panels } pans qui ne sont plus en pente
            }
       *[other] Modèle appliqué : { $windows } fenêtres qui ne tiennent plus retirées{ $panels ->
                [0] { "" }
                [one] , et les panneaux d'un pan qui n'est plus en pente
               *[other] , et les panneaux de { $panels } pans qui ne sont plus en pente
            }
    }
roof-pitch = Pente (°)
roof-overhang = Débord (m)
roof-thickness = Épaisseur (m)
roof-side-pitch = Pente du pan (°)
roof-side-overhang = Débord du pan (m)
roof-side-thickness = Épaisseur du pan (m)
roof-window = Fenêtre de toit
roof-window-width = Largeur (m)
roof-window-length = Longueur dans la pente (m)
roof-window-off-slope = une fenêtre de toit doit rester dans son versant : touchez plus loin de ses bords, ou réduisez-la
roof-on-a-storey = un toit repose sur un étage : affichez-en un
roof-tap-inside-room = touchez à l'intérieur d'une pièce
roof-tap-inside-walls = touchez à l'intérieur des murs ou sur eux, qui doivent être fermés sur tout le tour
roof-walls-leak = les murs fuient par un interstice de { $width } m en ({ $x }, { $y }) : fermez-le pour les couvrir
roof-rectangle-flat = un rectangle a besoin d'une largeur et d'une longueur : touchez son coin opposé, hors de l'alignement du premier
roof-outline-crosses = le contour se croise : retirez un coin
roof-no-gable = pas de toit à pignons sur ce contour ({ $refused }) : Croupes le couvre
roof-no-walls = pas de murs ici ni dessous : tracez le toit par ses coins
roof-regions-apart = les zones choisies ne se touchent pas, ou les murs ont changé : choisissez de nouveau des zones voisines
roof-previous-side = Pan précédent
roof-next-side = Pan suivant
roof-side-of = Pan { $side } sur { $count }
roof-every-slope-pitch = Pente de tous les pans en pente (°)
roof-corner-of = Coin { $corner } sur { $count }
roof-no-corner = Aucun coin choisi
roof-remove-corner = Retirer le coin
roof-remove-corner-hint = Joint les deux pans qui se rencontrent au coin choisi, les réglages du premier gardés ; un coin se choisit en le touchant en mode édition
roof-sloped-side = Pan en pente
roof-gable-side = Pignon
roof-side-hole = Un pan ouvert : laissé ouvert, sans mur pour le fermer
roof-upright-side = Pan vertical
roof-upright-over-another = Un pan vertical repose sur un autre segment : premier segment d'un pan, c'est un pignon
roof-no-pitch = Seul un pan en pente a une pente
roof-open-side = Pan ouvert
roof-gable-first-only = Un pignon repose sur le plancher, fermé par des murs : seulement le premier segment d'un pan ; au-dessus d'un autre, un pan vertical appartient au toit
roof-lower-segment = Segment du dessous
roof-higher-segment = Segment du dessus
roof-segment-of = Segment { $segment } sur { $count }, depuis l'égout
roof-add-segment-above = Ajouter un segment au-dessus
roof-add-segment-below = Ajouter un segment en dessous
roof-remove-segment = Retirer le segment
roof-segment-height = Hauteur du segment (m)
roof-top-segment-no-height = Le segment du haut monte aussi haut que le toit
roof-side-other = Un pan d'un type donné par Live Home 3D ({ $code }), non construit ici : un pignon dès que le toit est modifié
roof-same-for-every-side = Idem pour tous les pans
roof-same-for-every-side-hint = Le débord et l'épaisseur de ce pan pour tous les pans, sa pente pour tous ceux en pente
roof-elevation = Élévation (m)
roof-turn-quarter = Tourner d'un quart
roof-turn-quarter-hint = Chaque pan prend ce que tenait le pan d'avant, ses segments et ses fenêtres avec lui : le faîtage d'un toit à pignons tourné
roof-turn-quarter-disabled = Un toit construit ici, de quatre pans ; modifiez d'abord un pan d'un toit importé
roof-close-gables = Fermer les pignons par des murs
roof-close-gables-hint = Des murs le long de chaque pignon jusqu'à la sous-face du toit, en rehaussant ceux qui s'y trouvent : une porte ou une fenêtre s'y pose comme dans tout mur
roof-close-gables-disabled = Un toit construit ici avec un pignon ; modifiez d'abord un pan d'un toit importé
roof-gables-closed = { $edit } : ils montent jusqu'au toit et le suivent s'il change
roof-made-gables = Le toit est désormais construit par ses pans : { $count ->
        [one] { $count } pan d'un type donné par Live Home 3D est devenu un pignon, ou un pan vertical au-dessus d'un autre segment
       *[other] { $count } pans d'un type donné par Live Home 3D sont devenus des pignons, ou des pans verticaux au-dessus d'un autre segment
    }
roof-closing-openings-gone = Les murs fermant un pignon disparu ont été rendus : { $count ->
        [one] { $count } porte ou fenêtre des murs que la fermeture avait posés supprimée
       *[other] { $count } portes ou fenêtres des murs que la fermeture avait posés supprimées
    }

## The Stair tool

stair-tool = Outil Escalier
stair-straight = Droit
stair-l = L
stair-u = U
stair-turns = Tourne
stair-left = À gauche
stair-right = À droite
stair-risers = Contremarches
stair-width = Largeur d'escalier (m)
stair-going = Giron (m)
stair-well = Jour (m)
stair-way-up = Sens de montée (°)
stair-riser = Contremarche : { $height } cm
stair-no-rise = Pas d'étage au-dessus où monter
stair-no-rise-here = Pas d'étage au-dessus où monter : affichez un étage pour y placer un escalier
stair-shape-straight = Forme : droit
stair-shape-l = Forme : L, tournant { $turn ->
        [left] à gauche
       *[right] à droite
    }
stair-shape-u = Forme : U, tournant { $turn ->
        [left] à gauche
       *[right] à droite
    }, un jour de { $well } m
stair-sizes = Largeur : { $width } m, giron : { $going } m

## Objects

object-replace = Remplacer par…
object-angle = Angle (°)
object-tilt = Inclinaison (°)
object-above-floor = Au-dessus du sol (m)

## The Measure and Text tools, and what they place

measure-tool = Outil Cote
measure-next-offset = Décalage suivant (m)
measure-offset = Décalage (m)
text-tool = Outil Texte
text-tool-size = Taille du texte (m)
text-new = Texte
text-content = Contenu
text-size = Taille (m)
text-angle = Angle (°)
room-name = Nom de la pièce

## Splitting and merging

split-not-on-wall = pas sur le mur sélectionné : touchez-le là où le couper
split-room-edge = touchez le bord de la pièce là où la coupe commence
split-inside-room = une coupe reste à l'intérieur de sa pièce
merge-no-wall = pas d'autre mur ici
merge-no-room = pas d'autre pièce ici
merge-force = { $error } : touchez Forcer la fusion pour les fusionner quand même

## Underlays

underlay-not-a-picture = ce n'est pas une image que cette application lit (un PNG ou un JPEG)
underlay-too-large = trop grande pour être lue ici ({ $width } × { $height } px) : réduisez-la d'abord à { $longest } px environ
underlay-unreadable = lecture impossible : { $cause }
underlay-not-stored = enregistrement impossible : { $cause }
underlay-reduced = { " " }(réduite de { $from_width } × { $from_height } px à { $width } × { $height })
underlay-not-png = { $file } : PNG ou JPEG seulement pour une image de fond ; convertissez d'abord un PDF ou une photo HEIC
underlay-imported = { $file } : une image de fond de { $level }{ $reduced } ; placez-la depuis le panneau latéral, retrouvez-la dans Affichage > Étages… ou Affichage > Éléments…
underlay-replaced = { $file } : image de fond remplacée{ $reduced }
underlay-gone = { $file } : l'image de fond à remplacer n'existe plus
underlay-angle = Angle de l'image de fond (°)
underlay-opacity = Opacité de l'image de fond
underlay-width = Largeur de l'image de fond (m)
underlay-level = Niveau de l'image de fond
underlay-scale = Mettre à l'échelle par deux points
underlay-match = Placer sur deux points
underlay-show-level = Affichez son niveau pour la placer
underlay-replace = Remplacer l'image…
underlay-replace-hint = Une nouvelle image à sa place : son milieu, sa largeur et sa rotation gardés, sa hauteur suivant
underlay-finish-placing = Terminez d'abord de la placer
underlay-outside = touchez un point de l'image : celui-ci est en dehors
underlay-too-near = trop près du premier point : touchez-en un autre, plus loin
underlay-second-moved = Le second point a été déplacé là
underlay-placing = Placement de l'image de fond
underlay-distance = Distance (m)
underlay-apply-distance = Appliquer la distance
underlay-take-back = Retirer un point
underlay-distance-number = saisissez la distance en mètres : un nombre
status-underlay-scale-first = Échelle : touchez un premier point de l'image, dont vous connaissez la distance à un autre ; Sélectionner ou Échap pour arrêter
status-underlay-scale-second = Échelle : touchez un second point de l'image ; Sélectionner ou Échap pour arrêter
status-underlay-scale-distance = Échelle : saisissez la distance entre les deux points dans le panneau latéral, puis Entrée ; un toucher sur l'image déplace le second point ; Sélectionner ou Échap pour arrêter
status-underlay-match-picture = Placer : touchez un { $rank ->
        [first] premier
       *[second] second
    } point de l'image ; Sélectionner ou Échap pour arrêter
status-underlay-match-plan = Placer : touchez l'endroit où ce point va dans le plan : un angle de mur, un point de l'image de fond de l'étage du dessous ; Sélectionner ou Échap pour arrêter

## The edit mode's tools, as the status bar explains them

kind-indefinite = { $kind ->
        [wall] un mur
        [door] une porte
        [window] une fenêtre
        [opening] une ouverture
        [room] une pièce
        [slab-opening] une trémie
        [slab] une dalle de plancher
        [object] un objet
        [stair] un escalier
        [roof] un toit
        [measure] une cote
       *[text] un texte
    }
status-select-several = Sélectionner plusieurs : touchez un élément pour l'ajouter à la sélection ou l'en retirer, glissez un rectangle pour ajouter ce qu'il contient, touchez le vide pour tout désélectionner ; Suppr les retire tous
status-select-several-narrowed = Sélectionner plusieurs : touchez un élément pour l'ajouter à la sélection ou l'en retirer, glissez un rectangle pour ajouter ce qu'il contient, touchez le vide pour tout désélectionner ; Suppr les retire tous ; seulement { $kind }, le reste est ignoré
status-add = Ajouter : choisissez quoi ajouter, parmi les types sous Ajouter et Sélectionner
status-select-narrowed = Sélectionner : touchez { $kind }, le reste est ignoré ; touchez de nouveau son type pour sélectionner tout élément
status-select = Sélectionner : touchez un élément pour le sélectionner, touchez de nouveau Sélectionner pour en sélectionner plusieurs ; glissez un mur, une ouverture, un objet ou une poignée pour le déplacer ; { $then ->
        [wall-below] Couper, Fusionner avec… et Aligner sur le dessous agissent sur le mur sélectionné
        [wall] Couper et Fusionner avec… agissent sur le mur sélectionné
        [room] Couper et Fusionner avec… agissent sur la pièce sélectionnée
        [object] glissez la poignée de l'objet pour le tourner, par pas de 15°
       *[none] sélectionnez un mur ou une pièce pour le Couper
    }
status-split-wall = Couper : touchez le mur sélectionné là où le couper ; Sélectionner ou Échap pour arrêter
status-split-cutting = Couper : touchez dans la pièce pour plier la coupe, sur son bord pour la terminer ; Retour arrière retire un point, Échap l'abandonne
status-split-room = Couper : touchez le bord de la pièce là où la coupe commence ; Sélectionner ou Échap pour arrêter
status-force-merge = Forcer la fusion : touchez-le pour fusionner les murs quand même, en droite ligne de l'extrémité éloignée de l'un à celle de l'autre ; un toucher dans le plan essaie un autre mur
status-merge-wall = Fusionner avec… : touchez un mur dans l'alignement du mur sélectionné, bout à bout, pour le fusionner ; Sélectionner ou Échap pour arrêter
status-merge-room = Fusionner avec… : touchez une pièce voisine de la pièce sélectionnée pour la fusionner ; Sélectionner ou Échap pour arrêter
status-door = Porte : touchez un mur pour y placer une porte
status-window = Fenêtre : touchez un mur, ou un versant de toit, pour y placer une fenêtre
status-opening = Ouverture : touchez un mur pour y placer une ouverture
status-object = Objet : touchez là où va l'objet « { $object } »
status-object-none = Objet : choisissez-en un dans le catalogue
status-stair-no-rise = Escalier : pas d'étage au-dessus où monter
status-stair-started = Escalier : touchez le sens de montée ; sa forme et ses contremarches sont dans le panneau latéral
status-stair = Escalier : touchez là où il commence, au milieu de sa première contremarche
status-region-drawing = { $region ->
        [room] Pièce
        [slab-opening] Trémie
       *[slab] Dalle
    } : touchez le coin suivant ; le premier ferme le contour, le dernier le termine ; Retour arrière en retire un
status-region-corners = { $region ->
        [room] Pièce
        [slab-opening] Trémie
       *[slab] Dalle
    } : touchez ses coins un par un
status-room-fill = Pièce : touchez un espace fermé par des murs pour y créer une pièce
status-slab-fill-below = Dalle : touchez à l'intérieur des murs pour poser la dalle de plancher de l'étage sous les faces extérieures de ses murs et de ceux de { $below }, sur lesquels elle repose (une pièce donne le sol vu) ; glissez ses coins pour les déplacer
status-slab-fill = Dalle : touchez à l'intérieur des murs pour poser la dalle de plancher de l'étage sous leurs faces extérieures (une pièce donne le sol vu) ; glissez ses coins pour les déplacer
status-roof-room = Toit : touchez dans une pièce pour la couvrir, en haut de l'étage ; sans mur dessous, sur son sol
status-roof-walls = Toit : touchez à l'intérieur des murs pour les couvrir, le long de leurs faces extérieures, en haut de l'étage ; sur un étage sans murs, ceux du dessous, sur son sol
status-roof-regions-more = Toit : touchez d'autres zones pour les ajouter, une zone choisie pour la retirer ; Terminer les couvre
status-roof-regions = Toit : touchez les zones fermées par les murs à couvrir ensemble (un garage et son cellier), puis Terminer
status-roof-rectangle-second = Toit : touchez le coin opposé ; Échap abandonne le premier
status-roof-rectangle = Toit : touchez un coin du rectangle à couvrir, puis le coin opposé
status-roof-corners-more = Toit : touchez le coin suivant ; le premier, ou Terminer, ferme le contour, le dernier le termine ; Retour arrière en retire un
status-roof-corners = Toit : touchez les coins du contour un par un ; en haut de l'étage là où ses murs sont dessous, sinon sur son sol
status-text = Texte : touchez là où va un texte ; le panneau latéral change ce qu'il dit, sa taille et son angle
status-measure = Cote : touchez là où la cote commence
status-measure-end = Cote : touchez là où elle finit ; Échap ou un toucher sur son début l'abandonne
status-measure-line = Cote : touchez là où passe sa ligne, ou saisissez son décalage puis Entrée ; Échap ou un autre outil l'abandonne
status-wall = Mur : touchez là où le mur commence ; Maj ou Angle droit le met d'équerre
status-wall-chaining = Mur : touchez là où il finit, ou saisissez sa longueur puis Entrée ; touchez le dernier point pour arrêter, le premier pour fermer ; Maj ou Angle droit le met d'équerre
status-wall-at = { $base }. En ({ $x }, { $y }) m
status-wall-on = { $base }. En ({ $x }, { $y }) m, sur { $target ->
        [end] l'extrémité d'un mur
        [corner] un angle
        [side] le tableau d'une ouverture
        [axis] l'axe d'un mur
        [face] la face d'un mur
        [square] un angle droit, au centimètre
       *[step] un pas de 15° et 1 cm
    }
status-wall-on-below = { $base }. En ({ $x }, { $y }) m, sur { $target ->
        [end] l'extrémité d'un mur
        [corner] un angle
        [side] le tableau d'une ouverture
        [axis] l'axe d'un mur
        [face] la face d'un mur
        [square] un angle droit, au centimètre
       *[step] un pas de 15° et 1 cm
    }, à l'étage du dessous

## The project, its levels and elements

project-new = Nouveau projet
project-file-stem = projet
project-not-one = { $file } : ce n'est pas un projet (un paquet .{ $extension } ou un .lhzd de Live Home 3D)
no-project-open = Aucun projet ouvert.
level-site-name = Terrain
# A storey without a name, and a new storey: its technical name, `rank` its rank from the ground, signed (+1, -1).
level-storey-rank = R{ $rank }
element-kind = { $kind ->
        [wall] Mur
        [door] Porte
        [window] Fenêtre
        [opening] Ouverture
        [room] Pièce
        [slab-opening] Trémie
        [roof] Toit
        [roof-window] Fenêtre de toit
        [object] Objet
        [dimension] Cote
        [panel] Panneau
        [underlay] Image de fond
        [stair] Escalier
        [text] Texte
       *[floor-slab] Dalle de plancher
    }
element-kinds = { $kind ->
        [wall] Murs
        [door] Portes
        [window] Fenêtres
        [opening] Ouvertures
        [room] Pièces
        [slab-opening] Trémies
        [roof] Toits
        [roof-window] Fenêtres de toit
        [object] Objets
        [dimension] Cotes
        [panel] Panneaux
        [underlay] Images de fond
        [stair] Escaliers
        [text] Textes
       *[floor-slab] Dalles de plancher
    }
report-left-out = { $count } × { $why } : laissé de côté
report-wall-joins = Raccords de murs : { $within } angles sur { $corners } à moins de 1 cm de ceux de LH3D

## What the side panel says of the selection

describe-area = Surface : { $area } m²
describe-length = Longueur : { $length }
describe-thickness = Épaisseur : { $thickness }
describe-height = Hauteur : { $height }
describe-height-apex = { $start } jusqu'à { $apex } puis { $end }
describe-height-range = { $start } à { $end }
describe-width = Largeur : { $width }
describe-sill = Allège : { $sill }
describe-size-3 = Dimensions : { $x } × { $y } × { $z } m
describe-size-2 = Dimensions : { $x } × { $y } m
describe-sectional = Vantail sectionnel
describe-fixed = Châssis fixe
describe-leaves = Vantaux : { $count }{ $sliding ->
        [yes] , coulissants
       *[no] {""}
    }
describe-hinges = Paumelles : { $end ->
        [start] côté début
       *[end] côté fin
    }
describe-opens = S'ouvre vers : { $face ->
        [left] la face gauche
       *[right] la face droite
    }
describe-picture = Image : { $file }
describe-risers = Contremarches : { $flights }
describe-riser-height = Hauteur de contremarche : { $height } cm pour une montée de { $rise } m
describe-free-text = Texte libre
describe-letters = Lettres : { $size } m de haut
describe-lh3d-shape = Forme dessinée par Live Home 3D, jusqu'à ce qu'un pan change
describe-not-built = Non construit : { $refused }
describe-on-slope = Dans son versant : { $width } par { $length } m

## The side panel

side-no-project = Pas encore de projet : ouvrez un .h3d ou un .lhzd de Live Home 3D depuis Fichier, ou déposez-en un ici.
side-id = Id : { $id }
side-delete = Supprimer
side-copy-id = Copier l'id
side-hide = Masquer
side-show = Afficher
side-hidden-with-host = Masqué avec son support
side-slab-not-hidden = La dalle de plancher : aucun élément à masquer
side-elements = { $count } éléments
side-kind-count = { $count } × { $kind }
side-one-element = Pour un seul élément : sélectionnez-le seul
side-flip-hinges = Inverser les paumelles
side-sectional-no-hinges = Un vantail sectionnel n'a pas de paumelles
side-sliding-no-hinges = Des vantaux coulissants n'ont pas de paumelles
side-two-leaves = Deux vantaux pendent aux deux tableaux
side-flip-side = Inverser le côté
side-sliding-no-face = Des vantaux coulissants ne s'ouvrent vers aucune face
side-fixed-no-hinges = Un châssis fixe n'a pas de paumelles
side-fixed-no-face = Un châssis fixe ne s'ouvre vers aucune face
side-fixed-no-slide = Un châssis fixe ne coulisse pas
side-leaves = Vantaux :
side-sectional-one = Un vantail sectionnel est unique
side-mesh-hanging = La 3D montre cette pose
side-mesh-hanging-hint = Indiquer que le maillage en 3D est posé comme réglé ici, pour que les inversions le tournent aussi
side-sliding = Coulissant
side-sectional-runs-up = Un vantail sectionnel monte, il ne coulisse pas
side-sectional = Sectionnel
side-sectional-hint = Une porte de garage à sections horizontales, qui remonte sous le plafond
side-sectional-door-only = Seule une porte a un vantail sectionnel
side-panel = Panneau latéral
side-show-panel = Afficher le panneau latéral
side-fold-panel = Replier le panneau latéral, en laissant sa place aux vues
side-several-layers = Plusieurs
side-layer = Calque

## The Elements window

elements-no-project = Aucun projet.
elements-find = Chercher
elements-find-hint = identifiant ou nom
elements-by-category = Par catégorie
elements-by-storey = Par étage
elements-by-layer = Par calque
elements-hidden-first = Masqués d'abord
elements-kinds-of = { $kinds } de { $level }
elements-shown-kinds = Visibles : { $kinds }
elements-shown-kinds-of = Visibles : { $kinds } de { $level }
elements-heading = { $count ->
        [one] { $kind }
       *[other] { $kinds }
    } ({ $count })
elements-delete-kind = Supprimer { $count ->
        [one] : { $kind }
       *[other] les { $count } { $kinds }
    }
elements-delete-selected = Supprimer les { $count } sélectionnés
elements-delete-one = Supprimer { $kind } { $id }
elements-shown-one = Visible : { $kind } { $id }
elements-sure = Confirmer ?
elements-shown-level = Visible : { $level }
elements-fold = Replier { $name }
elements-more = { $count } de plus : affinez la recherche

## The Storeys window

storeys-underlay-unnamed = Image de fond { $id }
storeys-underlay-shown = Affichée : image de fond { $name }
storeys-underlay-hint = Masquer cette image de fond, ou l'afficher : sa marque de masquage, une modification
storeys-add-above = Ajouter un étage au-dessus
storeys-add-under = Ajouter un étage en dessous
storeys-remove = Supprimer cet étage
storeys-remove-hint = Avec tout ce qu'il contient ; les étages au-dessus descendent. Défaire le rétablit.
storeys-site-shown = Le terrain est affiché : choisissez un étage pour le régler.
storeys-layers = Calques
storeys-layer-in = Calque { $layer } { $view ->
        [plan] en plan
       *[three-d] en 3D
    }
storeys-level-in = { $level } { $view ->
        [plan] en plan
       *[three-d] en 3D
    }
storeys-show-or-hide = Afficher { $name }, ou le masquer
storeys-layer-chosen-hint = Ce qui est ajouté va sur le calque choisi
storeys-add-layer = Ajouter un calque
storeys-remove-layer = Supprimer ce calque
storeys-remove-layer-hint = Ses éléments vont sur le premier calque. Défaire le rétablit.
storeys-one-layer = Un projet garde au moins un calque
storeys-layer-name = Nom du calque
storeys-layer-needs-name = Un calque a besoin d'un nom : il garde le sien
storeys-new-layer = Calque { $number }
storeys-follow = Suivre le niveau affiché
storeys-follow-hint = En plan, le terrain et l'étage du dessous estompés ; en 3D, les étages jusqu'à celui affiché
storeys-storey-name = Nom de l'étage
storeys-storey-needs-name = Un étage a besoin d'un nom : il garde le sien
storeys-elevation = Élévation de l'étage (m)
storeys-height = Hauteur de l'étage (m)
storeys-added = Étage ajouté, encore sans dalle de plancher : dessinez-en une avec l'outil Dalle du mode édition

## The Materials window

materials-select = Sélectionnez un mur, une pièce ou un toit pour régler ses matériaux.
materials-palette = La couleur de la palette
materials-from-colour = Nouveau d'après cette couleur
materials-from-colour-hint = Un matériau uni de la couleur à côté, posé sur la surface
materials-from-picture = Nouveau d'après une image…
materials-from-picture-hint = Une image PNG ou JPEG, répétée chaque mètre sur la surface
materials-added = Matériau { $name } ajouté
materials-roof-imported = Ce toit garde les faces de Live Home 3D et leurs matériaux jusqu'à sa modification : les matériaux de ses pans apparaissent une fois qu'il est généré.
materials-roof-none = Le contour et les pans de ce toit ne donnent aucun toit à habiller.
materials-side-gable = Pan { $side } (pignon)
materials-side-slope-of = Pan { $side } (sa pente est celle du pan { $carrier })
materials-side = Pan { $side }
materials-roof-side = Pan de toit
materials-slot = { $slot ->
        [left-face] Face gauche
        [right-face] Face droite
        [top] Dessus
        [floor] Sol
        [slab-top] Dessus de dalle
        [slab-under] Sous-face de dalle
        [slab-edge] Chant de dalle
        [roof-top] Dessus du toit
        [roof-under] Sous-face du toit
        [roof-edge] Rive du toit
        [treads] Dessus de marches
        [risers] Contremarches
       *[stair-sides] Côtés de l'escalier
    }
materials-colour-name = Couleur { $code }
materials-picture = Image
materials-picture-too-large = une image trop grande pour être lue
materials-not-a-picture = ce n'est pas une image que cette application lit
materials-not-smaller = une image qui n'a pas pu être réduite

## The Export drawing window

export-view = Vue
export-scale = 1/{ $denominator }
export-section = Coupe { $letter }
export-plan = Plan
export-roof-plan = Plan de toiture
export-elevation = Élévation { $point ->
        [north] nord
        [north-east] nord-est
        [east] est
        [south-east] sud-est
        [south] sud
        [south-west] sud-ouest
        [west] ouest
       *[north-west] nord-ouest
    }
export-square-to-wall = Élévation face au mur
export-placing = Touchez les deux points du trait de coupe dans le plan ; il regarde à gauche, du premier vers le second.
export-place-line = Placer un trait de coupe
export-landscape = Paysage
export-with-site = Avec le terrain
export-button = Exporter le dessin…
export-no-scale = Pas d'échelle.
export-no-line = Pas de tel trait de coupe.
export-no-wall = Aucun mur sélectionné.
export-pdf-failed = Le dessin ne peut pas être écrit en PDF : { $why }
export-no-pdf = Cette plateforme n'écrit pas de PDF : exportez le SVG, qui s'imprime en PDF.

## The catalogue

catalogue-window = Catalogue
catalogue-imported = Importés
catalogue-assets-imported = { $file } : { $count ->
        [one] { $count } asset importé
       *[other] { $count } assets importés
    }
catalogue-assets-hidden = ; masqués par ceux déjà présents : { $names }
catalogue-keep-size = Garder sa taille
catalogue-directory-issue = le dossier des assets : { $issue }
catalogue-detailed-issue = les assets détaillés : { $issue }
catalogue-gone = { $name } : n'est plus dans le catalogue
catalogue-search = Chercher
catalogue-search-hint = un nom, une catégorie
catalogue-nothing-found = Rien trouvé
catalogue-ceiling = l'objet « { $object } » va sous le plafond d'un étage : affichez un étage
catalogue-on-a-wall = touchez un mur pour y placer l'objet « { $object } »
failure-asset-not-kept = { $name } : non gardé pour la prochaine session : { $cause }
failure-asset-no-folder = { $name } : non gardé pour la prochaine session : pas de dossier pour les données de l'application
failure-asset-unreadable = un asset gardé est illisible : { $cause }
failure-assets-unreadable = les assets gardés sont illisibles : { $cause }
failure-directory = { $directory } : { $cause }

## The walls cleaned up or aligned

cleanup-part = { $what ->
        [joined] { $count ->
            [one] { $count } extrémité de mur raccordée
           *[other] { $count } extrémités de murs raccordées
        }
        [aligned] { $count ->
            [one] { $count } raccord mis dans l'alignement
           *[other] { $count } raccords mis dans l'alignement
        }
        [merged] { $count ->
            [one] { $count } mur fusionné
           *[other] { $count } murs fusionnés
        }
        [removed] { $count ->
            [one] { $count } bout de mur retiré
           *[other] { $count } bouts de murs retirés
        }
       *[slid] { $count ->
            [one] { $count } ouverture replacée
           *[other] { $count } ouvertures replacées
        }
    }
cleanup-done = Nettoyé : { $parts }
cleanup-clean-already = Les murs sont déjà propres
align-walls-already = Les murs sont déjà alignés sur l'étage du dessous
align-wall-already = Le mur est déjà aligné sur l'étage du dessous
align-not-squared = Certains murs n'ont pas pu être mis d'équerre : rien n'a bougé
align-done = Aligné sur l'étage du dessous : { $count ->
        [one] { $count } mur déplacé
       *[other] { $count } murs déplacés
    }{ $unsquared ->
        [yes] ; certains murs n'ont pas pu être mis d'équerre
       *[no] {""}
    }

## The views

view-needs-gpu = La vue 3D a besoin d'un GPU.
view-title-3d = 3D
view-title-plan = Plan
view-title-roof-plan = Plan de toiture
north-letter = N
drop-to-open = Déposez un projet pour l'ouvrir
dialog-projects = Projets
dialog-assets = Assets
dialog-pictures = Images
dialog-all-files = Tous les fichiers
dialog-home3d-project = Projet home3d

## The diagnostics

diagnostics-views = { $views ->
        [three-d] 3D
        [plan] plan
       *[both] 3D et plan
    }
diagnostics-walk = visite
diagnostics-orbit = orbite
diagnostics-orbit-every = orbite, tous les étages
diagnostics-first-frame = Première image : { $ms } ms
diagnostics-frame = Image : { $mean } ms en moyenne, { $p95 } ms au p95 ({ $fps } i/s)
diagnostics-measured = Mesuré : { $what }
diagnostics-plan-drawn = Plan dessiné en { $ms } ms
diagnostics-continuous = Redessiner en continu
diagnostics-textures-kept = textures gardées
diagnostics-textures = textures { $ms }
diagnostics-scene = Scène 3D : construite en { $ms } ms (solides { $solids }, { $textures }, empaquetage { $packing }), { $triangles } triangles
diagnostics-memory = {"  "}GPU { $gpu } Mo (tampons { $gpu_buffers }, textures { $gpu_textures }) ; CPU { $cpu } Mo (solides { $solids }, tampons { $buffers }, textures { $cpu_textures })
diagnostics-underlays = Images de fond : { $count } lues, limite du GPU { $limit } px
diagnostics-underlay-undecoded = {"  "}{ $file } : décodage impossible
diagnostics-mipmaps = , mipmaps { $ms } ms
diagnostics-underlay = {"  "}{ $size } px, sur le GPU { $gpu }, décodée en { $ms } ms{ $mipmaps }
diagnostics-capability = { $what ->
        [files] Fichiers
        [pdf] PDF
        [tools] Outils externes
       *[windows] Plusieurs fenêtres
    } : { $value ->
        [yes] oui
       *[no] non
    }

## The core's errors and problems, as the app says them (`said.rs`)

# What the model's validation finds wrong with an element, after the element's name.
problem = { $problem ->
        [id-twice] son identifiant est utilisé deux fois
        [layer-unnamed] un calque a besoin d'un nom
        [no-such-layer] est sur un calque que le projet n'a pas
        [material-out-of-range] la couleur et l'opacité d'un matériau doivent être comprises dans [0, 1]
        [texture-size] une texture doit couvrir une surface
        [storey-height] un étage doit avoir une hauteur positive
        [not-a-number] contient une valeur qui n'est pas un nombre
        [slab-outline] le contour de sa dalle de plancher n'est pas un polygone simple
        [slab-thickness] une dalle de plancher doit avoir une épaisseur
        [room-through-slab] le sol d'une pièce ne peut pas descendre à travers la dalle de plancher de son étage
        [room-over-height] le sol d'une pièce doit rester sous la hauteur de son étage
        [unclimbable] ses contremarches sont trop hautes ou trop basses pour monter : donnez-lui autant de contremarches qu'il faut pour que chacune mesure entre 13 et 22 cm, ou changez la hauteur de l'étage
        [hidden-not-here] porte une marque de masquage, mais n'est pas un élément de son niveau
        [layered-not-here] se trouve sur un calque, mais n'est pas un élément de son niveau
        [outline-not-simple] son contour n'est pas un polygone simple
        [panel-face] un panneau a besoin d'une face de trois points ou plus et d'une épaisseur
        [object-tilt] l'inclinaison d'un objet doit rester sous 90°
        [object-size] la taille d'un objet ne peut pas être négative
        [measurement-ends] les extrémités d'une cote doivent être distinctes
        [opacity] une opacité est comprise entre 0 et 1
        [underlay-size] une image de fond doit avoir une taille
        [panel-layout] des panneaux posés sur un toit ont besoin d'une taille, d'une épaisseur, d'une inclinaison inférieure à un angle droit, et d'au moins une rangée et une colonne
        [roof-sides] un toit a besoin d'un pan par côté de son contour
        [roof-window-size] une fenêtre de toit a besoin d'une taille
        [roof-window-outline] une fenêtre de toit a besoin d'un contour de trois points ou plus
        [stair-size] un escalier a besoin d'une largeur et d'un giron
        [stair-well] le jour d'un escalier est une longueur nulle ou positive
        [stair-flights] un escalier droit a une volée, un L ou un U deux, chacune d'au moins une contremarche
        [text-size] un texte a besoin d'une taille
        [text-empty] un texte a besoin d'un contenu
        [wall-too-short] un mur doit être assez long pour se raccorder
        [wall-thickness] un mur doit avoir une épaisseur
        [wall-elsewhere] son mur n'est pas dans ce niveau
        [opening-outline] une ouverture a besoin d'un contour
        [opening-too-long] ne tient pas le long de son mur
        [opening-below-floor] descend sous le sol de son niveau
        [sectional-not-door] seule une porte a un vantail sectionnel
        [leaves] une porte a d'un à trois vantaux, une fenêtre de zéro à trois
       *[openings-overlap] chevauche une autre ouverture de son mur
    }
# Why an edit is refused.
edit-error = { $error ->
        [no-level] ce niveau n'existe pas dans le projet
        [cut-through-opening] la coupe traverse une ouverture
        [cut-at-end] une coupe doit être à l'intérieur du mur, loin de ses extrémités
        [not-a-cut] une coupe doit aller d'un bord de la pièce à l'autre, en passant par l'intérieur
        [not-touching] les pièces doivent se toucher, ou se faire face de part et d'autre d'un mur au plus, pour être fusionnées
        [merge-leaves-hole] fusionnées, les pièces laisseraient un trou entre elles
        [walls-not-in-line] les murs doivent être alignés et bout à bout pour être fusionnés
        [thickness-differs] les murs doivent avoir la même épaisseur pour être fusionnés
        [tops-differ] le haut des murs diffère là où ils se rejoignent
        [mesh-would-turn] chaque mur porte une porte ou une fenêtre dessinée par un maillage, et ils vont en sens contraires : l'une se retournerait
        [joint-held] un autre mur se dresse à leur jonction : fusionnés, il resterait à l'écart
        [too-far-to-merge] les murs sont trop éloignés ou trop de biais pour être fusionnés, même de force
        [no-storey-below] il n'y a pas d'étage sous celui-ci
        [no-wall-below] aucun mur de l'étage du dessous ne se trouve sous celui-ci, assez près pour l'y aligner
        [cannot-align] aligné sur le mur du dessous, ce mur se détacherait de ses voisins ou en chevaucherait un
        [roof-window-alone] une fenêtre de toit ne va qu'avec son toit
        [same-wall] un mur ne peut pas être fusionné avec lui-même
        [same-room] une pièce ne peut pas être fusionnée avec elle-même
        [no-floor-slab] ce niveau n'a pas de dalle de plancher
        [floors-differ] les sols des pièces sont à des hauteurs différentes : mettez-les d'abord au même niveau
        [nothing-to-copy] rien à copier : une ouverture ne va qu'avec son mur, une fenêtre de toit qu'avec son toit
        [no-outer-walls] aucun mur extérieur de l'étage du dessous à copier : ses murs ne le ferment pas, ou ils sont déjà dessinés ici
        [empty-name] un calque a besoin d'un nom
        [last-layer] un projet garde au moins un calque
        [no-layer] ce calque n'existe pas dans le projet
        [last-storey] un projet garde au moins un étage
        [storeys-out-of-order] le sol d'un étage doit être au-dessus de celui de l'étage du dessous
        [same-level] ils sont déjà sur ce niveau
        [roof-not-generated] le toit garde les faces de Live Home 3D ou n'est pas construit : modifiez d'abord un de ses pans
        [no-gable] le toit n'a pas de pignon
        [gables-closed] ses pignons sont déjà fermés
        [gables-under-floor] la sous-face du toit ne monte pas au-dessus du sol le long de ses pignons
        [gables-off-floor] ses pignons sont hors de la dalle de l'étage : aucun mur n'y tient
        [no-quarter-turn] seul un toit de quatre pans tourne d'un quart
       *[gables-of-another] les murs le long de ses pignons ferment ceux d'un autre toit : ils sont à ce toit
    }
# Why the generator builds no roof.
roof-refused = { $why ->
        [outline] son contour se croise ou a un côté de trop ou de moins
        [side] un pan est d'un type non construit, en pente au-delà de 75° ou sous 0,5° sans être plat, avec un débord négatif ou sans épaisseur, ou plat à côté d'un pan en pente
        [no-slope] aucun pan n'est en pente : un toit plat a tous ses pans en pente à 0°
        [overhangs] ses débords retournent un côté, ou dépassent un angle trop aigu
        [in-line] deux pans alignés ont des pentes différentes : donnez-leur une même pente, ou faites deux toits avec un mur entre eux
        [near-gable] un pignon est presque aligné avec un pan en pente : mettez-le en pente, ou retirez le coin entre eux
        [unbounded] une partie se trouve entre des pignons seuls et monterait sans fin
        [segment] un segment au-dessus du premier d'un pan est plat, un pignon, pentu de plus de 75° sans être vertical, ou ne monte pas au-dessus de celui du dessous
        [open] ses faces ne se ferment pas : un pignon le long d'un côté dont le contour rentre le décale, ou deux pans alignés ont des pentes différentes
       *[window] une fenêtre de toit doit rester dans le versant de son pan, à l'écart des autres
    }
# Why an underlay is not placed by two points.
placing-error = { $error ->
        [same-picture-points] les deux points de l'image sont confondus : prenez deux points distincts
        [same-plan-points] les deux points du plan sont confondus : prenez deux points distincts
       *[no-distance] la distance entre les deux points doit être supérieure à zéro
    }
edit-refused = la modification casserait le modèle : { $issues }
refusal-issue = { $element } : { $problem }
edit-roof-not-built = le toit ne peut pas être construit : { $why }
edit-no-element = aucun élément { $id } sur lequel la modification puisse agir dans ce niveau
edit-no-material = aucun matériau { $id } dans le projet
called-element = { $kind ->
         [wall] le mur
         [door] la porte
         [window] la fenêtre
         [opening] l'ouverture
         [room] la pièce
         [slab-opening] la trémie
         [roof] le toit
         [roof-window] la fenêtre de toit
         [object] l'objet
         [dimension] la cote
         [panel] le panneau
         [underlay] l'image de fond
         [stair] l'escalier
         [text] le texte
        *[floor-slab] la dalle de plancher
    } sur { $level }
called-element-named = { $kind ->
         [wall] le mur
         [door] la porte
         [window] la fenêtre
         [opening] l'ouverture
         [room] la pièce
         [slab-opening] la trémie
         [roof] le toit
         [roof-window] la fenêtre de toit
         [object] l'objet
         [dimension] la cote
         [panel] le panneau
         [underlay] l'image de fond
         [stair] l'escalier
         [text] le texte
        *[floor-slab] la dalle de plancher
    } « { $name } » sur { $level }
called-storey = l'étage « { $name } »
called-placed = { $kind ->
        [wall] le mur posé
        [opening] l'ouverture posée
        [room] la pièce posée
        [slab-opening] la trémie posée
        [object] l'objet posé
        [roof] le toit posé
        [dimension] la cote posée
        [underlay] l'image de fond posée
        [stair] l'escalier posé
       *[text] le texte posé
    }
called-unknown = un élément
sheet-too-large = à { $scale }, la vue a besoin de { $needed } mm, le papier lui laisse { $room } mm
library-bad-name = { $path } : son nom doit être fait de minuscules, de chiffres et de `-`
library-not-gltf = { $path } : ce n'est pas un fichier glTF binaire
library-bad-metadata = { $path } : sa description est illisible
library-taken = { $path } : le nom `{ $name }` est pris par { $first }
bundle-zip = ce n'est pas un zip lisible
bundle-io = lecture ou écriture d'une entrée impossible
bundle-model = model.json n'est pas un modèle home3d
bundle-not-a-project = ce zip n'est pas un projet home3d
bundle-newer = écrit par un home3d plus récent (schéma { $schema }, celui-ci lit jusqu'au schéma { $reads })
bundle-older = écrit par un home3d plus ancien (schéma { $schema }, celui-ci lit à partir du schéma { $since }) : importez de nouveau son projet LH3D
bundle-bad-path = fichier inattendu dans le paquet : { $path }
bundle-missing-file = le modèle fait référence à { $path }, que le paquet ne contient pas
lh3d-zip = ce n'est pas un projet Live Home 3D (pas un zip)
lh3d-io = lecture d'une entrée du projet impossible
lh3d-no-project = ce n'est pas un projet Live Home 3D : pas de project.xml
lh3d-not-utf8 = project.xml n'est pas en UTF-8
lh3d-xml = project.xml est mal formé
lh3d-unexpected = inattendu dans project.xml : { $what }

## The drawings, in the plan and on a sheet (the core's)

drawing-area = { $area } m²
drawing-area-offset = { $area } m² ; { $offset } m
drawing-level = Niveau : { $level }
drawing-scale = Échelle 1/{ $denominator }
