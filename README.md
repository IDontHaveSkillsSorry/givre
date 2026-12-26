# Givre

Une alternative légère à NZXT CAM pour gérer un watercooling Kraken sous Windows : pompe, ventilateurs et écran, sans le reste.

> **Projet indépendant.** Givre n'est ni affilié à NZXT, ni approuvé ou soutenu par NZXT. NZXT, CAM et Kraken sont des marques de leur propriétaire, citées uniquement pour indiquer la compatibilité.

> **À vos risques.** Givre règle le refroidissement de votre processeur. Un mauvais réglage, une panne ou un défaut du logiciel peut provoquer une surchauffe, un arrêt du PC ou des dégâts matériels. Le logiciel est fourni sans aucune garantie et ses auteurs ne sont pas responsables des dommages, dans les limites prévues par la loi (articles 15 à 17 de la [licence](LICENSE)). L'utilisation d'un logiciel tiers peut aussi avoir un effet sur votre garantie : vérifiez ses conditions.

## Ce que fait Givre

- Températures du liquide, du processeur et de la carte graphique, vitesses de la pompe et des ventilateurs.
- Courbes séparées pour la pompe et les ventilateurs, selon la température du liquide.
- Éditeur d'écran libre : températures, vitesses, heure, texte et jauges, où vous voulez, à la taille et dans la couleur que vous voulez.
- Reprise des réglages de NZXT CAM au premier lancement. Ses fichiers sont lus, jamais modifiés.
- Aucun compte, aucune publicité, aucune connexion à Internet.

Givre ne reprend pas : les GIF et images sur l'écran, l'éclairage RGB, l'overlay en jeu, les courbes qui suivent le processeur ou la carte graphique, et les autres appareils NZXT.

## Sécurités

- Pompe jamais sous 60 %, ventilateurs jamais sous 30 %.
- Une courbe ne peut pas ralentir quand le liquide chauffe.
- Tout passe à fond à partir de 59 °C de liquide.
- Les courbes sont enregistrées dans le Kraken : il les applique seul, même si Givre ou Windows s'arrête.
- Alerte et vitesse maximale si la pompe semble arrêtée ou si la température devient illisible.
- La vitesse réelle est comparée à la vitesse demandée ; la courbe est renvoyée si elle n'est pas appliquée.
- Givre ne commande rien tant que l'avertissement n'est pas accepté, ni pendant que NZXT CAM est ouvert.

## Matériel

| Modèle | Pompe et ventilateurs | Écran |
|---|---|---|
| Kraken 2023 (`1E71:300E`), micrologiciel 2.x | Essayé en vrai | Essayé en vrai |
| Kraken Elite 2023, Elite 2024, Plus 2024 | Même protocole, non essayé | Affichage d'origine |

Température du processeur : Ryzen seulement, avec [PawnIO](https://pawnio.eu/) et les droits administrateur. Température graphique : cartes NVIDIA.

## Utilisation

1. Quittez NZXT CAM depuis l'icône près de l'horloge. Les deux logiciels ne peuvent pas piloter le Kraken ensemble.
2. Lancez `Givre.exe`, lisez l'avertissement et acceptez-le.
3. Gardez NZXT CAM installé tant que vous n'avez pas vérifié que tout fonctionne chez vous. Il reste nécessaire pour mettre à jour le micrologiciel.

« Lancer avec Windows » copie Givre dans `Program Files\Givre` et crée une tâche planifiée nommée `Givre`.

## Compiler

Il faut Rust et WebView2, déjà présent sous Windows 11.

```powershell
cargo test
cargo build --release
```

Le module `src/AMDFamily17.bin` vient de [PawnIO.Modules 0.2.12](https://github.com/namazso/PawnIO.Modules/releases/tag/0.2.12). Sans ce fichier, Givre se compile aussi, mais ne lit pas la température du processeur.

## Licence

[GPL-3.0-or-later](LICENSE). Aucun code, image ou logo de NZXT CAM n'est utilisé. Voir [TIERS.md](TIERS.md) pour les projets dont Givre dépend.
