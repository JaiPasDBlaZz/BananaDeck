import bpy

# Back to Object Mode (needs an active object to switch from another mode)
if bpy.context.mode != 'OBJECT' and bpy.context.active_object:
    bpy.ops.object.mode_set(mode='OBJECT')

# Open the Add > Mesh menu under the mouse
bpy.ops.wm.call_menu(name="VIEW3D_MT_mesh_add")
