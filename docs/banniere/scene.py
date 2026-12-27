# Scene 3D de la banniere : tete de watercooling generique prise par le givre. Aucun modele ni logo de marque.
# blender -b -P scene.py -- tete|fenetre|icone sortie.png largeur hauteur echantillons
import bpy, json, math, random, sys
from mathutils import Vector, Matrix
mode, out, W, H, N = sys.argv[sys.argv.index("--") + 1:]; W, H, N = int(W), int(H), int(N)
app = mode == "app"; mode = "icone" if app else mode # app : vue de l'icone, vitre plus degagee et givre mieux eclaire
random.seed(7); rnd = random.random
bpy.ops.wm.read_factory_settings(use_empty=True); sc = bpy.context.scene
def mat(name, **k):
    m = bpy.data.materials.new(name); m.use_nodes = True; b = next(n for n in m.node_tree.nodes if n.type == "BSDF_PRINCIPLED")
    for a, v in k.items(): b.inputs[a.replace("_", " ")].default_value = v
    return m, m.node_tree, b
def mesh(name, v, f, m, smooth=False):
    d = bpy.data.meshes.new(name); d.from_pydata(v, [], f); d.materials.append(m); d.update()
    o = bpy.data.objects.new(name, d); sc.collection.objects.link(o)
    if smooth: d.shade_smooth()
    return o
def lathe(name, prof, m, seg=256):
    v = [(r * math.cos(2 * math.pi * i / seg), r * math.sin(2 * math.pi * i / seg), z) for r, z in prof for i in range(seg)]
    f = [(a * seg + i, a * seg + (i + 1) % seg, (a + 1) * seg + (i + 1) % seg, (a + 1) * seg + i) for a in range(len(prof) - 1) for i in range(seg)]
    return mesh(name, v, f, m, True)
metal = mat("metal", Base_Color=(.20, .22, .24, 1), Metallic=1, Roughness=.24)[0]
black = mat("noir", Base_Color=(.012, .014, .017, 1), Roughness=.38)[0]
glass = mat("vitre", Base_Color=(.002, .003, .004, 1), Roughness=.06, Coat_Weight=.6, Coat_Roughness=.02)[0]
ice = mat("glace", Base_Color=(.62, .88, 1, 1), Roughness=.03, IOR=1.31, Transmission_Weight=.85)[0]
rime = mat("givre", Base_Color=(.84, .94, 1, 1), Roughness=.5, Subsurface_Weight=.4)[0]
# corps, couronne, vitre
if mode != "fenetre":
    lathe("corps", [(1.0, -1.1), (1.0, -.16), (.992, -.15)], black)
    lathe("couronne", [(.992, -.15), (1.03, -.145), (1.036, -.135), (1.036, -.05), (1.030, -.028), (1.012, -.008), (.985, 0), (.945, -.002), (.925, -.010), (.915, -.028), (.913, -.05)], metal)
    lathe("vitre", [(.914, -.04), (.0001, -.04)], glass)
em = bpy.data.materials.new("ecran"); em.use_nodes = True; t = em.node_tree; t.nodes.clear()
e = t.nodes.new("ShaderNodeEmission"); e.inputs[1].default_value = 0; o = t.nodes.new("ShaderNodeOutputMaterial")
t.links.new(e.outputs[0], o.inputs[0])
q = .62 if app else .52; s = mesh("ecran", [(-q, -q, -.036), (q, -q, -.036), (q, q, -.036), (-q, q, -.036)], [(0, 1, 2, 3)], em)
if mode != "tete": bpy.data.objects.remove(s)
if mode == "fenetre": # dalle noire a la forme de la fenetre, bordee de metal
    def slab(n, x, y, r, z, m):
        v = [((x - r) * sx + r * math.cos(a), (y - r) * sy + r * math.sin(a)) for sx, sy, b in ((1, 1, 0), (-1, 1, 1), (-1, -1, 2), (1, -1, 3)) for a in [(b + k / 16) * math.pi / 2 for k in range(17)]]; k = len(v)
        mesh(n, [(*p, z) for p in v] + [(*p, -1.1) for p in v], [tuple(range(k))] + [(i, i + k, (i + 1) % k + k, (i + 1) % k) for i in range(k)], m)
    slab("bord", 1.362, .912, .047, -.012, metal); slab("fenetre", 1.35, .9, .035, -.004, em)
