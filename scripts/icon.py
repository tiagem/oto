# /// script
# requires-python = "==3.13.*"
# dependencies = ["bpy==5.3.1", "pillow==13.0.0"]
# ///
"""Renders the layers of the app's icon in Blender: the headphones stand in still water, with the
sun between their cups by day and the moon by night.

    cargo run --release --example mesh -- MESHES
    uv run scripts/icon.py MESHES

`scripts/icon.sh --render` does both. The layers land in `assets/AppIcon.icon`, which puts them
together. Everything here is in the model's space: x right, y up, z toward the viewer, in
centimeters.
"""

import math
import sys
from pathlib import Path
from types import SimpleNamespace

import bpy  # First: it brings bmesh and mathutils.
import bmesh
import numpy as np
from mathutils import Matrix, Vector
from PIL import Image

MESHES = Path(sys.argv[1])
LAYERS = Path(__file__).parent.parent / "assets/AppIcon.icon/Assets"
SIZE = 1024
SAMPLES = 512

# The camera looks down on the scene a little.
TARGET = Vector((0, -2.3, 0))
PITCH = math.radians(5)
DISTANCE = 120
WIDTH = 22.9

WATER = -8.4
BALL, RADIUS = Vector((0, -2.55, -11)), 5.45
# The water ends here in the picture, which goes from -1 to 1.
HORIZON = 0.12
# The headband is opened as if someone wore it.
SPREAD, TILT = 1.12, math.radians(5)

# The moon's dark seas, about where they are: middle and radii, on a moon whose radius is 1.
SEAS = [
    (-0.38, 0.34, 0.34, 0.26),
    (-0.02, 0.46, 0.22, 0.16),
    (0.30, 0.30, 0.24, 0.20),
    (0.42, 0.02, 0.20, 0.17),
    (-0.52, -0.08, 0.26, 0.34),
    (-0.18, -0.28, 0.22, 0.16),
    (0.66, 0.34, 0.11, 0.13),
]

# Color ramps go from the horizon up in the sky, and from the horizon down in the sea.
DAY = SimpleNamespace(
    sky=[(0, "#ffcf7c"), (0.18, "#ff9350"), (0.44, "#ee4a7e"), (0.73, "#8f36d2"), (1, "#4a1ec2")],
    sea=[(0, "#e85aa0"), (0.06, "#a63cc4"), (0.16, "#6f2cc6"), (0.38, "#4019a6"), (0.7, "#230d7c"), (1, "#14084a")],
    halo=("#ffc27c", 0.85, 3.4),
    ball=("#ff8a3a", "#ffeec2"),
    reflection=("#ff7a2a", "#ffd488", 2.7),
    water="#120840",
    front="#b48cff",
    top="#cdb8ff",
    back="#ff8a5c",
    fill="#a050c8",
)
NIGHT = SimpleNamespace(
    sky=[(0, "#9ab8ff"), (0.2, "#5f83e0"), (0.46, "#3450b0"), (0.74, "#1e2c78"), (1, "#121a50")],
    sea=[(0, "#6a8ce4"), (0.05, "#4462c4"), (0.14, "#2c429c"), (0.36, "#1a2870"), (0.7, "#101850"), (1, "#090d30")],
    halo=("#a8c4ff", 0.55, 3.6),
    ball=("#b4c4f2", "#ffffff"),
    reflection=("#a4b8f4", "#e4ebff", 2.15),
    water="#050a28",
    front="#7fa2ff",
    top="#c4d6ff",
    back="#8fb0ff",
    fill="#3c5cc0",
)


def color(code):
    """A hex color in linear light."""
    channels = [int(code[i : i + 2], 16) / 255 for i in (1, 3, 5)]
    return (*[c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in channels], 1)


# ---- Materials ----


