# home3d's French pack: every message of the English one (`../en/home3d.ftl`), with the same variables, in the
# glossary's French terms (`docs/GLOSSARY.md`). A no-break space (U+00A0) comes before a colon, as French writes it.

language-name = Français

## The menus

menu-file = Fichier
menu-edit = Édition
menu-view = Affichage
menu-settings = Réglages…
menu-version = v{ $version }
file-new = Nouveau
file-open = Ouvrir…
file-open-sample = Ouvrir la maison exemple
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

status-no-project = Ouvrez un projet depuis le menu Fichier, ou la maison exemple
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
roof-pitch = Pente (°)
roof-overhang = Débord (m)
roof-thickness = Épaisseur (m)
roof-side-pitch = Pente du pan (°)
roof-side-overhang = Débord du pan (m)
roof-side-thickness = Épaisseur du pan (m)
roof-gable-no-pitch = Un pignon n'a pas de pente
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
roof-not-built = le toit ne peut pas être construit : son contour n'est ni convexe ni fait d'angles droits : l'angle en ({ $x }, { $y }) fait { $degrees }°
roof-no-gable = pas de toit à pignons sur ce contour ({ $refused }) : Croupes le couvre
roof-squared = Toit posé sur le contour mis d'équerre : un côté tourné de { $turned }° au plus
roof-no-walls = pas de murs ici ni dessous : tracez le toit par ses coins
roof-regions-apart = les zones choisies ne se touchent pas, ou les murs ont changé : choisissez de nouveau des zones voisines
roof-previous-side = Pan précédent
roof-next-side = Pan suivant
roof-side-of = Pan { $side } sur { $count }
roof-sloped-side = Pan en pente
roof-gable-side = Pignon
roof-side-other = Un pan d'un type donné par Live Home 3D ({ $code }), non construit ici : un pignon dès que le toit est modifié
roof-same-for-every-side = Idem pour tous les pans
roof-same-for-every-side-hint = Le débord et l'épaisseur de ce pan pour tous les pans, sa pente pour tous ceux en pente
roof-elevation = Élévation (m)
roof-turn-ridge = Tourner le faîtage
roof-turn-ridge-hint = Ses pans deviennent des pignons et ses pignons des pans, ses fenêtres tournées avec eux
roof-turn-ridge-disabled = Un toit construit ici, de deux pans et deux pignons alternés ; modifiez d'abord un pan d'un toit importé
roof-close-gables = Fermer les pignons par des murs
roof-close-gables-hint = Des murs le long de chaque pignon jusqu'à la sous-face du toit, en rehaussant ceux qui s'y trouvent : une porte ou une fenêtre s'y pose comme dans tout mur
roof-close-gables-disabled = Un toit construit ici avec un pignon ; modifiez d'abord un pan d'un toit importé
roof-gables-closed = { $edit } : ils restent tels quels si le toit change, refermez-les alors
roof-made-gables = Le toit est désormais construit par ses pans : { $count ->
        [one] { $count } pan d'un type donné par Live Home 3D est devenu un pignon
       *[other] { $count } pans d'un type donné par Live Home 3D sont devenus des pignons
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
