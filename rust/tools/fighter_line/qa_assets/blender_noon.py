"""Blender-only entry point, adapted from fresh-skin-pilot/render.py.

Run in Blender background mode, never import this module in the CPU worker.
The original Balanced Noon lighting, framing, view transform and five angles are retained.
"""
import math
from pathlib import Path
import sys

import bpy
from mathutils import Vector

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
from noon_layout import ANGLES, FRAME


def main():
    source, output, expected_triangles = sys.argv[sys.argv.index('--')+1:]
    bpy.ops.wm.read_factory_settings(use_empty=True)
    if 'FINISHED' not in bpy.ops.import_scene.gltf(filepath=str(Path(source).resolve())):
        raise RuntimeError('Blender could not import the checked GLB')
    scene = bpy.context.scene
    meshes = [obj for obj in scene.objects if obj.type == 'MESH']
    if not meshes or any(len(p.vertices) != 3 for o in meshes for p in o.data.polygons):
        raise RuntimeError('Expected nonempty triangle meshes after Blender import')
    if sum(len(o.data.polygons) for o in meshes) != int(expected_triangles):
        raise RuntimeError('Blender import triangle count disagrees with CPU QA')

    points = [o.matrix_world @ Vector(corner) for o in meshes for corner in o.bound_box]
    lo = Vector([min(p[i] for p in points) for i in range(3)])
    hi = Vector([max(p[i] for p in points) for i in range(3)])
    span = hi.z - lo.z
    if not math.isfinite(span) or span <= 0:
        raise RuntimeError('Invalid Blender mesh height for orthographic framing')
    center = (hi+lo)*.5

    scene.render.engine = 'CYCLES'
    scene.cycles.device = 'CPU'
    scene.cycles.samples = 10
    scene.cycles.use_denoising = True
    scene.render.film_transparent = True
    scene.render.resolution_x = scene.render.resolution_y = FRAME
    scene.render.resolution_percentage = 100
    scene.render.image_settings.file_format = 'PNG'
    scene.render.image_settings.color_mode = 'RGBA'
    scene.view_settings.view_transform = 'Khronos PBR Neutral'
    scene.view_settings.look = 'None'
    scene.view_settings.exposure = 0
    scene.view_settings.gamma = 1
    scene.world = bpy.data.worlds.new('Neutral sky fill')
    scene.world.use_nodes = True
    bg = scene.world.node_tree.nodes['Background']
    bg.inputs[0].default_value = (.20, .20, .20, 1)
    bg.inputs[1].default_value = 1

    # A source GLB cannot add to or override the fixed review lighting rig.
    for obj in list(scene.objects):
        if obj.type == 'LIGHT':
            obj.hide_render = True
    for i in range(8):
        azimuth, elevation = i*math.tau/8, math.radians(57)
        offset = Vector((math.sin(azimuth)*math.cos(elevation),
                         -math.cos(azimuth)*math.cos(elevation), math.sin(elevation))) * (2.3*span)
        lamp = bpy.data.lights.new(f'Balanced high noon {i}', 'AREA')
        lamp.color = (1, 1, 1)
        lamp.energy = 36*span**2
        lamp.size = 1.25*span
        light = bpy.data.objects.new(lamp.name, lamp)
        scene.collection.objects.link(light)
        light.location = center + offset
        light.rotation_euler = (-offset).to_track_quat('-Z', 'Y').to_euler()

    lens = bpy.data.cameras.new('Ortho')
    camera = bpy.data.objects.new('Ortho', lens)
    scene.collection.objects.link(camera)
    scene.camera = camera
    lens.type = 'ORTHO'
    lens.ortho_scale = 1.10*span
    for name, degrees, _ in ANGLES:
        yaw = math.radians(degrees)
        camera.location = center + Vector((math.sin(yaw), -math.cos(yaw), 0))*span*4
        camera.rotation_euler = (center-camera.location).to_track_quat('-Z', 'Y').to_euler()
        scene.render.filepath = str(Path(output).resolve() / f'{name}.png')
        if 'FINISHED' not in bpy.ops.render.render(write_still=True):
            raise RuntimeError(f'Blender did not finish rendering {name}')


if __name__ == '__main__':
    main()
