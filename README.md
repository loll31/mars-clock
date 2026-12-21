# Mars Clock 🔴

Widget de bureau affichant l'heure **LMST** (Local Mean Solar Time — heure solaire
moyenne locale) des rovers martiens **Curiosity** (cratère Gale) et **Perseverance**
(cratère Jezero), avec le numéro de **sol** de la mission, le MTC (Coordinated Mars
Time) et l'heure UTC terrestre.

Fenêtre sans bordure, coins arrondis, toujours au premier plan, déplaçable à la
souris. Écrit en Rust avec [egui/eframe](https://github.com/emilk/egui) —
fonctionne sous **Windows 10/11** et **macOS** (Tahoe et suivants, Intel ou
Apple Silicon).

## Utilisation

| Action | Effet |
|---|---|
| Glisser la fenêtre | Déplacer le widget |
| Clic droit | Menu : choix du rover, premier plan on/off, quitter |

Le rover choisi, l'option « premier plan » et la position de la fenêtre sont
mémorisés entre les lancements.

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

### macOS (Tahoe ou plus récent)

```
cargo build --release          # binaire simple : target/release/mars-clock
# ou pour générer une app « Mars Clock.app » :
cargo install cargo-bundle
cargo bundle --release
```

Pour un lancement automatique à l'ouverture de session : Réglages Système →
Général → Ouverture → ajouter l'app.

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
