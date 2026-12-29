# /// script
# requires-python = "==3.13.*"
# dependencies = ["bpy==5.3.1", "pillow==13.0.0"]
# ///
"""Renders the headphones for the app's icon in Blender: one cup from the side, with an orange
light on one edge and a blue one on the other.

    cargo run --release --example mesh -- MESHES
    uv run scripts/icon.py MESHES

`scripts/icon.sh --render` does both. There's a picture for the light appearance, one for the dark
one, and a white one that the system turns into glass or tints. `assets/AppIcon.icon` puts them on
their backgrounds. Everything here is in the model's space: x right, y up, z toward the viewer, in
centimeters.
"""

import math
import sys
from pathlib import Path
from types import SimpleNamespace

import bpy  # First: it brings bmesh and mathutils.
import bmesh
from mathutils import Matrix, Vector
from PIL import Image

MESHES = Path(sys.argv[1])
LAYERS = Path(__file__).parent.parent / "assets/AppIcon.icon/Assets"
SIZE = 1024
SAMPLES = 512

# The camera looks at the right cup from its side.
TARGET = Vector((7.05, -5.75, -2.5))
YAW, PITCH = math.radians(66), math.radians(4)
DISTANCE, WIDTH = 100, 13

# How strong each light is; `studio` says where they are.
BLACK = dict(shell=(0.0205, 0.021, 0.0225), skin=(0.0125, 0.0125, 0.0135), copper=(0.92, 0.45, 0.24))
ACCENT = dict(left="#ff7018", right="#6478ff")
LOOKS = {
    "light": SimpleNamespace(**BLACK, **ACCENT, key=0.85, fill=0.8, rims=2.2, sheen=1.4, ambient=0.35),
    "dark": SimpleNamespace(**BLACK, **ACCENT, key=0.46, fill=0.5, rims=2.4, sheen=1.7, ambient=0.1),
    # For the clear and tinted appearances, which only keep how bright each part is.
    "clear": SimpleNamespace(
        shell=(0.86, 0.86, 0.87),
        skin=(0.74, 0.74, 0.76),
        copper=(0.9, 0.9, 0.9),
        left="#dfe8ff",
        right="#ffe3cc",
        key=0.5,
        fill=0.5,
        rims=0.4,
        sheen=0,
        ambient=0.25,
    ),
}


def color(code):
    """A hex color in linear light."""
    channels = [int(code[i : i + 2], 16) / 255 for i in (1, 3, 5)]
    return (*[c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in channels], 1)


def shade(base, factor=1.0):
    return (*(c * factor for c in base), 1)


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


def plastic(base, roughness, grain=0.03):
    return material(lambda n: n.surface(base, roughness, Normal=n.bump(n.noise(70, 2)[0], grain, 0.02)))


def housing(base, roughness, copper):
    """Plastic, with the microphone's slot and its copper ring drawn on."""

    def shader(n):
        x, y, z = n("ShaderNodeSeparateXYZ", {0: n.coordinates("Object")})
        along = n.math("MAXIMUM", n.math("SUBTRACT", n.math("ABSOLUTE", x), 0.42), 0)
        across = n.math("SUBTRACT", y, 3.36)
        off = n.math("SQRT", n.math("ADD", n.math("MULTIPLY", along, along), n.math("MULTIPLY", across, across)))
        outside = n.math("GREATER_THAN", z, 1.5)

        def within(radius):
            soft = n.math("MULTIPLY", n.math("SUBTRACT", radius, off), 80)
            return n.math("MULTIPLY", n.math("MINIMUM", n.math("MAXIMUM", soft, 0), 1), outside)

        ring, hole = within(0.165), within(0.098)
        slats = n.math("GREATER_THAN", n.math("FRACT", n.math("MULTIPLY", x, 9)), 0.45)
        grille = n.mix(slats, (0.004, 0.004, 0.004, 1), shade(copper, 0.1))
        metallic = n.math("SUBTRACT", ring, hole)
        # The ring stands proud and the grille sits in it.
        height = n.math("SUBTRACT", ring, n.math("MULTIPLY", hole, 1.6))
        bump = n.bump(height, 0.6, 0.03, Normal=n.bump(n.noise(70, 2)[0], 0.03, 0.02))
        rough = n.math("MULTIPLY_ADD", metallic, 0.24 - roughness, roughness)
        return n.surface(n.mix(hole, n.mix(ring, base, shade(copper)), grille), rough, metallic, Normal=bump)

    return material(shader)


def leather(base, roughness):
    def shader(n):
        wobble = n("ShaderNodeVectorMath", {0: n.noise(3, 3)[1], 1: (0.12, 0.12, 0.12)}, operation="MULTIPLY")[0]
        at = n("ShaderNodeVectorMath", {0: n.coordinates("Object"), 1: wobble}, operation="ADD")[0]
        cells = n("ShaderNodeTexVoronoi", {"Vector": at, "Scale": 15.0}, feature="DISTANCE_TO_EDGE")[0]
        creases = n.ramp(cells, [(0, "#000000"), (0.16, "#eeeeee"), (0.6, "#ffffff")])
        fine = n.noise(60, 3)[0]
        height = n.math("ADD", creases, n.math("MULTIPLY", fine, 0.35))
        bump = n.bump(n.noise(0.9, 2)[0], 0.25, 0.1, Normal=n.bump(height, 0.35, 0.012))
        return n.surface(base, n.math("MULTIPLY_ADD", fine, 0.12, roughness - 0.05), Normal=bump)

    return material(shader)


