![Givre : pompe, ventilateurs et écran de votre watercooling Kraken](docs/banniere.jpg)

# Givre

Une alternative légère à NZXT CAM pour gérer un watercooling Kraken sous Windows : pompe, ventilateurs et écran, sans le reste.

**[Télécharger Givre.exe](https://github.com/IDontHaveSkillsSorry/givre/releases/latest)** : un seul fichier, rien à installer.

| Mesuré sur le même PC | RAM |
|---|---|
| NZXT CAM | 398 Mo |
| Givre, fenêtre fermée | 22 Mo |

> **Projet indépendant.** Givre n'est ni affilié à NZXT, ni approuvé ou soutenu par NZXT. NZXT, CAM et Kraken sont des marques de leur propriétaire, citées uniquement pour indiquer la compatibilité.

> **À vos risques.** Givre règle le refroidissement de votre processeur. Un mauvais réglage, une panne ou un défaut du logiciel peut provoquer une surchauffe, un arrêt du PC ou des dégâts matériels. Le logiciel est fourni sans aucune garantie et ses auteurs ne sont pas responsables des dommages, dans les limites prévues par la loi (articles 15 à 17 de la [licence](LICENSE)). L'utilisation d'un logiciel tiers peut aussi avoir un effet sur votre garantie : vérifiez ses conditions.

## Ce que fait Givre

![Courbes de vitesse et températures](docs/refroidissement.jpg)

![Éditeur d'écran](docs/ecran.jpg)

Les températures du processeur et de la carte graphique sur les images sont des exemples.

- Températures du liquide, du processeur et de la carte graphique, vitesses de la pompe et des ventilateurs.
- Courbes séparées pour la pompe et les ventilateurs, selon la température du liquide.
- Éditeur d'écran libre : températures, vitesses, heure, texte et jauges, où vous voulez, à la taille et dans la couleur que vous voulez.
- Tracé des deux dernières minutes pour chaque température et chaque vitesse, tant que la fenêtre est ouverte.
- Reprise des réglages de NZXT CAM au premier lancement. Ses fichiers sont lus, jamais modifiés.
- Aucun compte, aucune publicité, aucune connexion à Internet.

Givre ne reprend pas : les GIF et images sur l'écran, l'éclairage RGB, l'overlay en jeu, les courbes qui suivent le processeur ou la carte graphique, et les appareils NZXT autres que les watercoolings.

## Sécurités

- Pompe jamais sous 60 %, ventilateurs jamais sous 30 %.
- Une courbe ne peut pas ralentir quand le liquide chauffe.
- Tout passe à fond à partir de 59 °C de liquide.
- Les courbes sont enregistrées dans le Kraken : il les applique seul, même si Givre ou Windows s'arrête.
- Alerte et vitesse maximale si la pompe semble arrêtée ou si la température devient illisible.
- La vitesse réelle est comparée à la vitesse demandée, sur les modèles qui l'indiquent ; la courbe est renvoyée si elle n'est pas appliquée.
- Givre ne commande rien tant que l'avertissement n'est pas accepté, ni pendant que NZXT CAM est ouvert.

## Matériel

| Modèle | Pompe | Ventilateurs | Écran | Essai |
|---|---|---|---|---|
| Kraken 2023 (micrologiciel 2.x) | Oui | Oui | Éditeur libre | **Sur un vrai appareil** |
| Kraken 2023 (micrologiciel 1.x) | Oui | Oui | Affichage d'origine | Simulé |
| Kraken Elite 2023, Elite 2024, Plus 2024 | Oui | Oui | Affichage d'origine | Simulé |
| Kraken Z53, Z63, Z73 | Oui | Oui | Affichage d'origine | Simulé |
| Kraken X53, X63, X73 | Oui | Par la carte mère | Sans écran | Simulé |
| Kraken X42, X52, X62, X72 (micrologiciel 3 ou plus) | Oui | Oui | Sans écran | Simulé |
| Kraken M22 | Non : l'appareil ne le permet pas | Non | Sans écran | |
| Kraken X31, X41, X61, X40, X60 | Non pris en charge | Non pris en charge | Sans écran | |

**Simulé** veut dire que les commandes suivent le protocole de liquidctl et sont vérifiées sur un faux appareil, mais que personne n'a encore confirmé le résultat sur le vrai. Au premier essai, surveillez les vitesses et les températures. [Dites-nous si ça marche](https://github.com/IDontHaveSkillsSorry/givre/issues) : votre modèle passera dans la première catégorie.

- **Affichage d'origine :** température du liquide, avec luminosité et orientation réglables. Ces modèles enregistrent chaque image dans leur mémoire. Givre ne les redessine donc pas en continu, pour ne pas risquer de l'user.
- **X42 à X72 :** ils n'indiquent pas la vitesse appliquée en pourcentage. Givre ne peut donc pas vérifier que la courbe est suivie, seulement les tours par minute.
- **Modèle inconnu :** Givre n'envoie aucune commande et affiche son code, à signaler.

Température du processeur : Ryzen seulement, avec [PawnIO](https://pawnio.eu/) et les droits administrateur. Température graphique : cartes NVIDIA.

## Utilisation

1. Quittez NZXT CAM depuis l'icône près de l'horloge. Les deux logiciels ne peuvent pas piloter le Kraken ensemble.
2. Lancez `Givre.exe`, lisez l'avertissement et acceptez-le. Le fichier n'est pas signé : Windows peut afficher un message au premier lancement.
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