def rim(a, k): # point du bord et direction vers l'exterieur ; k va de l'interieur (0) a l'exterieur (1)
    e = Vector((math.cos(a), math.sin(a), 0))
    if mode != "fenetre": return e * (.925 + .112 * k), e
    x, y = (1.352 + .012 * k), (.902 + .012 * k); t = min(x / max(1e-6, abs(e.x)), y / max(1e-6, abs(e.y)))
    n = Vector((math.copysign(1, e.x), 0, 0)) if x / max(1e-6, abs(e.x)) < y / max(1e-6, abs(e.y)) else Vector((0, math.copysign(1, e.y), 0))
    return e * t, (n * .8 + e * .4).normalized()
# cristaux : prismes a six faces termines en pointe
def crystals(name, items, m):
    v, f = [], []
    for p, d, l, r in items:
        d = d.normalized(); a = d.orthogonal().normalized(); a = Matrix.Rotation(rnd() * 6.28, 3, d) @ a; b = d.cross(a); n = len(v)
        for z, k in ((-.1, 1), (.72, .82)):
            for j in range(6): c = math.pi * j / 3; v.append(p + d * l * z + (a * math.cos(c) + b * math.sin(c)) * r * k)
        v.append(p + d * l)
        for j in range(6): h = (j + 1) % 6; f += [(n + j, n + h, n + 6 + h, n + 6 + j), (n + 6 + j, n + 6 + h, n + 12)]
    mesh(name, v, f, m)
def cold(a): # 0 a 1 : ou le givre a pris, surtout en haut a gauche
    g = .5 + .5 * math.cos(a - 2.35); n = .5 + .25 * math.sin(a * 5 + 1) + .25 * math.sin(a * 11 + 4)
    return max(0, min(1, g ** 1.3 * (.55 + .6 * n)))
big, small = [], []
while len(big) < 620:
    a = rnd() * math.tau; c = cold(a)
    if rnd() > c * c: continue
    p0, e = rim(a, .5 + .7 * rnd()); r = p0.length; up = rnd()
    p = p0 + Vector((0, 0, -.01 - .13 * (r > 1.02) * rnd()))
    d = e * (.5 + rnd()) + Vector((0, 0, .15 + up * .9)) + Vector((rnd() - .5, rnd() - .5, rnd() - .5)) * .9
    l = (.04 + .34 * rnd() ** 3.4) * (.4 + .75 * c) * (.52 if mode == "fenetre" else 1); big.append((p, d, l, l * (.06 + .05 * rnd()) + .005))
while len(small) < 26000:
    a = rnd() * math.tau; c = cold(a)
    if rnd() > c ** 1.5: continue
    k = rnd(); p0, e = rim(a, k); z = -.004 if k < .85 else -.15 * rnd()
    if mode != "fenetre" and rnd() < .16 * c: p0 = e * (.912 - .10 * c * rnd() ** 2); z = -.038 # deborde sur la vitre
    l = .006 + .016 * rnd() ** 2; small.append((p0 + Vector((0, 0, z)), e * .4 + Vector((rnd() - .5, rnd() - .5, .5 + rnd())), l, l * .32))
crystals("cristaux", big, ice); crystals("grains", small, rime)
# fougeres de givre sur la vitre, branches a 60 degres
cu = bpy.data.curves.new("fougeres", "CURVE"); cu.dimensions = "3D"; cu.bevel_depth = 1; cu.bevel_resolution = 0; cu.materials.append(rime)
def fern(x, y, a, l, d):
    n = max(3, int(l / .016)); pts = [(x, y)]; bend = (rnd() - .5) * .05
    for k in range(n):
        a += bend / n * 6 + (rnd() - .5) * .03; x += math.cos(a) * l / n; y += math.sin(a) * l / n
        if max(abs(x), abs(y)) < q + .03 + .05 * rnd() or (abs(x) ** 5 + abs(y) ** 5) ** .2 < q + .075: break
        pts.append((x, y)); f = 1 - (k + 1) / n
        if d < 2 and f > .08:
            for g in (-1, 1):
                if rnd() > .1: fern(x, y, a + g * math.pi / 3, l * f * (.36 + rnd() * .2), d + 1)
    if len(pts) < 2: return
    s = cu.splines.new("POLY"); s.points.add(len(pts) - 1)
    for k, p in enumerate(pts): s.points[k].co = (*p, -.0385, 1); s.points[k].radius = (.0036, .0021, .0013)[d] * (1 - .75 * k / len(pts))
