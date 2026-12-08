<img src="docs/images/icon.png" width="96" alt="">

# ClearBar

**Rend invisible le fond de la barre des tâches de Windows 11. Rien d'autre.**

Les icônes et l'heure restent, la barre derrière disparaît. ClearBar tient en deux petits fichiers (environ 24 Ko en tout), qui utilisent 1 Mo de mémoire et aucun processeur au repos. Il n'a ni réglages, ni icône de notification, ni dépendances, et ne fait aucune connexion réseau.

[English version](README.md)

> **État :** jeune projet (0.x). Testé sur un seul PC : Windows 11 26H2, 64 bits, un écran.

## Pourquoi pas TranslucentTB ?

[TranslucentTB](https://github.com/TranslucentTB/TranslucentTB) fait bien plus : flou, acrylique, couleurs, apparences différentes selon les fenêtres ou le menu Démarrer. Si tu n'utilises que son mode *Clear*, ClearBar donne le même résultat pour moins :

| | TranslucentTB 2026.4 | ClearBar 0.1.0 |
|---|---|---|
| Taille sur le disque | 3,6 Mo | 24 Ko |
| Mémoire privée | 66 Mo | 1 Mo |
| CPU au repos | environ 1 % d'un cœur | 0 |
| Threads | 25 | 1 |

Mesures faites sur un même PC : ce sont des ordres de grandeur.

## Installation

1. Quitte TranslucentTB ou tout outil du même genre.
2. Télécharge le zip de la [dernière version](../../releases/latest) et extrais-le dans un dossier à toi, par exemple `%LOCALAPPDATA%\Programs\ClearBar\`. Garde les deux fichiers ensemble.
3. Dans ce dossier, lance :

```powershell
.\clearbar.exe --install
```

| Commande | Effet |
|---|---|
| `clearbar` | Démarre ClearBar |
| `clearbar --install` | Le démarre, maintenant et avec Windows |
| `clearbar --quit` | L'arrête et rend la barre normale |
| `clearbar --uninstall` | Pareil, et il ne démarre plus avec Windows |

Pour le retirer complètement, lance `clearbar --uninstall`, puis supprime le dossier. L'Explorateur garde la DLL ouverte : si Windows refuse de la supprimer, ferme d'abord ta session et rouvre-la.

> **Windows SmartScreen.** Le programme n'est pas signé : au premier lancement, Windows peut afficher *Windows a protégé votre ordinateur*. Clique sur *Informations complémentaires* → *Exécuter quand même*. Chaque version indique l'empreinte SHA-256 du zip pour le vérifier (`Get-FileHash`).

## Limites

- La barre appartient à l'Explorateur : ClearBar doit y charger une petite DLL. Elle fait son travail en une fraction de seconde, puis se déconnecte (voir [docs/architecture.md](docs/architecture.md), en anglais).
- Une mise à jour de Windows qui refait la barre peut supprimer l'effet, le temps d'adapter ClearBar.

## Compiler

Prérequis : Windows 11 et la [chaîne d'outils Rust](https://rustup.rs) (MSVC). **Aucune bibliothèque tierce.**

```powershell
cargo build --release
# -> target\release\clearbar.exe et target\release\clearbar_tap.dll
```

Si l'éditeur de liens affiche `LNK1104`, le chemin du dossier est trop long : définis `CARGO_TARGET_DIR` vers un dossier plus court.

## Licence

[GPL-3.0 ou ultérieure](LICENSE). Copyright © 2026 les contributeurs de ClearBar. ClearBar est indépendant de Microsoft et de TranslucentTB, et ne contient aucun code de TranslucentTB.
