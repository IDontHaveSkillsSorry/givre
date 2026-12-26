# monter.py fenetre rendu.png capture.png sortie.jpg   : capture de l'app dans son cadre de givre
# monter.py icone rendu.png                             : icones de l'app
import sys
from PIL import Image, ImageChops, ImageDraw
ICE, HOT, TRACK, BG = (120, 214, 235), (255, 176, 92), (76, 78, 74), (6, 16, 22)
def bars(d, x, y, w, t, gap):
    for k, (c, v) in enumerate(((ICE, .55), (HOT, .42))):
        z = y + (k * 2 - 1) * (gap + t) / 2
        d.rounded_rectangle([x - w / 2, z - t / 2, x + w / 2, z + t / 2], t / 2, fill=TRACK); d.rounded_rectangle([x - w / 2, z - t / 2, x - w / 2 + w * v, z + t / 2], t / 2, fill=c)
if sys.argv[1] == "fenetre":
    r = Image.open(sys.argv[2]).convert("RGB"); c = Image.open(sys.argv[3]).convert("RGB"); box = (200, 160, 2360, 1600)
    m = Image.new("L", (4320, 2880)); ImageDraw.Draw(m).rounded_rectangle([0, 0, 4319, 2879], 56, fill=255); m = m.resize(c.size, Image.LANCZOS)
    r.paste(ImageChops.lighter(r.crop(box), c), box, m); r.save(sys.argv[4], quality=94, subsampling=0, optimize=True)
else:
    h = Image.open(sys.argv[2]).convert("RGBA"); N = 1024; im = Image.new("RGBA", (N, N)); d = ImageDraw.Draw(im)
    d.rounded_rectangle([12, 12, N - 12, N - 12], 226, fill=BG); h = h.resize((960, 960), Image.LANCZOS); im.alpha_composite(h, (32, 32))
    bars(d, 512, 512 + 960 * .06 / 2.62, 470, 86, 40)
    s = Image.new("RGBA", (N, N)); d = ImageDraw.Draw(s) # petites tailles : meme dessin, simplifie
    d.rounded_rectangle([0, 0, N, N], 210, fill=BG); d.ellipse([90, 90, 934, 934], outline=(205, 236, 245), width=92); bars(d, 512, 512, 500, 124, 50)
    im.resize((256, 256), Image.LANCZOS).save("icons/icon.png")
    a = [(im if k > 48 else s).resize((k, k), Image.LANCZOS) for k in (256, 64, 48, 32, 24, 16)]; a[0].save("icons/icon.ico", sizes=[x.size for x in a], append_images=a[1:])
