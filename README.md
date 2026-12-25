# Mars Clock 🔴

Widget de bureau affichant l'heure **LMST** (Local Mean Solar Time — heure solaire
moyenne locale) des rovers martiens **Curiosity** (cratère Gale) et **Perseverance**
(cratère Jezero), avec le numéro de **sol** de la mission, le MTC (Coordinated Mars
Time) et l'heure UTC terrestre.

Fenêtre sans bordure, coins arrondis, toujours au premier plan, déplaçable à la
souris. Pas de bouton dans la barre des tâches : l'application vit dans la zone
de notification (icône de planète orange, à côté de l'horloge Windows). Écrit en Rust avec [egui/eframe](https://github.com/emilk/egui) —
fonctionne sous **Windows 10/11**, **macOS** (Tahoe et suivants, Intel ou
Apple Silicon) et **Linux** (PC 64 bits).

De temps en temps, une silhouette du rover choisi traverse le fond de l'horloge,
derrière les textes, et s'arrête pour tirer au laser (ChemCam ou SuperCam) ; voir
[Animation](#animation).

## Utilisation

| Action | Effet |
|---|---|
| Glisser (bouton gauche) | Déplacer le widget |
| Clic droit | Même menu que l'icône de notification (voir ci-dessous) |
| Page préc. / Page suiv. | Heure affichée : rover, JPL, LANL, Toulouse |
| C / P | Curiosity / Perseverance |
| J / L / T | JPL (Pasadena) / LANL (Los Alamos) / CNES (Toulouse) |
| U | Temps universel (UTC) |
| X | Ouvrir la fenêtre « Convertir une heure » |
| H | Aide |
| ← ↑ → ↓ | Déplacer la fenêtre, sans sortir de l'écran (Maj : pas de 1 px) |
| Ctrl + flèche | Envoyer la fenêtre sur l'écran voisin dans cette direction |
| + / − | Agrandir / réduire l'horloge (60 % à 300 %) ; les autres fenêtres gardent leur taille |
| Échap ou double-clic | Cacher la fenêtre |
| Ctrl+Alt+R (macOS : ⌃⌥⌘R) | Afficher / cacher la fenêtre (raccourci global, modifiable dans les réglages) |

Icône de la zone de notification :

| Action | Effet |
|---|---|
| Clic gauche | Afficher / cacher l'horloge |
| Clic droit | Menu : choix du rover, heures sur Terre, afficher / cacher, Convertir une heure, langue, Réglages, Aide (touches et méthode de calcul), À propos, Quitter |

Le menu de l'icône affiche l'heure locale des centres de la mission, avec leur
décalage UTC (heure d'été comprise) : **JPL** (Pasadena), **LANL** (Los Alamos)
et **CNES** (Toulouse) ; un clic sur l'une l'affiche dans l'horloge. Il donne
aussi le jour de l'année et le numéro de semaine ISO.

### Réglages

La fenêtre « Réglages… » (menu de l'icône) permet de :

- changer le raccourci global : « Modifier », puis taper la combinaison (lettre,
  chiffre ou F1 à F12, avec au moins deux touches de modification dont Ctrl ou
  Commande) ;
- choisir la longitude utilisée pour l'heure LMST (voir ci-dessous) ;
- choisir la couleur du fond de l'horloge dans une palette (les textes deviennent
  foncés sur un fond clair) ;
- régler ou arrêter l'animation du rover, son alarme et son bruit (voir ci-dessous) ;
- garder l'horloge au premier plan ;
- la lancer à l'ouverture de session ;
- rechercher une mise à jour.

Si le système refuse la combinaison, l'ancienne est conservée. Certaines
applications interceptent un raccourci sans que le système le signale : s'il
reste sans effet, en choisir un autre.

### Longitude de l'heure LMST

- **Site d'atterrissage** (par défaut) : heure officielle de la mission. Le JPL
  règle l'horloge sur la longitude visée et ne l'a pas modifiée ensuite, bien que
  les rovers se soient posés environ 0,02° plus à l'est (5 s d'écart).
- **Position actuelle du rover** : heure solaire moyenne là où il se trouve,
  rappelée par la longitude affichée sur l'horloge. La longitude est se saisit
  pour chaque rover, ou se lit au JPL par un bouton.

Les positions viennent des cartes publiques de suivi des missions
(`mars.nasa.gov/mmgis-maps`), avec le sol correspondant. Si la position actuelle
est choisie, elles sont relues au lancement puis toutes les 24 heures ; une
longitude saisie à la main n'est remplacée que si l'on clique sur le bouton. Sans
connexion, les dernières valeurs connues sont conservées.

### Animation

- **Au hasard** (par défaut) : le rover passe toutes les 3 à 7 minutes et tire sur
  les chiffres de l'heure LMST quand la minute change. Le « 59 » brûle et disparaît à
  l'instant où « 00 » s'affiche ; au changement d'heure, les minutes brûlent aussi.
- **Toutes les 1 à 60 minutes** (10 au départ), comptées depuis minuit en heure locale
  ou en heure LMST du rover.
- **Alarme** : un tir chaque jour (ou chaque sol) à l'heure choisie, en LMST du rover
  choisi ou en UTC, avec ou sans les passages ci-dessus. Le tir commence sur les
  chiffres et continue sur une roche, 15 secondes en tout (réglable de 1 à 60). Un
  clic sur l'horloge l'arrête et le rover repart. Si l'horloge est cachée, elle
  réapparaît une dizaine de secondes avant. L'application doit être lancée et
  l'ordinateur éveillé.
- **Alarme horaire** : un tir de 3 secondes au début de chaque heure, LMST ou UTC. Si
  l'horloge est cachée, elle réapparaît puis se recache.
- **Son du laser** : un niveau pour les passages (0 au départ, donc muet) et un pour
  chaque alarme. C'est l'enregistrement fait sur Mars par le microphone de SuperCam le
  2 mars 2021. Sous Linux, il faut `pw-play`, `paplay` ou `aplay`, présents sur la
  plupart des bureaux.

Les alarmes sont prioritaires : un passage qui empiéterait sur l'une d'elles n'a pas
lieu, et l'horloge reste vide au moins une seconde avant l'arrivée du rover. De même,
l'alarme du jour remplace l'alarme horaire si elles se gênent.

Dans les champs, les touches + et − changent le nombre d'une unité.

Si l'heure affichée n'est pas celle qui règle le tir, il vise l'heure UTC du
coin (tir réglé sur l'heure locale ou UTC, horloge en LMST) ou une roche (réglé sur
LMST, horloge en heure terrestre).

### Convertir une heure

« Convertir une heure… » (menu de l'icône, clic droit ou touche X) convertit dans
les deux sens entre le sol et l'heure LMST du rover choisi et une date et une
heure sur Terre : modifier un côté calcule l'autre, à la seconde près. L'heure
terrestre est au choix celle de l'ordinateur, du JPL, du LANL, du CNES ou UTC, heure d'été
comprise. Le calcul suit la longitude choisie dans les réglages, comme l'horloge,
et la fenêtre reprend sa couleur de fond.

Au clavier : la fenêtre s'ouvre sur le sol ; Tab et Maj+Tab passent d'un nombre à
l'autre (sol, heures, minutes…) puis aux autres réglages ; + et − augmentent ou
diminuent le nombre choisi, avec retenue (59 min + 1 passe à l'heure suivante).
On peut aussi taper « 12:34:56 » d'une traite ou coller une date ou une heure.

### Lancement à l'ouverture de session

L'option « Lancer à l'ouverture de session » des réglages inscrit l'horloge au
démarrage de la session (clé `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`,
valeur « Mars Clock » sous Windows ; LaunchAgent sous macOS ;
`~/.config/autostart` sous Linux). Elle enregistre le
chemin de l'exécutable en cours : si on déplace le programme, il suffit de le
relancer une fois, l'inscription est mise à jour au démarrage.

### Mises à jour

Dix secondes après le lancement, puis toutes les 24 heures, l'horloge consulte
la dernière publication (*release*) du dépôt GitHub `loll31/mars-clock`. Si une
version plus récente existe, l'entrée « Réglages… » du menu le signale et la
fenêtre des réglages propose d'ouvrir la page de téléchargement. On peut aussi y
lancer la vérification à la demande. Rien n'est
téléchargé ni installé automatiquement, et aucune donnée personnelle n'est
envoyée.

La variable d'environnement `MARS_CLOCK_UPDATE_REPO` (`propriétaire/dépôt`)
permet de tester avec un autre dépôt.

### Provenance des binaires

Les binaires publiés (exe Windows, app macOS et archive Linux) sont **générés par la chaîne de
build de GitHub** (GitHub Actions) à partir du code de ce dépôt : aucun n'est
compilé ailleurs puis déposé. Chacun porte une attestation de provenance signée,
que tout le monde peut vérifier :

```
gh attestation verify <fichier> --repo loll31/mars-clock
```

### Publier une version

1. Changer `version` dans `Cargo.toml` (par exemple `1.1.0`), dater la version dans
   [CHANGELOG.md](CHANGELOG.md) (affiché par « À propos… » → « Changelog… » ; un test
   vérifie que la version y figure), compiler, valider.
   Pour un nouveau nom de version, préparer sa photo (métadonnées et position GPS
   retirées) par `python3 packaging/photo_version.py photo.jpg <Nom>`, puis changer
   le nom et l'auteur de la photo dans `version_name!` (`src/main.rs`).
2. Pousser l'étiquette correspondante : `git tag v1.1.0 && git push origin v1.1.0`.
3. Le workflow GitHub « Compilation » crée la release et y joint l'exe
   Windows. Il compile aussi l'app macOS et l'archive Linux, **sans les publier** :
   elles restent téléchargeables dans les artefacts de l'exécution (onglet *Actions*).
4. Après l'avoir testée sur un Mac, lancer le workflow « Publier la version
   Mac » (onglet *Actions* → *Run workflow*) avec le numéro de l'exécution et
   l'étiquette : il joint à la release le fichier testé, sans le recompiler.

Le workflow « Compilation » peut aussi être lancé à la main pour obtenir les
trois versions sans rien publier. En indiquant l'étiquette d'une release
existante, il recompile son exe Windows et remplace celui en ligne. Ne jamais
joindre à une release un fichier compilé sur un poste de travail.

## Langues

Français, English, Deutsch, Español, Italiano, Русский, chacune avec son petit
drapeau dans le menu ; la ligne « Langue » montre le drapeau de la langue active. Au premier lancement, l'horloge
prend la langue du système (anglais si elle n'est pas dans la liste) ; on la
change par le menu de l'icône (Langue) ou le clic droit sur l'horloge.

Les flèches et Échap agissent quand le widget a le focus (cliquer dessus).
Échap et le double-clic ne sont désactivés que si ni l'icône ni le raccourci
global ne sont disponibles, pour ne jamais perdre la fenêtre.

La langue, le raccourci, la longitude, la couleur du fond, le rover, l'heure affichée, la taille, la position de la fenêtre et l'option
« premier plan » sont mémorisés entre les lancements (fichier
`%APPDATA%\Mars Clock\data\app.ron` sous Windows,
`~/.local/share/mars-clock/app.ron` sous Linux, enregistré toutes les
5 secondes et à la fermeture).

## Compilation

### Windows

```
cargo build --release
```

Binaire : `target/release/mars-clock.exe` (~5 Mo, aucune dépendance).

> Sur cette machine (pas de Visual Studio, git-bash masque `link.exe`), le build
> utilise la toolchain GNU : `cargo +stable-x86_64-pc-windows-gnu build --release`.
> La config `.cargo/config.toml` règle le linker (`rust-lld` auto-contenu) et
> `llvm-dlltool` (copie de `llvm-ar` dans `~/.cargo/bin`) pour le raw-dylib.

### macOS (11 ou plus récent)

Sur un Mac, l'app universelle (Apple Silicon et Intel) s'assemble avec :

```
rustup target add aarch64-apple-darwin x86_64-apple-darwin
cargo build --release --target aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin
packaging/macos/bundle.sh      # dist/Mars Clock.app et son .zip
```

L'app n'est pas signée par un certificat Apple Developer ID : au premier
lancement, macOS la bloque. L'autoriser une fois dans Réglages Système →
Confidentialité et sécurité → « Ouvrir quand même », ou lancer
`xattr -dr com.apple.quarantine "Mars Clock.app"`.

Sur macOS, l'horloge s'installe dans la barre des menus, sans icône dans le
Dock. Le raccourci global par défaut y est ⌃⌥⌘R (Control+Option+Commande+R) : ⌃⌥R est
souvent pris par les gestionnaires de fenêtres comme Magnet. L'envoi de l'horloge
sur un autre écran (Ctrl + flèche) ne fonctionne pas encore sur Mac.

### Linux (PC 64 bits)

`mars-clock` est un seul fichier, à lancer depuis n'importe quel dossier.
`installer.sh`, facultatif, le copie dans `~/.local/bin` et l'ajoute au menu des
applications, sans droits d'administrateur (`installer.sh --retirer` l'enlève).

Il n'est pas entièrement statique : l'affichage passe par le pilote OpenGL de la
machine, qu'un exécutable statique ne peut pas charger. Il demande seulement ce que
fournit un bureau courant : une glibc 2.28 ou plus récente (Debian 10,
Ubuntu 20.04, Fedora 29, RHEL 8…), les bibliothèques X11 (dont `libxkbcommon-x11`) et un
pilote OpenGL. Les distributions sans glibc (Alpine) ne conviennent pas.

- **Wayland** : l'horloge y tourne par XWayland, car Wayland interdit à une fenêtre
  de se placer elle-même. Le raccourci global peut y rester sans effet : associer
  plutôt une touche à la commande `mars-clock --toggle` dans les réglages du bureau.
- **Icône** : GNOME ne l'affiche qu'avec l'extension « AppIndicator » (présente
  dans Ubuntu). Sans elle, le clic droit sur l'horloge donne le même menu.
- Une seule horloge tourne à la fois : relancer l'application réaffiche celle qui
  est cachée.

Compilation (un compilateur C suffit, ni GTK ni OpenSSL) :

```
cargo build --release --target x86_64-unknown-linux-gnu
packaging/linux/archive.sh target/x86_64-unknown-linux-gnu/release/mars-clock
```

L'exécutable demande une glibc au moins aussi récente que celle de la machine qui le
compile : GitHub utilise pour cela une image à glibc 2.28.

## Exactitude

Le calcul suit l'algorithme **Mars24** de la NASA (GISS), d'après
Allison & McEwen (2000) :

```
JD_TT = JD_UTC + 69.184 s          (TT − UTC, valide depuis 2017)
MSD   = (JD_TT − 2451549.5) / 1.0274912517 + 44796.0 − 0.0009626
LMST  = frac(MSD + λ_est/360) × 24 h
sol   = ⌊MSD_local⌋ − ⌊MSD_local à l'atterrissage⌋
```

Paramètres missions :

| Rover | Site | Longitude Est de l'horloge de mission | Atterrissage (UTC, sol 0) |
|---|---|---|---|
| Curiosity | Gale | 137,42° | 2012-08-06 05:17:57 |
| Perseverance | Jezero | 77,43° | 2021-02-18 20:55:34 |

Avec la longitude du site d'atterrissage, un test unitaire (`cargo test`) vérifie
que l'heure est à moins de 1 s des horloges officielles du JPL (noyaux SPICE LMST
des deux missions) : l'écart est de 0,4 s pour Curiosity et de 0,2 s pour
Perseverance fin 2026. La constante TT − UTC devra être mise à jour si une seconde
intercalaire est ajoutée.

## Sources

- Algorithme Mars24 (NASA GISS) : https://www.giss.nasa.gov/tools/mars24/help/algorithm.html
- Allison, M. & M. McEwen (2000), *Planet. Space Sci.* 48, 215–235
- Paramètres d'atterrissage : NASA/JPL (missions MSL et Mars 2020)
- Horloges LMST des missions : noyaux SPICE NAIF `msl_lmst_ops120808_v1.tsc` et `m2020_lmst_ops210303_v1.tsc`
- Positions des rovers : https://mars.nasa.gov/mmgis-maps/ (NASA/JPL)
- Bruit du laser de SuperCam : https://science.nasa.gov/resource/first-acoustic-recording-of-laser-shots-on-mars
  (NASA/JPL-Caltech/LANL/CNES/CNRS/ISAE-Supaero), extrait de deux secondes, amplifié

## Licence

Mars Clock est distribué sous [licence MIT](LICENSE), © 2026 Laurent JR.

Les photos du dossier `versions/` ne sont pas couvertes par cette licence : elles
restent la propriété de leurs auteurs (Chambeyron : © LJR). Le son du dossier
`sounds/` non plus : il vient de la NASA et de ses partenaires (voir Sources).

Les bibliothèques et polices embarquées ont leurs propres licences, toutes
compatibles avec cette distribution. Leurs avis, qui doivent accompagner chaque
copie, sont dans [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt), inclus dans
l'exécutable et consultables par « À propos… » → « Licences… ». Après un changement
de dépendance, régénérer ce fichier (le script s'arrête sur une licence inconnue) :

```
python3 packaging/licences.py
```
