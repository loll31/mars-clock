# Journal des modifications

Format inspiré de [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/) ;
numéros de version selon le [versionnage sémantique](https://semver.org/lang/fr/).

## [1.3.1] « Chambeyron » — 2026-12-26

### Corrigé

- macOS : les couleurs de l'horloge pouvaient clignoter, surtout les textes du haut et
  pendant le passage du rover, après un changement de profil de couleur de l'écran
  (ouverture de session, veille).

## [1.3.0] « Chambeyron » — 2026-12-25

### Ajouté

- Le rover choisi traverse de temps en temps le fond de l'horloge et tire au laser sur
  les chiffres qui changent : au hasard, ou toutes les 1 à 60 minutes (heure locale ou
  LMST). L'animation se règle ou s'arrête dans les réglages.
- Alarme : le rover tire chaque jour à l'heure choisie, en LMST ou en UTC, pendant 1 à
  60 secondes. Un clic sur l'horloge l'arrête. L'horloge cachée réapparaît pour
  l'occasion.
- Alarme horaire de 3 secondes, en LMST ou en UTC. Les alarmes sont prioritaires sur
  les autres passages.
- Bruit du laser de SuperCam enregistré sur Mars (NASA/JPL-Caltech/LANL/CNES/CNRS/
  ISAE-Supaero), avec un niveau pour les passages et pour chaque alarme.

### Corrigé

- Conversion : les lettres tapées dans un champ sont ignorées ; elles effaçaient le
  nombre sélectionné.

## [1.2.0] « Chambeyron » — 2026-12-24

### Ajouté

- « Convertir une heure… » : conversion dans les deux sens entre l'heure LMST d'un
  rover et l'heure sur Terre (ordinateur, JPL, LANL, CNES ou UTC). La touche X
  l'ouvre depuis l'horloge ; Tab passe d'un nombre à l'autre, + et − le modifient.
- Touche H pour l'aide, et double-clic sur l'horloge pour la cacher.
- Version Linux (PC 64 bits) : un seul fichier à lancer, sans rien installer, sur
  les distributions à glibc 2.28 ou plus récente.
- Linux : commande `mars-clock --toggle` pour afficher ou cacher l'horloge, à
  associer à une touche dans les réglages du bureau (utile sous Wayland).

### Modifié

- + et − ne changent que la taille de l'horloge ; les autres fenêtres gardent la leur.
- Menu : Langue se trouve juste avant Réglages.
- « À propos » : le copyright (LJR) mène au dépôt GitHub.
- macOS : les drapeaux du menu Langue restent affichés avec une application compilée
  pour macOS 27.

## [1.1.0] « Chambeyron » — 2026-12-22

### Ajouté

- Fenêtre « Réglages… » : raccourci global modifiable, longitude de l'heure LMST,
  couleur du fond (palette), premier plan, lancement à l'ouverture de session et
  recherche d'une mise à jour.
- Heure LMST calculée au choix pour le site d'atterrissage (heure officielle de la
  mission) ou pour la position actuelle du rover, saisie à la main ou lue au JPL.
- Fenêtre « À propos » avec icône, photo du nom de version, liens, changelog et
  licences.
- macOS : menu par clic droit sur l'horloge, comme sous Windows.
- Licence MIT (`LICENSE`) et avis des bibliothèques embarquées
  (`THIRD-PARTY-LICENSES.txt`), aussi inclus dans l'application.

### Modifié

- Les binaires publiés sont tous générés par la chaîne de build de GitHub, avec une
  attestation de provenance, et non déposés de l'extérieur.
- Le raccourci global affiche ou cache l'horloge ; il ne faisait que l'afficher.
- macOS : le raccourci par défaut est ⌃⌥⌘R au lieu de ⌃⌥R (Ctrl+Alt+R reste
  celui de Windows).
- Menu de l'icône allégé : premier plan, ouverture de session et mise à jour sont
  passés dans les réglages. Une nouvelle version est signalée à côté de
  « Réglages… ».
- Titulaire des droits : Laurent JR.

### Corrigé

- L'heure des rovers avançait d'environ 5 s sur l'heure officielle des missions :
  le calcul utilisait la longitude réelle d'atterrissage au lieu de celle de
  l'horloge de mission.
- macOS : le raccourci restait sans effet quand un gestionnaire de fenêtres comme
  Magnet utilisait déjà ⌃⌥R.

## [1.0.1] — 2026-12-22

### Ajouté

- L'exécutable Windows porte l'icône de l'application (Mars et ses deux cratères),
  visible dans l'Explorateur, le menu Démarrer et Alt+Tab.

## [1.0.0] — 2026-12-22

Première version publiée.

- Sol et heure solaire moyenne locale (LMST) de Curiosity et de Perseverance, par
  la méthode Mars24.
- Heures du JPL, du LANL et du CNES (heure d'été comprise), jour de l'année et
  semaine ISO.
- Icône de la zone de notification, menu aussi par clic droit.
- Interface en français, anglais, allemand, espagnol, italien et russe.
- Raccourcis clavier, configuration mémorisée.
- Lancement à l'ouverture de session (option).
- Vérification des nouvelles versions sur GitHub.

[1.3.1]: https://github.com/loll31/mars-clock/compare/v1.3.0...v1.3.1
[1.3.0]: https://github.com/loll31/mars-clock/compare/v1.2.0...v1.3.0
[1.2.0]: https://github.com/loll31/mars-clock/compare/v1.1.0...v1.2.0
[1.1.0]: https://github.com/loll31/mars-clock/compare/v1.0.1...v1.1.0
[1.0.1]: https://github.com/loll31/mars-clock/compare/v1.0.0...v1.0.1
[1.0.0]: https://github.com/loll31/mars-clock/releases/tag/v1.0.0
