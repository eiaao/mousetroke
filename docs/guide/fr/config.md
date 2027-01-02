---
title: "Configuration, sauvegarde et mises à jour"
description: "Trouvez la configuration et les journaux de Mousetroke, exportez et restaurez les paramètres, rechargez les modifications, mettez l’application à jour ou désinstallez-la."
order: 11
---

# Configuration, sauvegarde et mises à jour

## Emplacements des fichiers

| Fichier | Windows | Mac |
|---|---|---|
| Configuration | `%APPDATA%\mousetroke\config.json` | `~/Library/Application Support/mousetroke/config.json` |
| Journal d’exécution | `%APPDATA%\mousetroke\mousetroke.log` | `~/Library/Logs/mousetroke/mousetroke.log` |

Les journaux tournent vers `mousetroke.log.old` après avoir dépassé 1 Mo. **À propos → Emplacements des fichiers** affiche les chemins réels. **Ouvrir le dossier** ouvre le répertoire de configuration ; **Ouvrir le journal** ouvre le journal d’exécution, et **Exporter le diagnostic** enregistre la version, le système, un résumé des réglages et le journal récent dans un seul fichier à côté du journal et le copie dans le presse-papiers, à joindre lors d’un signalement. Sous **Importer et exporter**, **Afficher dans l’Explorateur de fichiers** sous Windows ou **Afficher dans le Finder** sur Mac révèle la configuration.

## Édition portable (Windows)