for k in range(58 if mode != "fenetre" else 0):
    a = k / 58 * math.tau + rnd() * .06; c = cold(a)
    if c > .12: fern(.912 * math.cos(a), .912 * math.sin(a), a + math.pi + (rnd() - .5) * .7, (.10 + .24 * rnd()) * (.35 + .8 * c), 0)
ob = bpy.data.objects.new("fougeres", cu); sc.collection.objects.link(ob)
# tuyaux gaines
sleeve, nt, bs = mat("gaine", Base_Color=(.035, .040, .046, 1), Roughness=.42, Sheen_Weight=.6)
tc = nt.nodes.new("ShaderNodeTexCoord"); hs = []
for ang in (1, -1):
    mp = nt.nodes.new("ShaderNodeMapping"); mp.inputs["Scale"].default_value = (130, 9.4248, 1); mp.inputs["Rotation"].default_value = (0, 0, 0)
    w = nt.nodes.new("ShaderNodeTexWave"); w.inputs["Scale"].default_value = .3183; sh = nt.nodes.new("ShaderNodeVectorMath"); sh.operation = "DOT_PRODUCT"; sh.inputs[1].default_value = (1, ang, 0)
    nt.links.new(tc.outputs["UV"], mp.inputs[0]); nt.links.new(mp.outputs[0], sh.inputs[0]); nt.links.new(sh.outputs["Value"], w.inputs[0]); hs.append(w)
mx = nt.nodes.new("ShaderNodeMath"); mx.operation = "MAXIMUM"; [nt.links.new(h.outputs["Fac"] if "Fac" in h.outputs else h.outputs[1], mx.inputs[k]) for k, h in enumerate(hs)]
bp = nt.nodes.new("ShaderNodeBump"); bp.inputs["Strength"].default_value = 1; bp.inputs["Distance"].default_value = .035; nt.links.new(mx.outputs[0], bp.inputs["Height"]); nt.links.new(bp.outputs[0], bs.inputs["Normal"]); rp = nt.nodes.new("ShaderNodeMapRange"); rp.inputs[3].default_value = .006; rp.inputs[4].default_value = .06; nt.links.new(mx.outputs[0], rp.inputs[0]); nt.links.new(rp.outputs[0], bs.inputs["Base Color"])
for y0, y1, z1 in ((.30, .95, -.2), (-.22, .18, .05)) if mode == "tete" else ():
    c = bpy.data.curves.new("tuyau", "CURVE"); c.dimensions = "3D"; c.bevel_depth = .165; c.bevel_resolution = 12; c.resolution_u = 48; c.materials.append(sleeve); s = c.splines.new("BEZIER"); s.bezier_points.add(2)
    for p, (co, h) in zip(s.bezier_points, (((.86, y0, -.62), (.5, 0, 0)), ((2.1, y0 * 1.1 - .12, -.45), (.5, .02, .05)), ((4.4, y1 + .5, z1), (.8, .5, .1)))):
        p.co = co; p.handle_left = Vector(co) - Vector(h); p.handle_right = Vector(co) + Vector(h)
    sc.collection.objects.link(bpy.data.objects.new("tuyau", c))
    lathe("raccord", [(.17, 0), (.21, .01), (.215, .03), (.215, .16), (.205, .18), (.16, .185)], metal, 96).matrix_world = Matrix.Translation((.93, y0, -.62)) @ Matrix.Rotation(math.pi / 2, 4, "Y")
