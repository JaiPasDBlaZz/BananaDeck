import bpy

# Show or hide the sculpt mask (Overlays > Sculpt > Mask) in every 3D viewport
shown = None
for window in bpy.context.window_manager.windows:
    for area in window.screen.areas:
        if area.type == 'VIEW_3D':
            overlay = area.spaces.active.overlay
            if shown is None:
                shown = not overlay.show_sculpt_mask
            overlay.show_sculpt_mask = shown
