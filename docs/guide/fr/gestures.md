---
title: "Gestes de souris"
description: "Enregistrez des tracés et des formes à la souris, combinez boutons, molette et touches du clavier, et réglez la reconnaissance des gestes."
order: 3
---

# Gestes de souris

## Enregistrer un tracé directionnel

Ouvrez **Toutes les applications → Gestes de souris → Nouveau geste**. Nommez-le, puis choisissez **Comment ça commence** : **Maintenir le bouton droit enfoncé**, **Maintenir le bouton du milieu enfoncé**, **Maintenir le bouton latéral 1 enfoncé** ou **Maintenir le bouton latéral 2 enfoncé**. Les boutons latéraux correspondent à X1 et X2.

Dans la zone de dessin, maintenez le bouton gauche ou droit, dessinez et relâchez. La zone d’enregistrement accepte l’un ou l’autre bouton, indépendamment du déclencheur choisi. Les segments droits deviennent un tracé directionnel, comme `←` ou `↓→` ; retracez pour le remplacer. Cliquez sur **Choisir une action**, recherchez ou parcourez la [bibliothèque d’actions](action-library.md), puis sélectionnez une action prédéfinie et renseignez les paramètres nécessaires. Enregistrez un raccourci personnalisé avec **Envoyer un raccourci…** en haut du sélecteur, et utilisez **Avancées** pour les commandes, scripts Lua ou menus ; voir [Actions](actions.md). Essayez le geste en dehors des paramètres avec son vrai bouton déclencheur.

## Enregistrer une forme

Les courbes comme C, O ou S sont des gestes de forme. L’enregistreur détecte automatiquement un tracé ou une forme. Si nécessaire, cliquez sur **Utiliser comme forme** ou **Utiliser comme tracé** après avoir dessiné, ou choisissez **+ Ajouter une étape → Dessiner une forme**.

Dessinez la même forme 2 à 3 fois, en gardant le même point de départ et le même sens. Relâchez après chaque exemple. Au moins un exemple valide est nécessaire pour enregistrer ; l’enregistreur conserve jusqu’à cinq exemples et peut retirer des exemples individuels. Suivez ses messages de cohérence et de conflit. Les gestes de forme s’exécutent au relâchement du bouton déclencheur.

## Ajouter des boutons, la molette ou des touches

Sous **Ensuite**, cliquez sur **+ Ajouter une étape**. Vous pouvez ajouter **Tracer un geste**, **Dessiner une forme**, un bouton de la souris sous **Cliquer avec un bouton**, **Haut** / **Bas** sous **Faire tourner la molette**, ou **Maintenir une touche**. Cette dernière option enregistre la touche du clavier sur laquelle vous appuyez.

Par exemple, commencez avec le bouton droit et ajoutez un clic gauche, ou ajoutez un coup de molette vers le haut pour répéter une action de volume en maintenant le déclencheur. Les étapes sont ordonnées : effectuez-les dans l’ordre affiché tout en gardant le bouton déclencheur enfoncé. Retirez une étape avec son bouton ×.
Sous **Touches de modification**, cochez Ctrl, Maj ou Alt (et ⌘ sur Mac) pour les utiliser avec le bouton de déclenchement. Maintenez-les avant ou après avoir appuyé sur le bouton de déclenchement ; une touche de modification plus un simple clic sur le bouton de déclenchement fonctionne aussi (par exemple **Maj + bouton droit**). Les touches de modification gauche et droite comptent pour la même touche. Dans la liste des gestes, ces gestes sont décrits en commençant par la touche de modification et affichent un petit badge sur l’icône. Quand aucun geste n’utilise la touche de modification maintenue, les gestes sans elle sont reconnus comme d’habitude.


### Maintenir le bouton gauche + touches ou boutons de souris

