---
title: "Règles par application"
description: "Ajoutez des applications, des groupes de programmes, personnalisez les gestes, excluez des applications et réglez la pause en plein écran avec des exceptions par application."
order: 6
---

# Règles par application

## Ajouter une application

Cliquez sur **Ajouter une appli…** dans la barre latérale. Choisissez **Gestes propres à cette appli** ou **Désactiver les gestes dedans**, puis :

- Sélectionnez une entrée sous **En cours d’exécution**.
- Cliquez sur **Choisir une fenêtre**, puis cliquez sur la fenêtre de l’application ; Échap ou un clic droit annule.
- Utilisez **Parcourir…** pour choisir l’application.
- Déposez une application ou son raccourci dans la fenêtre des paramètres. Mac accepte les bundles `.app` et les fichiers exécutables ; ses portées utilisent les identifiants de bundle quand ils sont disponibles.

Les règles Windows peuvent correspondre à un nom d’exécutable ou à un chemin complet, sans tenir compte de la casse. Les identités d’application Mac ressemblent en général à `com.apple.Safari`. Utilisez le sélecteur plutôt que de deviner l’identité. La portée de l’application apparaît dans la barre latérale et peut avoir ses propres gestes de souris et bords d’écran.

## Gestes propres à une appli et gestes globaux

**Toutes les applications** contient les gestes globaux. Un geste propre à une application est prioritaire sur le geste global correspondant. Avec **Utiliser aussi les gestes globaux** activé, les liaisons globales restent disponibles quand les liaisons de l’application ne correspondent pas. Désactivez-le pour n’utiliser que les gestes de cette application.