Pour garder le programme et ses données ensemble (sur une clé USB ou un dossier synchronisé, ou sans écrire dans `%APPDATA%`), téléchargez [`mousetroke-portable.zip`](https://github.com/eiaao/mousetroke/releases/latest/download/mousetroke-portable.zip) et extrayez-le dans un dossier accessible en écriture. En plus de `mousetroke.exe`, l’archive contient un modèle, `mousetroke.ini.sample`. Au premier démarrage, le programme le copie en `mousetroke.ini` :

```ini
[mousetroke]
edition=portable
data=data
```

Lorsque `mousetroke.ini` se trouve à côté de `mousetroke.exe` et contient `edition=portable`, la configuration, les statistiques, le journal d’exécution, l’état des mises à jour et le cache de la fenêtre des paramètres sont tous enregistrés dans le dossier `data` à côté de l’exe. `data=` peut être remplacé par un chemin relatif au dossier de l’exe ou par un chemin absolu (par exemple `D:\Sync\mousetroke`). **À propos** affiche **Portable** après le numéro de version, et **Emplacements des fichiers** affiche les chemins réels.

- La mise à jour automatique ne remplace que `mousetroke.exe` ; `mousetroke.ini` et vos données ne sont pas touchés. Extraire une archive plus récente par-dessus le dossier ne remplace que le modèle, pas votre `mousetroke.ini` modifié. Faites vos modifications dans `mousetroke.ini`, pas dans le modèle.
- Le dossier doit être accessible en écriture. Dans un emplacement protégé comme `C:\Program Files`, les données ne peuvent pas être enregistrées et la mise à jour automatique échoue.
- Activer **Activer les gestes au démarrage de Windows** écrit toujours une entrée de démarrage dans le registre, et la première notification système enregistre le nom d’application dont les notifications ont besoin. Les deux se font par utilisateur et ne demandent pas de droits d’administrateur.
- Pour passer de l’édition normale à l’édition portable, commencez par **Quitter** Mousetroke depuis la zone de notification et fermez les paramètres, puis copiez les fichiers de `%APPDATA%\mousetroke` dans le dossier `data` ; vous pouvez aussi lancer l’édition portable et utiliser **Importer et exporter**. Supprimez à la fois `mousetroke.ini` et `mousetroke.ini.sample` pour revenir à l’édition normale (si vous ne supprimez que `mousetroke.ini`, il est recréé à partir du modèle au prochain démarrage). Après avoir modifié ou supprimé `mousetroke.ini`, quittez Mousetroke, fermez les paramètres et relancez-le pour que le changement soit pris en compte.
- Si le dossier est synchronisé entre plusieurs ordinateurs (par exemple avec Syncthing), ajoutez aussi `local=%LOCALAPPDATA%\mousetroke` à `mousetroke.ini`. Les statistiques, le journal, l’état des mises à jour et le cache de la fenêtre des paramètres restent alors sur chaque ordinateur ; seuls `mousetroke.exe`, `mousetroke.ini` et `config.json` sont partagés. Sur un nouvel ordinateur, il suffit de lancer `mousetroke.exe` depuis le dossier synchronisé. Les `%VARIABLES%` sont développées ; si une variable n’existe pas, `local=` est ignoré. Modifiez tout de même les paramètres sur un seul ordinateur à la fois.
- Ne laissez pas Mousetroke sur deux ordinateurs utiliser en même temps les mêmes données (par exemple le même dossier `data` sur un disque synchronisé) ; les réglages enregistrés en dernier écrasent les précédents.

## Configuration de la pause en plein écran

`settings.pause_on_fullscreen` est un booléen valant `true` par défaut. Le champ `fullscreen_policy` d’une application accepte `"inherit"` (par défaut, réglage global), `"allow"` (garder actifs) ou `"pause"` (mettre en pause en plein écran). Les deux réglages concernent les gestes de souris et les déclencheurs de bord. L’absence de ces champs conserve le comportement précédent.

`disabled_buttons`, dans la portée d’une application ou d’un groupe, liste les boutons de souris transmis directement à l’application : `"right"`, `"middle"`, `"x1"` et `"x2"`. La liste est vide par défaut. Les versions 0.4.14 et antérieures l’ignorent et la suppriment en enregistrant la configuration.

`settings.scribble_bomb` est un booléen valant `true` par défaut : lorsqu’un geste dépasse 50 segments et est annulé, une bombe est lancée sur le curseur (au plus une fois toutes les 30 secondes, et jamais lorsqu’une application en plein écran est au premier plan).

`settings.stall_cancel_ms` est une durée en millisecondes valant `10000` par défaut : une fois la traînée affichée, rester immobile pendant cette durée annule le geste. Dans les préférences, l’option s’appelle **Pause en plein geste avant annulation**. La valeur `0` la désactive, uniquement dans le fichier de configuration.

`settings.mac_reverse_wheel` est un booléen valant `false` par défaut, effectif uniquement sous macOS : il inverse le défilement vertical des molettes classiques, ainsi que les gestes à la molette ; le trackpad et la Magic Mouse ne changent pas. Dans les préférences, l’option s’appelle **Inverser le sens de la molette**.

`settings.trail.glow` est un booléen valant `true` par défaut, sans effet sur Mac : avec `false`, le halo autour de la traînée disparaît et seul un trait uni de l’épaisseur configurée est dessiné. Dans les préférences, l’option s’appelle **Apparence → Traînée → Halo**.

`settings.trail.gray_unmatched` est un booléen valant `false` par défaut : avec `true`, la traînée est grise tant qu’elle ne correspond à aucun geste, puis reprend la couleur configurée. Dans les préférences, l’option s’appelle **Apparence → Traînée → Gris si non reconnu**.

`settings.trail.gradient` fait varier la couleur de la traînée le long du tracé : `"rainbow"` (arc-en-ciel) ou `"duo"` (deux couleurs) ; en l’absence de valeur ou avec toute autre valeur, la traînée est unie. Avec deux couleurs, elle passe de `color_normal` à `settings.trail.color_end` (`#RRGGBB`, `#FF4D8D` par défaut), puis revient, en boucle ; l’opacité vient de `color_normal`. Dans les préférences : **Apparence → Traînée → Couleur**. Les versions 0.4.14 et antérieures ignorent ces deux champs et les suppriment à l’enregistrement de la configuration.

`settings.label.background` est la couleur de fond des flèches, du nom du geste et des autres messages, au format `#RRGGBBAA` (`#14181CC8` par défaut). Les deux derniers chiffres donnent l’opacité : `00` signifie aucun fond et, en dessous de 50 %, le texte reçoit un contour. Dans les préférences : **Apparence → Nom du geste → Fond**. Les versions 0.4.18 et antérieures ignorent ce champ et le suppriment à l’enregistrement de la configuration.

`settings.label.outline` est un booléen, `true` par défaut : avec `false`, le texte n’a jamais de contour, même si le fond est très léger. Dans les préférences : **Apparence → Nom du geste → Fond → Contour du texte**. Les versions 0.4.18 et antérieures ignorent ce champ et le suppriment à l’enregistrement de la configuration.

## Exporter, importer et restaurer

Sous **Importer et exporter → Fichier de configuration Mousetroke**, cliquez sur **Exporter…** et enregistrez une sauvegarde JSON.

**Importer…** sert aux configurations partagées par d’autres personnes. Il ouvre un aperçu qui liste les gestes du fichier par application ; ceux que vous cochez sont fusionnés avec votre configuration actuelle, et, par défaut, rien de ce que vous avez déjà n’est remplacé. Les gestes qui exécutent des commandes ou des scripts, ou ouvrent des programmes, sont importés désactivés, avec « (à vérifier) » après le nom, pour que vous puissiez les vérifier avant de les activer. Les gestes ayant le même tracé qu’un geste déjà activé au même endroit ne sont pas importés par défaut ; en cocher un remplace le geste existant. Les préférences ne sont importées que si vous cochez cette option, et même alors cet ordinateur conserve son compte de synchronisation et sa langue.

**Restaurer depuis une sauvegarde…** remplace toute la configuration actuelle, préférences comprises, par une sauvegarde que vous avez exportée. Le compte de synchronisation de cet ordinateur est conservé. Vous pouvez annuler un import ou une restauration avec Ctrl+Z sous Windows ou ⌘+Z sur Mac tant que les paramètres sont ouverts.

Avant de modifier le JSON à la main, exportez une sauvegarde. Pour une restauration directe, quittez le moteur et fermez les paramètres, remplacez `config.json` par la sauvegarde, puis rouvrez Mousetroke. Garder les paramètres fermés évite que son enregistrement automatique n’écrase le fichier restauré.

## Importer depuis StrokesPlus.net

Disponible uniquement sous Windows.

Sous **Importer et exporter → Importer depuis StrokesPlus.net**, cliquez sur **Choisir un fichier et prévisualiser…** et choisissez le fichier de réglages de StrokesPlus.net, `StrokesPlus.net.json`, pour ouvrir la page d’import. Les actions sont regroupées par appli ; chaque ligne affiche le tracé, l’action convertie et le nombre d’utilisations dans StrokesPlus.net. Cliquez sur une ligne pour voir les étapes ou le script d’origine. Les actions sont réparties dans trois onglets :

- **Prêt** : se convertit entièrement. Les actions activées et déjà utilisées dans StrokesPlus.net sont sélectionnées par défaut.
- **À vérifier** : se convertit, mais peut ne pas se comporter exactement pareil, par exemple un clic se fait maintenant à la position actuelle du pointeur. Les actions dont le tracé est identique à celui d’un geste existant ou d’un autre geste importé figurent aussi ici. Ces éléments sont importés désactivés, avec « (à vérifier) » après le nom ; vérifiez-les, puis activez-les.
- **Ignorés** : n’est pas importé, regroupé par raison. Cela comprend les scripts JavaScript modifiés ou écrits par vous (seuls les scripts fournis avec StrokesPlus.net et non modifiés sont convertis), les actions qui mélangent des opérations sur des fenêtres ou des applis avec d’autres étapes, les raccourcis clavier autonomes, les expansions de texte, les macros, les actions d’événement, les déclencheurs par zone de l’écran et les règles d’appli qui reconnaissent la classe ou le titre de fenêtre.

**Prêt** et **À vérifier** ont chacun **Tout sélectionner** et **Ne rien sélectionner**, qui n’agissent que sur l’onglet concerné ; **Rétablir les suggestions** rétablit la sélection de départ. **Masquer les jamais utilisés** est activé par défaut ; désactivez-le pour voir et sélectionner les actions jamais utilisées.

Si **Ajouter à la bibliothèque de gestes** est coché, les formes de gestes sont ajoutées à la bibliothèque de gestes pour que d’autres applis puissent les réutiliser ; ouvrez l’option pour choisir les tracés à ajouter. Les règles d’appli deviennent des applis ; une règle qui liste plusieurs noms de programmes avec `|` devient un groupe ; la règle de bureau fournie avec StrokesPlus.net devient **Bureau** ; les applications ignorées deviennent des applis dont les gestes sont désactivés.

**Fusionner avec les réglages actuels** s’ajoute à l’existant. **Remplacer les gestes actuels** efface d’abord vos gestes, la bibliothèque de gestes, les groupes et les règles d’appli, et conserve vos préférences. Vous pouvez annuler l’import avec Ctrl+Z tant que les réglages sont ouverts.

## Synchroniser avec WebDAV

Les paramètres peuvent conserver une copie de la configuration sur un serveur WebDAV comme Jianguoyun (坚果云). Dans **Importer et exporter → Synchronisation de la configuration (WebDAV)**, activez-la et renseignez l'adresse du serveur (`https://dav.jianguoyun.com/dav/` par défaut), le compte, un mot de passe d'application et le chemin du fichier distant (`我的坚果云/mousetroke-config.json` par défaut ; sur Jianguoyun le fichier doit être dans un dossier de synchronisation, écrit « dossier/fichier »). Testez la connexion, puis, dans la même section, envoyez la configuration actuelle ou téléchargez-la et remplacez-la. Les mots de passe d'application Jianguoyun se créent dans Informations du compte → Sécurité ; utilisez ce mot de passe, pas celui de connexion. La synchronisation est manuelle et ne tourne jamais en arrière-plan ; l'envoi écrase le fichier distant et le téléchargement remplace la configuration de cet ordinateur (Ctrl+Z ou ⌘+Z l'annule tant que les paramètres sont ouverts). Les identifiants sont stockés en clair dans `config.json` et absents du rapport de diagnostic.  La copie envoyée omet le compte, le mot de passe d'application et les réglages de synchronisation : chaque ordinateur renseigne les siens, et tout le reste, préférences comprises, voyage avec le fichier.

L'adresse du serveur peut aussi commencer par `http://`. Les adresses du réseau local fonctionnent directement ; pour une adresse sur Internet, Mousetroke explique les risques la première fois et ne se connecte qu'après votre confirmation. http n'est pas chiffré : le compte, le mot de passe d'application et la configuration circulent en clair ; préférez https quand c'est possible.

## Rechargement et réinitialisation

Le moteur surveille l’horodatage du fichier de configuration. Windows vérifie environ une fois par seconde ; Mac vérifie dans la branche de maintenance planifiée toutes les deux secondes. Un changement reçu pendant un geste est appliqué après la fin de la capture. Un JSON invalide laisse la configuration active précédente en vigueur et enregistre une erreur dans le journal.

Tant que le fichier de configuration est lisible, l’interface des paramètres n’a pas de bouton de réinitialisation aux valeurs par défaut. Pour repartir des valeurs intégrées, quittez Mousetroke et fermez les paramètres, sauvegardez puis supprimez ou renommez `config.json`, puis rouvrez. Un fichier manquant est initialisé avec les valeurs par défaut de la plateforme. Un fichier endommagé n’est pas écrasé. Cliquez sur **Utiliser les valeurs par défaut et conserver le fichier original** en haut de la fenêtre des paramètres pour revenir aux valeurs par défaut ; le fichier endommagé est renommé et conservé dans le même dossier.

## Mises à jour

**Préférences → Rechercher les mises à jour automatiquement** est activé par défaut et interroge GitHub une fois par jour. Désactivez-le là pour arrêter les vérifications automatiques. Utilisez **À propos → Rechercher des mises à jour** pour une vérification manuelle et **Nouveautés** pour les notes de version. Un élément de menu de nouvelle version ouvre aussi À propos. Si GitHub est inaccessible, la vérification bascule automatiquement vers le miroir `dl.mousetroke.com`. Sous Windows et sur Mac, le téléchargement dans l’application bascule aussi, avec la même vérification SHA-256.

Sous Windows, **Mettre à jour** télécharge l’exécutable, vérifie son SHA-256, remplace la copie en cours d’exécution et redémarre. **Ouvrir la page de téléchargement** est disponible pour une installation manuelle.

Sur Mac, **Mettre à jour** télécharge le DMG, vérifie le SHA-256, l’identité du bundle, la version et l’exigence de signature, remplace l’application et redémarre. L’ancien bundle va à la Corbeille après l’arrêt ; un échec de remplacement ou de passation au redémarrage le restaure. **Télécharger manuellement** est disponible si le dossier d’installation n’est pas inscriptible ou si la mise à jour échoue. Les mises à jour dans l’application évitent une nouvelle invite de quarantaine du navigateur et préservent l’identité d’installation utilisée pour les autorisations. Un nouveau téléchargement depuis le navigateur peut de nouveau exiger **Ouvrir quand même**.

Sous Linux, rien n’est téléchargé ni installé automatiquement. Quand une nouvelle version sort, une notification et une entrée dans le menu de la zone de notification l’indiquent. **Télécharger le paquet** télécharge le deb dans le navigateur ; double-cliquez dessus pour l’installer, puis rouvrez Mousetroke depuis le menu des applications. Le SHA-256 n’est pas vérifié automatiquement ici ; au besoin, comparez-le avec `SHA256SUMS.txt` sur la page de la version.

## Désinstallation

Sous Windows : désactivez **Activer les gestes au démarrage de Windows** dans les Préférences, **Quittez** depuis la zone de notification, fermez les paramètres, puis supprimez l’exécutable et `%APPDATA%\mousetroke` si vous n’avez plus besoin des paramètres ou des journaux. Pour l’édition portable, après avoir désactivé le démarrage avec Windows, il suffit de supprimer le dossier entier ; si `data=` pointe vers un autre emplacement, supprimez aussi ce dossier séparément.

Sur Mac : **Quittez** depuis la barre des menus, fermez les paramètres et supprimez `Mousetroke.app`. Pour aussi supprimer les données, supprimez `~/Library/Application Support/mousetroke` et `~/Library/Logs/mousetroke`. Retirez Mousetroke des éléments d’ouverture à la connexion dans les Réglages Système. Conservez une sauvegarde exportée si vous êtes susceptible de réinstaller.

Voir le [dépannage](troubleshooting.md) pour les erreurs de configuration et les journaux manquants.
