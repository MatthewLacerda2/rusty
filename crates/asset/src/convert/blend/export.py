# The one place the `.blend` export settings live. `blend::run` runs it as
#   blender --background --factory-startup --disable-autoexec <source>
#           --python-exit-code 1 --python-expr <this file> -- <export dir>
# and `blend::pack` turns what it writes into the cached `.glb`.
#
# Materials are exported for their names and no image is. The libraries the file
# links, which the conversion depends on, are written to `<export dir>/rusty.json`.
import bpy
import json
import os
import sys

out = sys.argv[sys.argv.index("--") + 1]
report = {"libraries": []}

for library in bpy.data.libraries:
    report["libraries"].append(os.path.normpath(bpy.path.abspath(library.filepath)))

bpy.ops.export_scene.gltf(
    filepath=os.path.join(out, "model.gltf"),
    export_format="GLTF_SEPARATE",
    export_yup=True,
    export_apply=True,
    export_animations=True,
    export_skins=True,
    export_materials="EXPORT",
    export_image_format="NONE",
)

with open(os.path.join(out, "rusty.json"), "w") as f:
    json.dump(report, f)