Par exemple, ajoutez un navigateur, créez un geste `↓→` au bouton droit et assignez-y une action différente. Les autres applications conservent l’action globale de `↓→`. Pour copier une configuration existante, utilisez [Dupliquer](gestures.md#rechercher-copier-et-désactiver) dans sa portée et modifiez la liaison. Pour enregistrer un tracé une seule fois et lui donner une action différente dans chaque application, utilisez la [bibliothèque de gestes](gesture-library.md).

L’éditeur de gestes indique où la liaison est enregistrée. Faites un clic droit sur le geste dans la liste et choisissez **Copier vers / Déplacer vers…**, sélectionnez les applications de destination, puis cliquez sur **Copier** ou **Déplacer**. Vous pouvez cibler plusieurs applications déjà ajoutées à la fois, ou ajouter une application depuis la boîte de dialogue. Les copies ont des réglages indépendants ; un déplacement retire la liaison de sa portée d’origine. Si une destination contient déjà le même tracé, choisissez de l’ignorer ou de le remplacer. L’opération entière peut être annulée depuis la notification. Une liaison copiée dans une application dont les gestes sont désactivés est conservée, mais ne s’exécutera qu’une fois les gestes réactivés pour cette application.

## Bureau (Windows et Linux)

**Bureau** dans la barre latérale regroupe les gestes tracés sur une zone vide du bureau. Il fonctionne comme la portée d’une appli : vous pouvez lui donner ses propres gestes, choisir **Utiliser aussi les gestes globaux** ou désactiver **Utiliser les gestes**. Sous Windows, il utilise par défaut les gestes globaux et les bords d’écran, plus deux gestes de bureau : le tracé de **Nouvel onglet** crée un nouveau dossier, et maintenir le bouton droit en cliquant avec le bouton gauche renomme l’icône sélectionnée.

Sur le bureau, fermer, réduire, agrandir ou épingler une fenêtre, quitter une appli et la forcer à quitter sont ignorés, afin qu’ils ne puissent pas ouvrir la boîte de dialogue d’arrêt ni terminer l’Explorateur de fichiers.

Les réglages issus d’une version antérieure n’ont pas de **Bureau**, pas plus que ceux où vous l’avez retiré : choisissez **Bureau** en haut de la liste **Ajouter une appli…**, ou utilisez **Choisir une fenêtre** et cliquez sur le bureau. Son ajout apporte les deux gestes intégrés. Si **Utiliser aussi les gestes globaux** est désactivé, les bords d’écran globaux hérités ne répondent plus sur le bureau ; les bords d’écran définis dans **Bureau** lui-même continuent de fonctionner. Le Mac ne distingue pas encore le bureau ; les gestes qui y sont tracés s’appliquent à l’appli au premier plan. Sous Linux, **Bureau** ne peut être ajouté que depuis la liste **Ajouter une appli…** ; il est vide au départ et ne prend pas en charge les bords d’écran.

## Groupes de programmes

Rangez un type d’applications dans un même groupe : les gestes du groupe s’appliquent à toutes les applications qu’il contient, sans avoir à les configurer une par une. Cliquez sur **Groupe** en haut de la barre latérale pour en créer un : partez des suggestions **Navigateurs**, **Éditeurs de code**, **Bureautique** et **Messagerie** (seules les applications détectées sur cet ordinateur sont listées ; vous pouvez en ajouter ou en retirer) ou créez un groupe vide. Le nom et l’icône sont modifiables ; l’icône peut être une icône intégrée ou celle d’une application du groupe. Une installation neuve (premier lancement, pas encore de fichier de configuration) ne fournit que les groupes dont au moins une application est détectée sur cet ordinateur ; sans application de bureautique, par exemple, il n’y a pas de groupe **Bureautique**. Ils ne contiennent aucun geste, donc le comportement est le même que sans groupes, et chacun garde la liste complète des applications suggérées : une application similaire installée plus tard y entre automatiquement. Dans la fenêtre de création, les modèles intégrés figurent sous **Groupes suggérés** : ceux sans aucune application détectée sur cet ordinateur sont masqués, et ceux déjà créés sont placés en dernier (vous pouvez tout de même en créer un autre).

La page du groupe permet d’ajouter et de retirer ses applications, de régler **Utiliser les gestes**, **Utiliser aussi les gestes globaux** et **En plein écran**, et d’ajouter des gestes et des coins de déclenchement comme pour une application. Une application ne peut appartenir qu’à un seul groupe : changez-la dans **Groupe** sur la page de l’application, ou ajoutez-la depuis la page d’un groupe pour la déplacer de son ancien groupe. Les groupes de la barre latérale se déplient pour lister leurs applications en dessous ; la ligne du groupe indique le nombre de gestes. Les applications sans réglages propres sont aussi listées ; ouvrez-en une pour lui ajouter des gestes. En ajoutant une application, vous pouvez choisir directement son groupe ; depuis la page d’un groupe, ce groupe est présélectionné.

Vous pouvez aussi utiliser votre propre image comme icône de groupe : cliquez sur **Importer une image…** dans le choix d’icône (PNG, JPG, WebP, SVG ou ICO), puis faites glisser et zoomez pour recadrer un carré. L’image est réduite en petite icône et enregistrée dans le fichier de configuration ; elle suit donc les configurations exportées. Dans la barre latérale, cliquez sur le groupe sélectionné pour le déplier ou le replier. Un clic droit sur un groupe ou une application ouvre un menu pour ajouter un geste, renommer, changer l’icône, ajouter des applications, déplacer vers un groupe, activer ou désactiver, basculer **Utiliser aussi les gestes globaux**, ou supprimer. Appuyez sur F2 sur un groupe ou une application sélectionnés pour les renommer directement dans la barre latérale. Vous pouvez aussi faire glisser : déposez une application sur un groupe pour l’y mettre, hors de tout groupe pour l’en retirer, ou entre deux applications pour la placer là ; faites glisser les groupes pour les réordonner. Les applications sont triées par nom jusqu’à ce que vous les déplaciez ; ensuite votre ordre est conservé et les nouvelles vont à la fin. Cet ordre ne concerne que la barre latérale. Échap annule le glisser. Un clic droit sur une zone vide de la liste permet d’ajouter une application ou de créer un groupe.

L’ordre de correspondance est application → groupe → **Toutes les applications** : d’abord les gestes propres à l’application, puis ceux du groupe, enfin les gestes globaux. Si une application désactive **Utiliser aussi les gestes globaux**, ni les gestes du groupe ni les globaux ne sont utilisés ; si un groupe désactive **Utiliser aussi les gestes globaux**, ses applications n’utilisent que leurs propres gestes et ceux du groupe. Si un groupe désactive **Utiliser les gestes**, les applications du groupe sans réglage propre ne réagissent pas aux gestes, et celles qui ont un réglage propre le suivent. **En plein écran** suit le réglage de l’application ; quand elle choisit « Suivre le réglage global », on consulte ensuite le groupe.

Supprimer un groupe supprime aussi ses gestes, mais les réglages propres des applications sont conservés. Si le groupe contient des gestes, une confirmation est demandée d’abord, avec la liste des applications concernées. La suppression peut être annulée.

Lors de la première sauvegarde d’une configuration contenant des groupes, l’ancienne est sauvegardée sous `config.v2.bak.json`. Les versions 0.3.10 et antérieures ne peuvent pas lire une configuration avec groupes ; ne rétrogradez pas après avoir utilisé des groupes. Si vous devez revenir en arrière, supprimez d’abord les groupes, ou remettez cette sauvegarde.

## Désactiver les gestes dans une appli

Sélectionnez l’application dans la barre latérale et désactivez **Utiliser les gestes**. Cela désactive ses propres gestes, les gestes globaux et les déclencheurs de bords d’écran. Les boutons droit, du milieu et latéraux passent normalement. Les liaisons enregistrées sont conservées ; réactiver **Utiliser les gestes** les rétablit. Le bouton corbeille **Retirer cette application**, en haut à droite de la page de l’application, supprime la portée propre à l’application.

Pour laisser un seul bouton à une application, inutile de désactiver tous les gestes. Sous **Boutons de souris désactivés**, sur la page de l’application ou du groupe, sélectionnez le bouton droit, celui du milieu ou les boutons latéraux. Par exemple, si votre logiciel de CAO fait pivoter la vue avec le bouton du milieu, désactivez-le : les gestes du bouton droit continuent de fonctionner. Un bouton désactivé est transmis directement à l’application : les gestes qui commencent par lui (globaux, du groupe et de l’application elle-même) et « bord de l’écran + ce bouton » ne se déclenchent pas. Les gestes qui commencent par un autre bouton, comme droit + milieu, ne sont pas concernés. Les boutons désactivés dans un groupe valent pour toutes ses applications et ne peuvent pas être réactivés sur la page d’une application ; celles où **Utiliser aussi les gestes globaux** est désactivé ne sont pas concernées.

C’est utile pour le bureau à distance, les machines virtuelles, la modélisation 3D, les outils de conception et les éditeurs de jeux qui utilisent le glisser au bouton droit ou du milieu. La liste **Désactivation conseillée** du sélecteur affiche les applications connues de ces catégories détectées sur cet ordinateur et permet de toutes les désactiver en une fois.

Sous Windows, vous pouvez aussi saisir dans le champ de recherche du sélecteur un nom de fichier de programme, comme `photoshop.exe` ; séparez plusieurs noms par des virgules ou des espaces pour tous les désactiver en une fois. La correspondance porte sur le nom du fichier, ignore la casse et fonctionne quel que soit l’emplacement d’installation.

Vous pouvez aussi attribuer à un geste l’action **Désactiver les gestes dans cette appli** : tracez-le dans une appli pour y désactiver les gestes. Les gestes ne peuvent pas les y réactiver ; rouvrez les réglages et réactivez **Utiliser les gestes**.

## Plein écran et premier démarrage

La pause automatique en plein écran est activée par défaut : le moteur évite de démarrer des gestes et des déclencheurs de bord tant que l’application au premier plan est détectée en plein écran. Cela couvre les jeux, la vidéo et les présentations en plein écran ; c’est distinct de l’état de pause manuel. Sous Windows, la détection vérifie une fenêtre sans bord couvrant son écran et exclut les fenêtres du bureau et du shell. Mac compare la fenêtre de l’application au premier plan aux limites de l’écran. Une application qui semble en plein écran peut donc se comporter différemment sur les deux plateformes.

Désactivez « Mettre les gestes en pause en plein écran » dans les préférences pour modifier le réglage global. Chaque application propose « Suivre le réglage global », « Garder actifs » et « Mettre en pause » sous « En plein écran » ; un choix explicite par application est prioritaire. Pour utiliser les gestes globaux dans Chrome en plein écran, ajoutez Chrome, gardez l’héritage des gestes globaux et choisissez « Garder actifs ». Aucun geste propre à Chrome n’est nécessaire. La pause manuelle et les exclusions restent applicables.

Pour un jeu en fenêtre ou un bureau à distance, ajoutez une exclusion explicite. Pour tout mettre en pause, utilisez la [commande de la zone de notification/barre des menus ou le raccourci de pause](getting-started.md#pause).

Le guide de premier lancement montre les applications détectées qui ont souvent besoin de leur propre glisser à la souris. Les entrées cochées sont désactivées quand vous le terminez. Vérifiez-les avant de continuer. La configuration intégrée du Mac comprend aussi des portées désactivées pour les applications d’exclusion suggérées installées sur cet ordinateur (celles qui ne sont pas installées sont omises) ; celles-ci n’ont pas de liaisons propres. Vous pouvez modifier les exclusions plus tard depuis la barre latérale.

Suivant : [bibliothèque de gestes](gesture-library.md), [actions](actions.md), [sauvegarde de la configuration](config.md), [dépannage](troubleshooting.md).