class Nodes:
    """Writes a node tree as nested calls."""

    def __init__(self, tree):
        self.tree = tree

    def __call__(self, kind, inputs=(), **settings):
        node = self.tree.nodes.new(kind)
        for name, value in settings.items():
            setattr(node, name, value)
        for socket, value in dict(inputs).items():
            if isinstance(value, bpy.types.NodeSocket):
                self.tree.links.new(value, node.inputs[socket])
            else:
                node.inputs[socket].default_value = value
        return node.outputs

    def math(self, operation, *values):
        return self("ShaderNodeMath", enumerate(values), operation=operation)[0]

    def mix(self, factor, a, b, blend="MIX"):
        # Sockets 6 and 7 are the colors.
        return self("ShaderNodeMix", {0: factor, 6: a, 7: b}, data_type="RGBA", blend_type=blend)[2]

    def ramp(self, value, stops, interpolation="EASE"):
        ramp = self("ShaderNodeValToRGB", {0: value})
        elements = ramp[0].node.color_ramp.elements
        ramp[0].node.color_ramp.interpolation = interpolation
        while len(elements) < len(stops):
            elements.new(0.5)
        for element, (at, code) in zip(elements, stops):
            element.position, element.color = at, color(code)
        return ramp[0]

    def coordinates(self, space):
        return self("ShaderNodeTexCoord")[space]

    def noise(self, scale, detail):
        at = self.coordinates("Object")
        return self("ShaderNodeTexNoise", {"Vector": at, "Scale": scale, "Detail": detail})

    def bump(self, height, strength, distance, **more):
        return self("ShaderNodeBump", {"Strength": strength, "Distance": distance, "Height": height, **more})[0]

    def surface(self, base, roughness, metallic=0.0, **more):
        inputs = {"Base Color": base, "Roughness": roughness, "Metallic": metallic}
        inputs |= {name.replace("_", " "): value for name, value in more.items()}
        return self("ShaderNodeBsdfPrincipled", inputs)[0]


def material(shader):
    result = bpy.data.materials.new("material")
    result.use_nodes = True
    result.node_tree.nodes.clear()
    n = Nodes(result.node_tree)
    n("ShaderNodeOutputMaterial", {"Surface": shader(n)})
    return result


def gray(value, blue=1.1):
    return (value, value * 1.02, value * blue, 1)


def plastic(value, roughness, grain=0.03):
    return material(lambda n: n.surface(gray(value), roughness, Normal=n.bump(n.noise(70, 2)[0], grain, 0.02)))


def metal(base, roughness):
    return material(lambda n: n.surface(base, roughness, 1.0))


def leather(value, roughness, pores, wrinkles):
    def shader(n):
        wobble = n("ShaderNodeVectorMath", {0: n.noise(3, 3)[1], 1: (0.12, 0.12, 0.12)}, operation="MULTIPLY")[0]
        at = n("ShaderNodeVectorMath", {0: n.coordinates("Object"), 1: wobble}, operation="ADD")[0]
        cells = n("ShaderNodeTexVoronoi", {"Vector": at, "Scale": 15.0}, feature="DISTANCE_TO_EDGE")[0]
        creases = n.ramp(cells, [(0, "#000000"), (0.16, "#eeeeee"), (0.6, "#ffffff")])
        fine = n.noise(60, 3)[0]
        height = n.math("ADD", creases, n.math("MULTIPLY", fine, 0.35))
        bump = n.bump(n.noise(0.9, 2)[0], wrinkles, 0.1, Normal=n.bump(height, pores, 0.012))
        return n.surface(gray(value), n.math("MULTIPLY_ADD", fine, 0.12, roughness - 0.05), Normal=bump)

    return material(shader)


# ---- The scene ----


