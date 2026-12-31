# Makes painted.blend (#3284), the fixture for what an export leaves out: three
# cubes 2 m tall, each painted red in a colour attribute and carrying a shape key,
# "Tall", which is on and lifts its top by 2 m. "Plain" has a material that reads
# the paint, "Arrayed" also an Array modifier of two, "Bare" no material.
# Run from this folder:
#   blender --background --factory-startup --python make_painted_blend.py
import bpy
import os

here = os.path.dirname(os.path.abspath(__file__))
bpy.ops.wm.read_factory_settings(use_empty=True)

paint = bpy.data.materials.new("Paint")
paint.use_nodes = True
nodes = paint.node_tree
read = nodes.nodes.new("ShaderNodeVertexColor")
read.layer_name = "Color"
nodes.links.new(read.outputs["Color"], nodes.nodes["Principled BSDF"].inputs["Base Color"])


def cube(name, x, material):
    bpy.ops.mesh.primitive_cube_add(location=(x, 0, 0))
    obj = bpy.context.active_object
    obj.name = obj.data.name = name
    color = obj.data.color_attributes.new("Color", "BYTE_COLOR", "CORNER")
    for corner in color.data:
        corner.color = (1.0, 0.0, 0.0, 1.0)
    if material:
        obj.data.materials.append(material)
    obj.shape_key_add(name="Basis")
    tall = obj.shape_key_add(name="Tall")
    for point in tall.data:
        if point.co.z > 0:
            point.co.z += 2
    tall.value = 1.0
    return obj


cube("Plain", 0, paint)
array = cube("Arrayed", 4, paint).modifiers.new("Array", "ARRAY")
array.count = 2
cube("Bare", 12, None)

# No `.blend1` backup beside a fixture saved over.
bpy.context.preferences.filepaths.save_version = 0
bpy.ops.wm.save_as_mainfile(
    filepath=os.path.join(here, "painted.blend"), relative_remap=True, compress=True
)
