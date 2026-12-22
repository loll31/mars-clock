# Mars Clock 🔴

Widget de bureau affichant l'heure **LMST** (Local Mean Solar Time — heure solaire
moyenne locale) des rovers martiens **Curiosity** (cratère Gale) et **Perseverance**
(cratère Jezero), avec le numéro de **sol** de la mission, le MTC (Coordinated Mars
Time) et l'heure UTC terrestre.

Fenêtre sans bordure, coins arrondis, toujours au premier plan, déplaçable à la
souris. Pas de bouton dans la barre des tâches : l'application vit dans la zone
de notification (icône de planète orange, à côté de l'horloge Windows). Écrit en Rust avec [egui/eframe](https://github.com/emilk/egui) —
fonctionne sous **Windows 10/11** et **macOS** (Tahoe et suivants, Intel ou
Apple Silicon).

## Utilisation

| Action | Effet |
|---|---|
| Glisser (bouton gauche) | Déplacer le widget |
| Clic droit | Même menu que l'icône de notification (voir ci-dessous) |
| Page préc. / Page suiv. | Heure affichée : rover, JPL, LANL, Toulouse |
| C / P | Curiosity / Perseverance |
| J / L / T | JPL (Pasadena) / LANL (Los Alamos) / CNES (Toulouse) |
| U | Temps universel (UTC) |
| ← ↑ → ↓ | Déplacer la fenêtre, sans sortir de l'écran (Maj : pas de 1 px) |
| Ctrl + flèche | Envoyer la fenêtre sur l'écran voisin dans cette direction |
| + / − | Agrandir / réduire le texte et la fenêtre (60 % à 300 %) |
| Échap | Cacher la fenêtre |
| Ctrl+Alt+R | Réafficher la fenêtre (raccourci global, fonctionne fenêtre cachée) |

Icône de la zone de notification :

| Action | Effet |
|---|---|
| Clic gauche | Afficher / cacher l'horloge |
| Clic droit | Menu : choix du rover, heures sur Terre, langue, afficher / cacher, toujours au premier plan, lancer à l'ouverture de session, Aide (touches et méthode de calcul), À propos, rechercher une mise à jour, Quitter |

Le menu de l'icône affiche l'heure locale des centres de la mission, avec leur
décalage UTC (heure d'été comprise) : **JPL** (Pasadena), **LANL** (Los Alamos)
et **CNES** (Toulouse) ; un clic sur l'une l'affiche dans l'horloge. Il donne
aussi le jour de l'année et le numéro de semaine ISO.

### Lancement à l'ouverture de session

L'option « Lancer à l'ouverture de session » du menu inscrit l'horloge au
démarrage de la session (clé `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`,
valeur « Mars Clock » sous Windows ; LaunchAgent sous macOS). Elle enregistre le
chemin de l'exécutable en cours : si on déplace le programme, il suffit de le
relancer une fois, l'inscription est mise à jour au démarrage.

### Mises à jour

Dix secondes après le lancement, puis toutes les 24 heures, l'horloge consulte
la dernière publication (*release*) du dépôt GitHub `loll31/mars-clock`. Si une
version plus récente existe, l'entrée du menu devient « Nouvelle version X
disponible… » ; un clic propose d'ouvrir la page de téléchargement. L'entrée
« Rechercher une mise à jour… » lance la vérification à la demande. Rien n'est
téléchargé ni installé automatiquement, et aucune donnée personnelle n'est
envoyée.

La variable d'environnement `MARS_CLOCK_UPDATE_REPO` (`propriétaire/dépôt`)
permet de tester avec un autre dépôt.

### Publier une version

1. Changer `version` dans `Cargo.toml` (par exemple `1.1.0`), compiler, valider.
2. Pousser l'étiquette correspondante : `git tag v1.1.0 && git push origin v1.1.0`.
3. Le workflow GitHub « Compilation » crée la release et y joint l'exe
   Windows. Il compile aussi l'app macOS, **sans la publier** : elle reste
   téléchargeable dans les artefacts de l'exécution (onglet *Actions*).
4. Après l'avoir testée sur un Mac, lancer le workflow « Publier la version
   Mac » (onglet *Actions* → *Run workflow*) avec le numéro de l'exécution et
   l'étiquette : il joint à la release le fichier testé, sans le recompiler.

Le workflow « Compilation » peut aussi être lancé à la main pour obtenir les
deux versions sans rien publier. Chaque fichier produit porte une attestation
de provenance GitHub, vérifiable avec
`gh attestation verify <fichier> --repo loll31/mars-clock`.

## Langues

Français, English, Deutsch, Español, Italiano, Русский, chacune avec son petit
drapeau dans le menu ; la ligne « Langue » montre le drapeau de la langue active. Au premier lancement, l'horloge
prend la langue du système (anglais si elle n'est pas dans la liste) ; on la
change par le menu de l'icône (Langue) ou le clic droit sur l'horloge.

Les flèches et Échap agissent quand le widget a le focus (cliquer dessus).
Échap n'est désactivé que si ni l'icône ni Ctrl+Alt+R ne sont disponibles,
pour ne jamais perdre la fenêtre.

La langue, le rover, l'heure affichée, la taille, la position de la fenêtre et l'option
« premier plan » sont mémorisés entre les lancements (fichier
`%APPDATA%\Mars Clock\data\app.ron` sous Windows, enregistré toutes les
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
Dock. Ne fonctionnent pour l'instant que sous Windows : afficher / cacher la
fenêtre (et Ctrl+Alt+R), le déplacement au clavier et le menu par clic droit
sur l'horloge.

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

| Rover | Site | Longitude Est | Atterrissage (UTC, sol 0) |
|---|---|---|---|
| Curiosity | Gale | 137,4417° | 2012-08-06 05:17:57 |
| Perseverance | Jezero | 77,45088° | 2021-02-18 20:55:34 |

Vérifié par tests unitaires (`cargo test`) contre des références croisées du
21 déc 2026 (sol/LMST/MTC exacts à la seconde) et contre les heures LMST
d'atterrissage documentées (~15:03 pour MSL, ~16:05 pour M2020). Précision :
meilleure que ±1 s tant qu'aucune nouvelle seconde intercalaire n'est introduite.

## Sources

- Algorithme Mars24 (NASA GISS) : https://www.giss.nasa.gov/tools/mars24/help/algorithm.html
- Allison, M. & M. McEwen (2000), *Planet. Space Sci.* 48, 215–235
- Paramètres d'atterrissage : NASA/JPL (missions MSL et Mars 2020)
