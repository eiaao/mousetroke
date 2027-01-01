---
title: "Actions"
description: "Choisissez une action prédéfinie dans la bibliothèque ou modifiez les touches, fenêtres, applications, URL, commandes, menus et scripts Lua des actions avancées."
order: 5
---

# Actions

Sélectionnez ou créez un geste, puis cliquez sur **Choisir une action** sous **Action**. Recherchez ce que vous voulez faire ou parcourez une catégorie, renseignez les paramètres nécessaires et cliquez sur **Utiliser cette action**. La [bibliothèque d’actions](action-library.md) répertorie toutes les actions prédéfinies et leur disponibilité sous Windows et sur Mac, notamment le texte littéral, la date et l’heure, la disposition des fenêtres et l’alimentation. La catégorie **Amusement** regroupe des animations plein écran, comme un feu d’artifice, une bombe ou une pluie d’argent ; elles ne s’affichent que par-dessus l’écran et n’affectent aucune fenêtre. Sélectionnez-en une et cliquez sur **Essayer** pour la prévisualiser.

Les actions existantes affichent **Remplacer**. Les actions prédéfinies qui correspondent à une action avancée modifiable proposent aussi **Convertir en action avancée** ; les actions natives expliquent pourquoi la conversion est indisponible. **Envoyer un raccourci…**, en haut du sélecteur, enregistre une combinaison de touches sur place ; la catégorie **Avancées** ouvre les commandes, Lua et les menus. Les éditeurs ci-dessous restent accessibles, y compris par **Changer le type d'action**.

**Linux · Capturer et annoter** — Sur l’écran du geste, tracez un rectangle, cliquez sur une fenêtre ou utilisez la zone du geste. Copiez directement ou annotez, pixellisez et prélevez des couleurs avant de copier ou d’enregistrer en PNG. La capture nécessite `kde-spectacle` et « Enregistrer sous » nécessite `kdialog`. L’épinglage est indisponible.

**Linux · Capturer et reconnaître le texte / Capturer et envoyer à l’IA** — Entourez une zone ou tracez un rectangle pour copier le texte ou l’afficher dans un panneau. Seules les actions avec un modèle envoient la sélection au service configuré. Le portefeuille KDE conserve la clé. Paquets pour les captures et la reconnaissance locale

`sudo apt install kde-spectacle tesseract-ocr tesseract-ocr-eng tesseract-ocr-fra`

## Envoyer des touches

Pour créer cette action, cliquez sur **Envoyer un raccourci…** en haut du sélecteur, enregistrez ou saisissez une combinaison, puis cliquez sur **Utiliser cette action** ; modifiez-la ensuite ici. Saisissez une [séquence de touches](key-sequences.md), ou cliquez sur **Enregistrer**, appuyez sur le raccourci puis cliquez sur **Terminé**. Par exemple, `^c` copie sous Windows ; `#c` copie sur Mac. **Aide sur la syntaxe** ouvre le guide de syntaxe.

