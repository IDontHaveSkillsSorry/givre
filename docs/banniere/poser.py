# Pose l'affichage sur l'ecran de la tete rendue : poser.py ecran.png rendu.png
import json, sys
import numpy as np
from PIL import Image
e = Image.open(sys.argv[1]).convert("RGBA"); r = Image.open(sys.argv[2]).convert("RGB"); K = 3; W, H = r.size; n = e.width
A, B = [], []
for (x, y), (u, v) in zip(json.load(open(sys.argv[2] + ".json")), ((0, 0), (n, 0), (n, n), (0, n))):
    x *= K; y *= K; A += [[x, y, 1, 0, 0, 0, -u * x, -u * y], [0, 0, 0, x, y, 1, -v * x, -v * y]]; B += [u, v]
w = e.transform((W * K, H * K), Image.PERSPECTIVE, np.linalg.solve(np.array(A), np.array(B)), Image.BICUBIC).resize((W, H), Image.LANCZOS)
r.paste(w, (0, 0), w); r.save(sys.argv[2])
