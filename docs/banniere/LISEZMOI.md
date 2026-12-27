Images originales du projet, faites avec Blender : aucun modèle 3D ni logo de marque. Toutes sortent de la même scène.

    python ecran.py ecran.png
    blender -b --factory-startup -P scene.py -- tete banniere3d.png 2560 800 200
    blender -b --factory-startup -P scene.py -- tete partage3d.png 2560 1280 200
    blender -b --factory-startup -P scene.py -- fenetre fenetre.png 2560 1760 200
    blender -b --factory-startup -P scene.py -- icone icone.png 1024 1024 200
    blender -b --factory-startup -P scene.py -- app tete.png 1000 1000 160
    python poser.py ecran.png banniere3d.png
    python poser.py ecran.png partage3d.png
    python monter.py fenetre fenetre.png capture.png ../ecran.jpg
    python monter.py icone icone.png

`banniere.html` ajoute le texte. `monter.py icone` se lance depuis la racine du projet.

`tete.png`, réduite à 760 pixels et convertie en WebP, est `ui/tete.webp` : la tête affichée dans l'app.