Avant l’envoi, Mousetroke active la fenêtre qui se trouvait sous le curseur au début du geste (sur Mac, il la place aussi au premier plan), et les touches lui sont envoyées plutôt qu’au programme qui a le focus. Exception : pour les gestes aux bords de l’écran, les touches vont à l’application au premier plan. Pour saisir du texte littéral, choisissez **Insérer du texte** dans la [bibliothèque d’actions](action-library.md), ou utilisez la [saisie texte prioritaire](key-sequences.md#texte-et-échappement) via Lua.

## Actions de fenêtre

Choisissez une opération, appliquée à la cible du geste :

| Opération | Comportement |
|---|---|
| Réduire | Réduit la fenêtre. |
| Agrandir / restaurer | Bascule entre la taille agrandie et la taille restaurée. |
| Fermer | Demande à la fenêtre de se fermer. |
| Toujours au premier plan / non | Bascule le premier plan sous Windows ; non pris en charge et désactivé dans l’éditeur Mac. |

Le contrôle des fenêtres sur Mac utilise l’Accessibilité. **Agrandir / restaurer** appuie sur le bouton Zoom de l’application, donc la taille obtenue suit le comportement de celle-ci ; il ne demande pas le plein écran natif et ignore les fenêtres déjà réduites. Les applications peuvent différer dans les opérations de fenêtre qu’elles exposent.

## Ouvrir une appli

**Application** accepte un exécutable sous Windows ; **Parcourir…** le sélectionne. Sur Mac, utilisez un identifiant de bundle comme `com.apple.Safari`, un chemin `.app` ou un chemin d’exécutable. **Arguments** est facultatif. Sur Mac, les arguments sont découpés en gérant les guillemets ; utilisez des chemins complets pour les exécutables en ligne de commande.

**Si déjà lancée** propose **Passer dessus** ou **En ouvrir une autre**. Windows propose aussi **Exécuter en tant qu’administrateur**. Mac ne prend pas en charge l’élévation de privilèges ni les options de lancement avec filtre de fenêtre. Il n’y a pas de champs classe/titre/regex dans l’éditeur d’actions actuel.

## Ouvrir une URL

Renseignez **URL** et, facultativement, **Navigateur**. Laissez Navigateur vide pour le navigateur par défaut. Windows accepte un exécutable de navigateur ; Mac accepte un identifiant de bundle ou un chemin d’application de navigateur. Les boutons **Insérer** ajoutent le texte sélectionné, le texte du presse-papiers, le nom de l’application, l’ID de processus ou des espaces réservés pour le titre de la fenêtre.

Pour une recherche web sur le texte sélectionné, définissez l’URL sur :

```text
https://www.google.com/search?q=%MS_SELECTED_TEXT%
```

Sélectionnez du texte dans une application, puis effectuez le geste. Le texte est encodé pour les URL dans le modèle ; les modèles de recherche et de traduction continuent d’utiliser le service choisi même si la sélection est une adresse. Mousetroke ouvre directement les adresses sélectionnées commençant par `http://`, `https://` ou `www.` uniquement lorsque le champ URL contient seulement `%MS_SELECTED_TEXT%` ; `www.` reçoit un préfixe `https://`. Les adresses aux extensions courantes, comme `github.com/eiaao`, sont reconnues sans préfixe. L’action intégrée « Recherche web » ouvre aussi directement une adresse sélectionnée au lieu de la rechercher.

## Exécuter une commande

Saisissez la commande dans la zone de texte. **Insérer** ajoute des variables. Windows l’exécute via un `cmd.exe /C` masqué ; Mac utilise `/bin/zsh -c`. C’est de la syntaxe shell, donc mettez les arguments entre guillemets correctement. Le texte substitué n’est pas échappé pour le shell ; évitez d’injecter du texte sélectionné non fiable dans des commandes.

Par exemple, la commande Windows suivante ouvre le Gestionnaire des tâches :

```text
taskmgr.exe
```

Sur Mac, utilisez plutôt **Ouvrir une appli** avec `com.apple.ActivityMonitor`.

## Média et système

L’éditeur propose **Lecture / pause**, **Piste suivante**, **Piste précédente**, **Volume +**, **Volume −**, **Muet**, **Luminosité +** et **Luminosité −**.

Sous Windows, la luminosité s’ajuste par défaut de 10 points de pourcentage via DDC/CI avec un recours à WMI. Pour changer le pas (de 1 à 50), utilisez **Plus lumineux** ou **Moins lumineux** de la [bibliothèque d’actions](action-library.md). Sur Mac, la luminosité envoie les touches de luminosité pour l’écran intégré ; le DDC/CI externe n’est pas pris en charge. Sur Mac, les fonctions Lua de luminosité peuvent lire et régler l’écran intégré. Voir [bords de l’écran](screen-edges.md).

## Afficher un menu

Cliquez sur **+ Ajouter un élément**, saisissez le **Nom de l’élément**, puis choisissez une action dans chaque élément. Cliquez sur la flèche devant un élément, ou sur l’action sous son nom, pour le déplier ou le replier ; les nouveaux éléments se déplient automatiquement. Utilisez **Monter**, **Descendre** et **Supprimer l’élément** pour l’organiser. Le menu apparaît à la position du geste. L’éditeur n’expose pas de champ de nombre de colonnes et n’offre pas d’autre type de menu dans un élément. Mac et Linux prennent en charge une seule colonne ; les réglages multi-colonnes sont signalés comme non pris en charge.

Cliquez sur l’icône d’un élément pour la changer ou la masquer. Utilisez des séparateurs pour regrouper les éléments. Ceux sans action sont grisés. Sous Windows et Linux, réglez le style et la taille dans les préférences. Sur Mac, le menu système est utilisé. À l’ouverture des réglages, l’application demande les icônes manquantes ou périmées aux sites en utilisant uniquement le domaine de chaque URL. Le site peut voir votre adresse IP et l’heure de la requête.

## Script Lua

Collez un script complet définissant `ms_action`. L’éditeur pointe vers les [bases de Lua](lua-basics.md), la [référence de l’API](lua-api.md) et les [exemples](lua-examples.md). La zone de texte accepte la tabulation comme deux espaces.

<a id="variables"></a>

## Variables

Utilisez ces espaces réservés dans **Ouvrir une URL → URL**, **Exécuter une commande** et **Ouvrir une appli → Application / Arguments**. Ils ne sont pas développés dans les chaînes de touches, le code Lua, les noms de menu ou Navigateur.

| Variable | Valeur |
|---|---|
| `%MS_SELECTED_TEXT%` | Sélection capturée quand l’action en a besoin ; vide si indisponible. |
| `%MS_CLIPBOARD_TEXT%` | Texte actuel du presse-papiers, capturé à la demande. |
| `%MS_PID%` | ID de processus de la cible. |
| `%MS_EXE%` | Identité de l’exécutable cible : chemin sous Windows ; identifiant de bundle ou chemin d’exécutable sur Mac. |
| `%MS_APP_NAME%` | Partie nom de fichier de l’identité, qui peut être un identifiant de bundle sur Mac. |
| `%MS_WID%` | Identifiant de fenêtre de la plateforme, en texte décimal. |
| `%MS_WIN_NAME%` | Titre de la fenêtre cible ; Mac le récupère via l’Accessibilité quand nécessaire. |
| `%MS_MOUSE_X%`, `%MS_MOUSE_Y%` | Coordonnées à l’écran au début du geste. |
| `%MS_MOUSE_Y_FLIP%` | Coordonnée basse de l’écran virtuel moins la coordonnée Y de départ du geste. |
| `%MS_GESTURE_LEFT%`, `%MS_GESTURE_TOP%`, `%MS_GESTURE_RIGHT%`, `%MS_GESTURE_BOTTOM%` | Coordonnées à l’écran gauche, haut, droite et bas du cadre englobant le tracé du geste (droite et bas inclus) ; définies uniquement à l’exécution d’un geste. |
| `%MS_TARGET_MODE%` | Toujours `UnderCursor` ; conservé pour les anciens scripts. |

Les variables de cible indisponibles peuvent être absentes ; les espaces réservés inconnus restent inchangés. Seul le texte sélectionné reçoit un encodage URL automatique dans un modèle d’URL. Les autres substitutions sont insérées telles quelles. Lua utilise les [arguments d’entrée](lua-basics.md#arguments-dentrée) et les fonctions `ms` plutôt que le développement d’espaces réservés.
