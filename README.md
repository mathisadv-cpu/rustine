<div align="center">

<img src="docs/icon.png" width="128" alt="Icône de Rustine">

# Rustine

**Remplace les apps de Windows par des apps écrites en Rust, toutes d'un coup ou une par une.**

[![Build](https://github.com/mathisadv-cpu/rustine/actions/workflows/build.yml/badge.svg)](https://github.com/mathisadv-cpu/rustine/actions/workflows/build.yml)
[![Licence MIT](https://img.shields.io/badge/licence-MIT-b23a22)](LICENSE)

[Télécharger l'installateur](https://github.com/mathisadv-cpu/rustine/releases/latest/download/Rustine-Setup.exe) · [Site](https://mathisadv-cpu.github.io/rustine/)

<img src="docs/rustine.png" width="80%" alt="Fenêtre de Rustine">

</div>

Sur un nouveau PC, lancez `Rustine-Setup.exe` : Rustine s'ouvre, mais n'installe et ne désinstalle rien d'elle-même. Cliquez sur « Tout remplacer », ou sur « Remplacer » en face d'une seule app. Windows demande une autorisation, pour Argus. L'installateur n'est pas signé, SmartScreen peut donc afficher un avertissement.

## Ce qui est remplacé

| App Windows | App Rust | Ce que Rustine branche | App Windows désinstallée |
| --- | --- | --- | :---: |
| Calculatrice | [RustCalc](https://github.com/mathisadv-cpu/rustcalc) | Touche Calculatrice, `calc`, `ms-calculator:` | oui |
| Outil Capture d'écran | [RustSnap](https://github.com/mathisadv-cpu/RustSnap) | `ms-screenclip:` (RustSnap prend Impr écran et Win+Maj+S) | oui |
| Bloc-notes | [RustNote](https://github.com/mathisadv-cpu/rustnote) | Fichiers `.txt`, « Nouveau > Document texte » | oui, sauf s'il garde des onglets |
| Explorateur de fichiers | [rustyfiles](https://github.com/gelenmedya/rustyfiles) | Dossiers, Win+E, Ce PC, Corbeille | non |
| Gestionnaire des tâches | [Argus](https://github.com/Ray-lea/Argus) | À activer dans Argus | non |
| Photos et Lecteur multimédia | [Rustalgia](https://github.com/mathisadv-cpu/rustalgia) | Photos et vidéos | oui |
| Météo et Widgets | [Rustral](https://github.com/mathisadv-cpu/rustral) | Barre des tâches, démarrage avec Windows | oui |
| Horloge | [RustAlarme](https://github.com/mathisadv-cpu/rustalarme) | `ms-clock:`, démarrage avec Windows | oui |
| Recherche Windows | [RustFind](https://github.com/mathisadv-cpu/rustfind) | Rien : RustFind a son propre raccourci, Alt+Espace | non |
| Microsoft Edge | [Rustique](https://github.com/mathisadv-cpu/rustique) | Inscription comme navigateur | non |

En plus, sans rien remplacer : [Multi App](https://github.com/mathisadv-cpu/multi-app), [Rust TikTok](https://github.com/mathisadv-cpu/rust-tiktok), [AniRust](https://github.com/mathisadv-cpu/anirust), [Rustoff](https://github.com/mathisadv-cpu/rustoff), [Rustavox](https://github.com/mathisadv-cpu/rustavox), [Rusty Assistant](https://github.com/mathisadv-cpu/rusty-assistant), [Diapason](https://github.com/mathisadv-cpu/diapason), [Filon](https://github.com/mathisadv-cpu/filon) et [Trouvaille](https://github.com/mathisadv-cpu/Trouvaille).

## Limites

- Textes : Rustine déclare RustNote, désinstalle le Bloc-notes, et Windows passe tout seul à RustNote.
- Photos et vidéos : Rustine fait de même avec Rustalgia. Windows pose une question par format dès qu'une autre app sait l'ouvrir ; Rustine écarte donc ces autres types avec la valeur documentée `NoOpenWith`, que « Rétablir » enlève. Les apps restent installées et disponibles dans « Ouvrir avec ». Deux exceptions : Paint et Clipchamp, que Rustine propose de retirer, et les formats qu'un navigateur ouvre aussi, comme `.webp`.
- Une app que vous avez choisie vous-même, comme VLC, garde ses fichiers.
- Navigateur et Gestionnaire des tâches : Windows et Argus exigent un clic de l'utilisateur. « Terminer » ouvre la bonne page.
- Le Lecteur multimédia de Windows est désinstallé avec Photos pour que les vidéos passent à Rustalgia. Il lisait aussi la musique, ce que Rustalgia ne fait pas : prévoyez une autre app, comme VLC.
- « Rétablir » remet l'app Windows depuis la copie gardée par le système. Si elle n'y est plus, Rustine ouvre sa page dans le Microsoft Store. L'app Rust reste installée.
- Désinstaller Rustine ne rétablit rien : utilisez « Rétablir » avant.
- Horloge : les alarmes de Windows ne sont pas reprises, recréez-les dans RustAlarme avant de la remplacer.
- Recherche : celle du menu Démarrer reste là. Rustine ne touche pas à l'indexation de Windows ; l'arrêter est une option de RustFind, jamais cochée d'office.

## Ligne de commande

```
rustine --liste
rustine --remplacer tout
rustine --remplacer rustcalc,rustnote --garder
rustine --retablir rustcalc
```

`--garder` conserve les apps Windows. `--sans-paint` retire aussi Paint et Clipchamp.

## Ajouter une app

Une entrée dans [`src/catalog.rs`](src/catalog.rs), son icône dans `assets/apps` et une ligne dans la liste `icons` de [`ui/app.slint`](ui/app.slint).

## Compiler

Rust et Inno Setup 6, puis `installer\build.ps1` : l'installateur arrive dans `dist`. Un tag `vX.Y.Z` publie une version, après un essai réel sur un Windows jetable ([`installer/essai.ps1`](installer/essai.ps1)).

## Licence

[MIT](LICENSE). Composants tiers : [THIRD-PARTY.md](THIRD-PARTY.md). Interface réalisée avec [Slint](https://slint.dev).