Quand **Comment ça commence** est réglé sur **Maintenir le bouton gauche enfoncé**, vous pouvez ajouter des touches du clavier, ou les boutons droit, central ou latéraux depuis **Cliquer avec un bouton** : une étape (comme `B`) ou une séquence (comme `E` puis `W`, ou `1` deux fois). Maintenez le bouton gauche, appuyez sur les touches, puis relâchez le bouton pour exécuter l’action. Dès que vous appuyez sur une touche qui prolonge un geste, une indication en bas de l’écran affiche les touches pressées jusque-là, ou le nom du geste quand il n’en reste qu’un et que toutes ses touches ont été pressées. Si vous appuyez ensuite sur une touche qui ne prolonge aucun geste, cette tentative est annulée et relâcher le bouton gauche ne fait rien. Le clic gauche habituel, le glisser et la sélection de texte ne sont pas affectés : tant que le bouton gauche est maintenu, seules les touches qui prolongent un geste sont interceptées, et jamais Ctrl, Maj, Alt ni Win. Si vous n’appuyez pas sur la première touche du clavier dans les 3 secondes suivant l’appui sur le bouton gauche, aucune touche du clavier n’est interceptée pour ce maintien (les boutons de souris ne sont pas concernés par cette limite). C’est pratique pour garder la main gauche sur le clavier, par exemple : faire glisser pour sélectionner du texte, garder le bouton gauche enfoncé, appuyer sur `B`, puis relâcher le bouton pour chercher la sélection avec Bing. Vous pouvez aussi n’utiliser que la souris : associez **Maintenir le bouton gauche enfoncé + cliquer avec le bouton droit** à « Copier », faites glisser pour sélectionner du texte, gardez le bouton gauche enfoncé, cliquez avec le bouton droit, puis relâchez ; la sélection est copiée et aucun menu contextuel n’apparaît.

Si vous appuyez sur des touches ou cliquez avec des boutons de souris sans bouger après avoir appuyé sur le bouton gauche, l’application reçoit un clic gauche au relâchement : maintenir sur un lien ou un bouton le déclenche donc. Pour les actions sans rapport avec la sélection, comme fermer un onglet ou remonter en haut de page, **Maintenir le bouton droit enfoncé + cliquer avec le bouton gauche** convient mieux : ce clic gauche n’est jamais transmis à l’application.

Quand vous relâchez le bouton gauche, Mousetroke transmet d’abord le relâchement à l’application, puis exécute l’action : les actions comme tout sélectionner ou renommer ne sont donc pas annulées par ce clic. Les actions qui utilisent le texte sélectionné (rechercher ou traduire la sélection, ou une URL ou une commande contenant `%MS_SELECTED_TEXT%`) lisent le texte avant le relâchement, et une action qui ne fait que copier ou couper (Ctrl+C ou Ctrl+X sous Windows, ⌘C ou ⌘X sur Mac) s’exécute aussi avant le relâchement. Si l’action est un script Lua, un menu ou une copie combinée à d’autres touches, rester immobile sur un texte déjà sélectionné peut faire perdre la sélection ; utilisez plutôt l’une des actions ci-dessus.

Vous pouvez aussi ajouter une seule étape de molette (Haut ou Bas sous **Faire tourner la molette**), par exemple pour régler le volume en maintenant le bouton gauche : appuyez sur le bouton gauche sans bouger la souris et tournez la molette ; l’action s’exécute à chaque cran, autant de fois que vous tournez. Si vous avez bougé après avoir appuyé (par exemple en faisant défiler pendant une sélection de texte) ou si un cran est déjà parvenu à l’application pendant cet appui, la molette défile normalement. La molette doit être la seule étape et ne peut pas être combinée avec des touches. L’application reçoit toujours l’appui et le relâchement du bouton gauche : au relâchement, un clic a lieu là où vous avez appuyé. Le plus sûr est de maintenir le bouton sur une zone vide ou sur le bureau.

Pour les gestes directionnels, **Exécuter dès la reconnaissance** s’exécute sans attendre le relâchement. Cela convient aux actions de molette répétées. Les formes attendent toujours le relâchement. **Ne pas afficher le nom du geste pendant le tracé** masque le nom pour cette liaison.

## Reconnaissance et apparence

Sous **Préférences → Reconnaissance** :

| Réglage | Effet |
|---|---|
| Durée d’immobilité avant de traiter en clic | 500 ms par défaut ; curseur de 150 à 1500 ms. Restez sans bouger pendant cette durée pour laisser passer un clic ou un glisser normal. |
| Sensibilité du tracé | 30 px par défaut ; curseur de 10 à 80 px. Des valeurs plus faibles reconnaissent les tracés plus courts mais rendent les gestes accidentels plus faciles à déclencher. |

