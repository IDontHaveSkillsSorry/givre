# Dessine l'affichage par defaut de Givre en haute definition, pour la scene 3D.
import sys
from PIL import Image, ImageDraw, ImageFont
K = 6; im = Image.new("RGB", (240 * K, 240 * K), (0, 0, 0)); d = ImageDraw.Draw(im)
def text(t, x, y, size, col, ref="8"):
    f = ImageFont.truetype("C:/Windows/Fonts/bahnschrift.ttf", int(size * K * .98)); a = d.textbbox((0, 0), ref, font=f)
    d.text((x * K, y * K - (a[1] + a[3]) / 2), t, font=f, fill=col, anchor="ma")
for v, name, col, y, bar, ly, dy in ((47, "CPU", (120, 214, 235), 48, 109, 86, 24), (38, "GPU", (255, 176, 92), 192, 131, 154, 168)):
    text(str(v), 141, y, 128, (255, 255, 255)); text(name, 32, ly, 31, (255, 255, 255), "C"); text("°", 226, dy, 60, (255, 255, 255))
    for w, c in ((238, (76, 78, 74)), (16 + 222 * (v - 30) / 65, col)): d.rounded_rectangle([K, (bar - 8) * K, (1 + w) * K, (bar + 8) * K], 8 * K, fill=c)
im.save(sys.argv[1])