def start(view):
    """An empty scene. `view` turns its light into colors."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    preferences = bpy.context.preferences.addons["cycles"].preferences
    preferences.compute_device_type = "METAL"
    preferences.get_devices()
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "GPU"
    scene.cycles.samples = SAMPLES
    scene.cycles.use_denoising = True
    scene.cycles.sample_clamp_indirect = 8
    scene.cycles.blur_glossy = 0.5
    # Drawn at twice the size: `save` halves it.
    scene.render.resolution_x = scene.render.resolution_y = SIZE * 2
    scene.view_settings.view_transform = view
    return scene


def add(name, data, matrix=None):
    thing = bpy.data.objects.new(name, data)
    bpy.context.collection.objects.link(thing)
    thing.matrix_world = matrix or Matrix.Identity(4)
    return thing


def aimed(at, toward):
    """Where a camera or a light at `at` goes to face `toward`."""
    back = (Vector(at) - Vector(toward)).normalized()
    right = Vector((0, 1, 0)).cross(back).normalized()
    return Matrix.Translation(at) @ Matrix((right, back.cross(right), back)).transposed().to_4x4()


def light(at, toward, width, height, power, code):
    lamp = bpy.data.lights.new("light", "AREA")
    lamp.shape = "RECTANGLE" if height else "DISK"
    lamp.size, lamp.size_y = width, height or width
    lamp.energy, lamp.color = power, color(code)[:3]
    add("light", lamp, aimed(at, toward)).visible_camera = False


def cup(side):
    """Places the cup on `side`, as `cup_matrix` in `model/sdf.rs` does, on the opened headband."""
    sin, cos = math.sin(TILT), math.cos(TILT)
    v, w = Vector((side * sin, cos, 0)), Vector((side * cos, -sin, 0))
    joint = Vector((side * 7.4 * SPREAD * math.sin(1.745), 7.6 * math.cos(1.745), 0))
    at = joint - 6.5 * v - 0.72 * w
    return Matrix.Translation(at) @ Matrix((Vector((0, 0, 1)), v, w)).transposed().to_4x4()


def headphones():
    shell, skin = plastic(0.0195, 0.39), leather(0.0125, 0.46, 0.35, 0.25)
    crown, dark = leather(0.016, 0.42, 0.25, 0.1), plastic(0.012, 0.55)
    copper, steel = metal((0.92, 0.45, 0.24, 1), 0.24), metal((0.55, 0.56, 0.58, 1), 0.3)
    band = [Matrix.Diagonal((SPREAD, 1, 1, 1))]
    cups, left, right = [cup(1), cup(-1)], [cup(-1)], [cup(1)]
    pieces = {
        "Shell": (cups, shell),
        "Plate": (cups, shell),
        "Yoke": (cups, shell),
        "Driver": (cups, copper),
        "Cushion": (cups, skin),
        "Lip": (cups, dark),
        "Fabric": (cups, dark),
        "PowerButton": (left, shell),
        "NoiseButton": (left, copper),
        "JackRing": (left, steel),
        "Jack": (left, dark),
        "UsbPort": (right, dark),
        "UsbRing": (right, copper),
        "Crown": (band, crown),
        "Pad": (band, skin),
        "Arm": (band, shell),
        "Spring": (band, dark),
    }
    placed = []
    for name, (matrices, look) in pieces.items():
        bpy.ops.wm.ply_import(filepath=str(MESHES / f"{name}.ply"))
        first = bpy.context.object
        mesh = first.data
        shape = bmesh.new()
        shape.from_mesh(mesh)
        bmesh.ops.recalc_face_normals(shape, faces=shape.faces)
        shape.to_mesh(mesh)
        shape.free()
        mesh.shade_smooth()
        mesh.materials.append(look)
        first.matrix_world = matrices[0]
        placed += [first, *(add(name, mesh, matrix) for matrix in matrices[1:])]
    return placed


def ripples(x, z):
    """The water's height: rings that spread from between the cups and around each of them."""
    away = np.hypot(x, z)
    # It's calm under the ball, whose reflection breaks into bars toward the viewer.
    calm = np.clip((away - 3) / 7, 0, 1)
    height = 0.13 * np.cos(away * 1.1 + 0.4) * np.exp(-away / np.where(z > 0, 45, 14)) * calm**2 * (3 - 2 * calm)
    for cx in (-6.6, 6.6):
        near = np.hypot(x - cx, z)
        height += 0.025 * np.cos(near * 3) * np.exp(-np.maximum(near - 2, 0) / 5)
    return height


def water(xs, zs, look):
    x, z = np.meshgrid(xs, zs)
    points = np.stack([x, WATER + ripples(x, z), z], -1).reshape(-1, 3)
    corner = (np.arange(len(zs) - 1)[:, None] * len(xs) + np.arange(len(xs) - 1)).ravel()
    faces = np.stack([corner, corner + len(xs), corner + len(xs) + 1, corner + 1], -1)
    mesh = bpy.data.meshes.new("water")
    mesh.vertices.add(len(points))
    mesh.vertices.foreach_set("co", points.astype(np.float32).ravel())
    mesh.loops.add(faces.size)
    mesh.loops.foreach_set("vertex_index", faces.astype(np.int32).ravel())
    mesh.polygons.add(len(faces))
    mesh.polygons.foreach_set("loop_start", np.arange(0, faces.size, 4, dtype=np.int32))
    mesh.update(calc_edges=True)
    mesh.shade_smooth()
    mesh.materials.append(look)
    return add("water", mesh)


