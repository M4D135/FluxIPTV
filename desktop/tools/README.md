# Optimisation guidée par profil

Sur Linux x64, la CI entraîne le décodeur HEVC sur deux mires animées produites avec FFmpeg et libx265. Le programme `train-hevc.rs` décode 100 images en 1080p et 75 en 4K. Les films de comparaison restent hors de l’apprentissage. Le profil LLVM est produit sur le même poste que le binaire, puis appliqué au seul décodeur HEVC pour la compilation et les tests. Les compteurs et les vidéos temporaires restent sur le poste de CI. Le paquet conserve la cible x64 générique.

Une compilation locale ordinaire n’utilise aucun profil. Pour reproduire la compilation Linux de diffusion, suivre les étapes du [workflow de bureau](../../.github/workflows/sillage-bureau.yml), y compris l’installation de `llvm-tools-preview` et le chargement des variables écrites dans `GITHUB_ENV`.

## Profils locaux facultatifs

La compilation ordinaire et les tests GitHub n’utilisent aucune donnée privée. Le script optionnel fonctionne sur un hôte macOS ou Linux avec Python 3, Rust et l’éditeur de liens de la cible. Il compile Dock avec un profil LLVM préparé localement, issu d’autres passages que les extraits de mesure. Conserver les données de profilage hors du dépôt.

| Cible | Décodeurs profilés | Processeur |
| --- | --- | --- |
| x86_64-pc-windows-gnu | AVC et HEVC | x64 générique |
| x86_64-unknown-linux-gnu | HEVC | x86-64-v3 uniquement |

À la racine du dépôt, lancer par exemple

```sh
python3 -B desktop/tools/test_sillage_pgo.py
desktop/tools/sillage-pgo.py x86_64-pc-windows-gnu "$PROFIL_WINDOWS"
```

Le profil doit correspondre aux versions des décodeurs et du compilateur, à la cible et aux options du processeur. L’apprentissage utilise une unité de génération de code, le niveau 3, la représentation des symboles v0 et les identifiants de compilation `sillage-profil-rust_h264-lib` et `sillage-profil-rust_h265-lib`. Fusionner les compteurs avec `llvm-profdata merge`. Le script réserve ses options Rust à cette construction et distingue le contenu du profil dans le cache Cargo. Une compilation ordinaire reprend les options habituelles.

Écarter la version si LLVM signale des empreintes de fonction différentes ou des compteurs manquants. Vérifier les dates, les images et les pistes avant de comparer les quatre films. Le profil de compilation ne modifie ni les seuils de mesure ni le choix du moteur.