Sous **Apparence**, on trouve **Thème de l’interface** (Système, Clair ou Sombre ; s’applique immédiatement à la fenêtre des préférences). **Retour pendant le tracé** est un aperçu animé avec trois onglets en haut : **Traînée**, **Flèches de direction** et **Nom du geste** ; la barre du bas contient l’interrupteur et les options de l’onglet actif. Les trois interrupteurs sont indépendants. Par exemple, désactivez seulement les flèches pour ne voir que la traînée pendant le tracé, le nom s’affichant dès qu’un geste correspond ; **Nom du geste** gère aussi l’indication **Non reconnu** quand rien ne correspond. Les nombres se modifient avec − et + ou se saisissent directement. La traînée propose épaisseur, couleur, opacité, **Halo** (Windows uniquement, activé par défaut ; désactivé, il ne reste qu’un trait uni de l’épaisseur choisie), **Estomper à la fin** et **Gris si non reconnu** (désactivé par défaut ; activé, la traînée est grise tant qu’elle ne correspond à aucun geste). Avec **Nom du geste** activé, la traînée disparaît aussitôt au relâchement, sans s’estomper. Les flèches et le nom du geste partagent la taille (16–96 px, 24 px par défaut ; à augmenter sur les écrans haute résolution), la couleur et l’opacité. La durée d’affichage (0,3–3 s, 0,6 s par défaut : combien de temps le nom du geste et l’indication « non reconnu » restent après un geste) se règle dans l’onglet **Nom du geste**. La traînée et le texte ont chacun une couleur et une opacité ; sauf si **Gris si non reconnu** est activé, ils ne changent pas de couleur quand un geste est reconnu. Enfin vient **Lancer une bombe en cas de gribouillage (œuf de Pâques)**, activée par défaut : lorsqu’un geste devient trop long et est annulé, une bombe tombe sur le curseur, au plus une fois toutes les 30 secondes et jamais dans les applications plein écran. Il n’y a pas de curseur pour le seuil de reconnaissance des formes.

## Rechercher, copier et désactiver

Appuyez sur **Ctrl+F** sous Windows ou **⌘+F** sur Mac pour rechercher dans la liste actuelle par nom, tracé ou action. Utilisez **Gestes de souris** / **Bords de l’écran** et les filtres par bouton/position ; **Désactivé** affiche les entrées désactivées.

Le menu **Trier**, en haut à droite de la liste, affiche les gestes dans l’ordre manuel, les plus récents d’abord, par nom, par tracé ou les plus utilisés d’abord. Seul l’ordre manuel modifie l’ordre dans la configuration : faites glisser un geste pour le déplacer, ou sélectionnez-le et appuyez sur Alt+↑/↓ (⌥+↑/↓ sur Mac) ; le changement peut être annulé. Pendant une recherche, l’ordre ne peut pas être modifié : videz d’abord la recherche. Les autres options ne changent que l’affichage, et le tri par tracé regroupe les gestes qui commencent de la même façon. Le nombre d’utilisations provient des statistiques de cet ordinateur. Le choix est mémorisé sur cet ordinateur pour toutes les applications.

Un simple clic ne fait que sélectionner un geste dans la liste. Faites un double-clic, appuyez sur Entrée ou cliquez sur le bouton ✎ à droite de la ligne pour ouvrir l’éditeur. Tant que l’éditeur est ouvert, cliquer sur un autre geste bascule vers celui-ci. La partie droite de chaque ligne indique ce que fait réellement l’action, par exemple le domaine du site web, le moteur de recherche ou le nom du dossier ; survolez-la pour voir la valeur complète. La recherche porte aussi sur ce texte.

Faites un clic droit sur un geste dans la liste et choisissez **Dupliquer**, ou sélectionnez-le et appuyez sur Ctrl+D / ⌘+D. **Copier vers / Déplacer vers…** dans le menu contextuel place un geste dans d’autres applications ; voir [règles par application](per-app.md). Donnez à la copie un tracé différent : des dessins identiques dans une même portée entrent en conflit, ne comptez donc pas sur leur ordre dans la liste pour choisir une action. Utilisez l’interrupteur **Activé** / **Désactivé** de l’éditeur, ou la barre d’espace sur une ligne sélectionnée de la liste, pour désactiver un geste sans le supprimer. Les liaisons désactivées ne réservent plus leur déclencheur par elles-mêmes. **Renommer** dans le menu contextuel, ou F2 sur un geste sélectionné, le renomme directement dans la liste.

Suivant : [bibliothèque de gestes](gesture-library.md), [bords de l’écran](screen-edges.md), [règles par application](per-app.md), [syntaxe d’envoi de touches](key-sequences.md).
