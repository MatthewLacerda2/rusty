# The one place the `.blend` export settings live. `blend::run` runs it as
#   blender --background --factory-startup --disable-autoexec <source>
#           --python-exit-code 1 --python-expr <this file> -- <export dir>
# and `blend::pack` turns what it writes into the cached `.glb`.
#
# Materials are exported for their names; no image, vertex colour or shape key is.
# The libraries the file links, which the conversion depends on, are written to
# `<export dir>/rusty.json`.
import bpy
import json
import os
import sys

out = sys.argv[sys.argv.index("--") + 1]
report = {"libraries": []}

for library in bpy.data.libraries:
    report["libraries"].append(os.path.normpath(bpy.path.abspath(library.filepath)))

# Without this, applying a mesh's modifiers bakes in its shape keys as they are set.
# A lattice's keys are part of the modifier that reads it.
for obj in bpy.data.objects:
    if obj.type != "LATTICE" and getattr(obj.data, "shape_keys", None):
        obj.show_only_shape_key = True
        obj.active_shape_key_index = 0

bpy.ops.export_scene.gltf(
    filepath=os.path.join(out, "model.gltf"),
    export_format="GLTF_SEPARATE",
    export_yup=True,
    export_apply=True,
    export_animations=True,
    export_skins=True,
    export_materials="EXPORT",
    export_image_format="NONE",
    export_vertex_color="NONE",
    export_all_vertex_colors=False,
    export_active_vertex_color_when_no_material=False,
    export_morph=False,
)

with open(os.path.join(out, "rusty.json"), "w") as f:
    json.dump(report, f)