# ---- The scene ----


def start():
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
    scene.render.film_transparent = True
    # Drawn at twice the size: `save` halves it.
    scene.render.resolution_x = scene.render.resolution_y = SIZE * 2
    # Keeps the accent lights' colors in their brightest spots.
    scene.view_settings.view_transform = "Khronos PBR Neutral"
    return scene


def add(name, data, matrix):
    thing = bpy.data.objects.new(name, data)
    bpy.context.collection.objects.link(thing)
    thing.matrix_world = matrix
    return thing


def aimed(at, toward):
    """Where a camera or a light at `at` goes to face `toward`."""
    back = (Vector(at) - Vector(toward)).normalized()
    right = Vector((0, 1, 0)).cross(back).normalized()
    return Matrix.Translation(at) @ Matrix((right, back.cross(right), back)).transposed().to_4x4()


def cup():
    """Places the right cup, as `cup_matrix` in `model/sdf.rs` does."""
    sin, cos = math.sin(math.radians(10)), math.cos(math.radians(10))
    v, w = Vector((sin, cos, 0)), Vector((cos, -sin, 0))
    at = Vector((7.4 * math.sin(1.745), 7.6 * math.cos(1.745), 0)) - 6.5 * v - 0.72 * w
    return Matrix.Translation(at) @ Matrix((Vector((0, 0, 1)), v, w)).transposed().to_4x4()


def headphones(look):
    """The pieces the picture shows: the right cup and its half of the headband."""
    arm, dark = plastic(shade(look.shell, 0.97), 0.38), plastic(shade(look.shell, 0.55), 0.55)
    pieces = {
        "Shell": housing(shade(look.shell), 0.4, look.copper),
        "Plate": plastic(shade(look.shell, 0.9), 0.36, 0.02),
        "Yoke": arm,
        "Cushion": leather(shade(look.skin), 0.46),
        "Lip": dark,
        "Arm": arm,
        "Spring": dark,
    }
    for name, finish in pieces.items():
        bpy.ops.wm.ply_import(filepath=str(MESHES / f"{name}.ply"))
        piece = bpy.context.object
        shape = bmesh.new()
        shape.from_mesh(piece.data)
        if name in ("Arm", "Spring"):
            left = [vertex for vertex in shape.verts if vertex.co.x < 0]
            bmesh.ops.delete(shape, geom=left, context="VERTS")
        else:
            piece.matrix_world = cup()
        bmesh.ops.recalc_face_normals(shape, faces=shape.faces)
        shape.to_mesh(piece.data)
        shape.free()
        piece.data.shade_smooth()
        piece.data.materials.append(finish)


def studio(look, camera):
    """Soft boxes that stay with the camera, and a card for the touch panel to mirror."""
    turn = camera.matrix_world.to_3x3()

    def box(at, toward, width, height, power, code):
        lamp = bpy.data.lights.new("box", "AREA")
        lamp.shape, lamp.size, lamp.size_y = "RECTANGLE", width, height
        lamp.energy, lamp.color = power, color(code)[:3]
        add("box", lamp, aimed(at, toward)).visible_camera = False

    warm = "#fff6ec"
    box(TARGET + turn @ Vector((-16, 20, 18)), TARGET, 18, 12, 15000 * look.key, warm)
    box(TARGET + turn @ Vector((24, 6, 12)), TARGET, 4, 26, 7000 * look.fill, warm)
    box(TARGET + turn @ Vector((-24, 6, -16)), TARGET, 5, 28, 12000 * look.rims, look.left)
    box(TARGET + turn @ Vector((20, 14, -18)), TARGET, 6, 24, 12000 * look.rims, look.right)
    if look.sheen:
        panel, out = Vector((7.8, -8, 0)), cup().to_3x3() @ Vector((0, 0, 1))
        mirrored = -(camera.location - panel).normalized().reflect(out)
        # Off to the corner, so the panel shades from one side to the other.
        at = panel + mirrored * 30 + turn @ Vector((-7, 17, 0))
        box(at, panel, 26, 20, 2600 * look.sheen, "#ffffff")


def draw(name, look):
    scene = start()
    away = Vector((math.sin(YAW) * math.cos(PITCH), math.sin(PITCH), math.cos(YAW) * math.cos(PITCH)))
    lens = bpy.data.cameras.new("camera")
    lens.angle, lens.clip_end = 2 * math.atan(WIDTH / 2 / DISTANCE), 1000
    scene.camera = add("camera", lens, aimed(TARGET + away * DISTANCE, TARGET))
    headphones(look)
    studio(look, scene.camera)
    world = scene.world = bpy.data.worlds.new("world")
    world.use_nodes = True
    world.node_tree.nodes.clear()
    n = Nodes(world.node_tree)
    n("ShaderNodeOutputWorld", {0: n("ShaderNodeBackground", {0: color("#fff8ee"), 1: look.ambient})[0]})

    path = LAYERS / f"headphones-{name}.png"
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    # Halving with the alpha multiplied in keeps dark fringes away.
    picture = Image.open(path).convert("RGBa").resize((SIZE, SIZE), Image.Resampling.BOX)
    picture.convert("RGBA").save(path, optimize=True)


LAYERS.mkdir(parents=True, exist_ok=True)
for name, look in LOOKS.items():
    draw(name, look)
