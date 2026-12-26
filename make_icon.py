# Icone : ecran rond et goutte. Dessin original.
from PIL import Image, ImageDraw
K=4; N=256*K; im=Image.new('RGBA',(N,N)); d=ImageDraw.Draw(im); s=lambda *v:[x*K for x in v]
d.rounded_rectangle(s(4,4,252,252),56*K,fill=(18,24,27,255))
d.arc(s(38,38,218,218),130,410,fill=(52,66,71,255),width=18*K)
d.arc(s(38,38,218,218),130,300,fill=(143,224,240,255),width=18*K)
d.ellipse(s(94,104,162,172),fill=(236,246,248,255)); d.polygon(s(128,66,99,122,157,122),fill=(236,246,248,255))
im=im.resize((256,256),Image.LANCZOS); im.save('icons/icon.png'); im.save('icons/icon.ico',sizes=[(256,256),(64,64),(48,48),(32,32),(16,16)])