# fond
wall, wt, wb = mat("fond", Base_Color=(.0045, .0085, .0120, 1), Roughness=.9, Specular_IOR_Level=.12)
nz = wt.nodes.new("ShaderNodeTexNoise"); nz.inputs["Scale"].default_value = 1.1; nz.inputs["Detail"].default_value = 8; cr = wt.nodes.new("ShaderNodeMapRange"); cr.inputs[3].default_value = .45; cr.inputs[4].default_value = .8
wt.links.new(nz.outputs[0], cr.inputs[0]); pass
if mode != "icone": mesh("fond", [(-14, -9, -1.1), (14, -9, -1.1), (14, 9, -1.1), (-14, 9, -1.1)], [(0, 1, 2, 3)], wall)
# lumieres
def area(p, to, sx, sy, w, col):
    l = bpy.data.lights.new("l", "AREA"); l.shape = "RECTANGLE"; l.size = sx; l.size_y = sy; l.energy = w; l.color = col
    ob = bpy.data.objects.new("l", l); sc.collection.objects.link(ob); ob.location = p; ob.rotation_euler = (Vector(to) - Vector(p)).to_track_quat("-Z", "Y").to_euler()
area((-3.0, 3.2, 2.2), (0, 0, 0), 2.4, .7, 330, (.80, .94, 1))
area((-3.6, -.6, 1.0), (0, 0, -.1), .5, 2.4, 75, (.55, .84, 1))
area((2.3, -2.3, .5), (.6, 0, -.2), 1.4, .3, 34, (1, .48, .20))
area((2.9, 2.6, 1.6), (2.2, .4, -.4), 2.6, .35, 95, (.66, .88, 1))
area((-1.2, 2.6, .1), (-.8, .9, -.1), 1.6, .3, 150, (.45, .84, 1))
wd = bpy.data.worlds.new("w"); sc.world = wd; wd.use_nodes = True
bg = next((n for n in wd.node_tree.nodes if n.type == "BACKGROUND"), None)
if bg: bg.inputs[0].default_value = (.010, .016, .022, 1); bg.inputs[1].default_value = .6
if bg and app: bg.inputs[0].default_value = (.55, .66, .74, 1); bg.inputs[1].default_value = .55
# camera
c = bpy.data.cameras.new("c"); co = bpy.data.objects.new("c", c); sc.collection.objects.link(co); sc.camera = co
co.location = (-2.3, -1.3, 7.7); back = (co.location - Vector((0, 0, -.05))).normalized(); right = Vector((0, 1, 0)).cross(back).normalized()
co.matrix_world = Matrix.Translation(co.location) @ Matrix((right, back.cross(right), back)).transposed().to_4x4()
wide = W / H > 2.5; c.sensor_width = 36; c.lens = 36 * 8.1 / ((2.56 if wide else 2.95) * W / H); c.shift_x = -.235 if wide else -.19; c.shift_y = .010 if wide else .012
c.dof.use_dof = True; c.dof.focus_distance = 8.1; c.dof.aperture_fstop = .9
if mode != "tete": # vue de face, sans perspective
    co.matrix_world = Matrix.Translation((0, .06 if mode == "icone" else 0, 6)); c.type = "ORTHO"; c.ortho_scale = 2.62 if mode == "icone" else 3.2; c.shift_x = c.shift_y = 0; c.dof.use_dof = False
sc.render.film_transparent = mode == "icone"
sc.render.resolution_x, sc.render.resolution_y = W, H; bpy.context.view_layer.update()
if mode == "tete": # coins de l'ecran, pour y poser l'affichage aux couleurs exactes de l'app
    from bpy_extras.object_utils import world_to_camera_view as see
    json.dump([[(p := see(sc, co, Vector((x, y, -.036)))).x * W, (1 - p.y) * H] for x, y in ((-q, q), (q, q), (q, -q), (-q, -q))], open(out + ".json", "w"))
# rendu
sc.render.engine = "CYCLES"; pf = bpy.context.preferences.addons["cycles"].preferences
for k in ("OPTIX", "CUDA"):
    try:
        pf.compute_device_type = k; pf.refresh_devices() if hasattr(pf, "refresh_devices") else pf.get_devices()
        for d in pf.devices: d.use = d.type == k
        sc.cycles.device = "GPU"; print("GPU", k); break
    except Exception as x: print(x)
sc.cycles.samples = N; sc.cycles.use_denoising = True; sc.cycles.max_bounces = 10; sc.cycles.transmission_bounces = 8; sc.cycles.sample_clamp_indirect = 4
sc.view_settings.view_transform = "AgX"
try: sc.view_settings.look = "AgX - Medium High Contrast"
except Exception as x: print(x)
sc.render.filepath = out; bpy.ops.render.render(write_still=True)
