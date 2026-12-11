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