def seas(n):
    """How far into one of the moon's seas a point of the ball is, from 0 to 1."""
    x, y = n("ShaderNodeSeparateXYZ", {0: n.coordinates("Object")})[:2]
    nearest = 9.0
    for cx, cy, rx, ry in SEAS:
        dx = n.math("MULTIPLY_ADD", x, 1 / (rx * RADIUS), -cx / rx)
        dy = n.math("MULTIPLY_ADD", y, 1 / (ry * RADIUS), -cy / ry)
        off = n.math("SQRT", n.math("ADD", n.math("MULTIPLY", dx, dx), n.math("MULTIPLY", dy, dy)))
        nearest = n.math("MINIMUM", nearest, off)
    # Their shores are ragged.
    shore = n.math("MULTIPLY_ADD", n.noise(0.45, 5)[0], 1.6, -0.8)
    return n.ramp(n.math("SUBTRACT", 1.5, n.math("ADD", nearest, shore)), [(0.35, "#000000"), (0.95, "#ffffff")])


def build(mood, layer):
    """Sets up `layer` of the icon: "sea", "ball" or "headphones". The rest of the scene still
    lights it and shows in its reflections. Returns the ball's height and radius in the picture."""
    # The sea's colors are meant as they're written; the headphones' highlights need taming.
    scene = start("Khronos PBR Neutral" if layer == "headphones" else "Standard")
    scene.render.film_transparent = layer != "sea"

    eye = TARGET + Vector((0, math.sin(PITCH), math.cos(PITCH))) * DISTANCE
    lens = bpy.data.cameras.new("camera")
    half = WIDTH / 2 / DISTANCE
    lens.angle, lens.clip_end = 2 * math.atan(half), 20000
    scene.camera = add("camera", lens, aimed(eye, TARGET))
    middle = scene.camera.matrix_world.inverted() @ BALL
    height, radius = middle.y / -middle.z / half, RADIUS / -middle.z / half

    # How far down one looks at the horizon, and how far out that is.
    down = PITCH - math.atan(HORIZON * half)
    far = (eye.y - WATER) / math.tan(down) - eye.z

    def sky(n):
        x, y = (n.math("MULTIPLY_ADD", c, 2, -1) for c in n("ShaderNodeSeparateXYZ", {0: n.coordinates("Window")})[:2])
        seen = n.ramp(n.math("DIVIDE", n.math("SUBTRACT", y, HORIZON), 1 - HORIZON), mood.sky, "B_SPLINE")
        code, strength, falloff = mood.halo
        dy = n.math("SUBTRACT", y, height)
        off = n.math("ADD", n.math("MULTIPLY", x, x), n.math("MULTIPLY", dy, dy))
        halo = n.math("MULTIPLY", n.math("EXPONENT", n.math("MULTIPLY", off, -falloff)), strength)
        # What the water mirrors lies above the picture, from the horizon's reflection up.
        low, high = math.tan(PITCH + down) / half, math.tan(2 * PITCH + math.atan(half)) / half
        mirrored = n.ramp(n.math("MULTIPLY", n.math("SUBTRACT", y, low), 0.9 / (high - low)), mood.sea, "B_SPLINE")
        direct = n("ShaderNodeLightPath")["Is Camera Ray"]
        return n("ShaderNodeEmission", {0: n.mix(direct, mirrored, n.mix(halo, seen, color(code)))})[0]

    plane = bpy.data.meshes.new("sky")
    plane.from_pydata([(-3000, -3000, 0), (3000, -3000, 0), (3000, 3000, 0), (-3000, 3000, 0)], [], [(0, 1, 2, 3)])
    plane.materials.append(material(sky))
    backdrop = add("sky", plane, scene.camera.matrix_world @ Matrix.Translation((0, 0, -1500)))

    def glow(n):
        path = n("ShaderNodeLightPath")
        up = n("ShaderNodeSeparateXYZ", {0: n.coordinates("Generated")})[1]
        bottom, top, shine = mood.reflection
        seen, mirrored = (n.ramp(up, [(0.02, a), (0.95, b)]) for a, b in (mood.ball, (bottom, top)))
        if mood is NIGHT:
            seen = n.mix(seas(n), seen, (0.78, 0.78, 0.80, 1), "MULTIPLY")
        # It lights the scene far more than it seems to.
        power = n.math("MULTIPLY_ADD", path["Is Diffuse Ray"], 26, path["Is Camera Ray"])
        power = n.math("MULTIPLY_ADD", path["Is Glossy Ray"], shine, power)
        return n("ShaderNodeEmission", {0: n.mix(path["Is Glossy Ray"], seen, mirrored), 1: power})[0]

    bpy.ops.mesh.primitive_uv_sphere_add(segments=192, ring_count=96, radius=RADIUS, location=BALL)
    ball = bpy.context.object
    ball.data.shade_smooth()
    ball.data.materials.append(material(glow))

    sea = material(lambda n: n.surface(color(mood.water), 0.02, IOR=1.6, Specular_IOR_Level=1.0))
    lake = water(np.linspace(-100, 100, 2000), np.linspace(-far, 100, 2000), sea)

    world = scene.world = bpy.data.worlds.new("world")
    world.use_nodes = True
    world.node_tree.nodes.clear()
    n = Nodes(world.node_tree)
    n("ShaderNodeOutputWorld", {0: n("ShaderNodeBackground", {0: color(mood.fill), 1: 0.1})[0]})
    light((-20, 30, 26), (0, 2, 0), 12, None, 3000, mood.top)
    light((0, 34, -14), (0, 6, 0), 10, 5, 14000, mood.top)
    for side in (-1, 1):
        light((side * 26, 8, 24), (side * 5, -3, 0), 3.2, 26, 6000, mood.front)
        light((side * 30, 14, -18), (side * 4, 0, 0), 7, 24, 9000, mood.back)

    # Only the layer itself faces the camera.
    for piece in headphones():
        piece.visible_camera = layer == "headphones"
    backdrop.visible_camera = lake.visible_camera = layer == "sea"
    ball.visible_camera = layer == "ball"
    if layer == "headphones":
        # Under water they're part of the sea.
        lake.visible_camera = lake.is_holdout = True
    return height, radius


def save(name):
    path = LAYERS / f"{name}.png"
    bpy.context.scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    picture = Image.open(path)
    if picture.mode == "RGBA" and picture.getextrema()[3][0] == 255:
        picture = picture.convert("RGB")
    # Halving with the alpha multiplied in keeps dark fringes away.
    premultiplied = picture.convert("RGBa") if picture.mode == "RGBA" else picture
    premultiplied.resize((SIZE, SIZE), Image.Resampling.BOX).convert(picture.mode).save(path, optimize=True)


def disc(name, height, radius, fill, defs=""):
    middle = SIZE / 2
    (LAYERS / f"{name}.svg").write_text(
        f'<svg xmlns="http://www.w3.org/2000/svg" width="{SIZE}" height="{SIZE}" viewBox="0 0 {SIZE} {SIZE}">\n{defs}'
        f'  <circle cx="{middle:g}" cy="{middle * (1 - height):.1f}" r="{middle * radius:.1f}" fill="{fill}"/>\n</svg>\n'
    )


def main():
    LAYERS.mkdir(parents=True, exist_ok=True)
    for when, mood in (("day", DAY), ("night", NIGHT)):
        for layer in ("sea", "headphones"):
            place = build(mood, layer)
            save(f"{layer}-{when}")
    build(NIGHT, "ball")
    save("moon")
    # The sun is a plain shape, so the system can turn it into glass. Its white twin is for the
    # single-color appearances.
    stops = ((0.02, "#ff8f3c"), (0.5, "#ffcd86"), (0.95, "#fff8dc"))
    ramp = "".join(f'<stop offset="{at}" stop-color="{code}"/>' for at, code in stops)
    defs = f'  <defs><linearGradient id="g" x1="0" y1="1" x2="0" y2="0">{ramp}</linearGradient></defs>\n'
    disc("sun", *place, "url(#g)", defs)
    disc("disc", *place, "#ffffff")


main()
