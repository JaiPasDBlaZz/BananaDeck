//! Blender modes: `mode.set` vocabulary (enum of `object.mode_set`), labels,
//! mockup colors and mapping to `bpy.context.mode`.
//! Same table as `blueberry/core/modes.py` on the bridge side.

pub struct Mode {
	/// Value sent to `mode.set`.
	pub id: &'static str,
	pub label: &'static str,
	/// Mode color (key mockup).
	pub color: &'static str,
	/// Catalog icon of the Mode keys (see `icons`).
	pub icon: &'static str,
	/// `bpy.context.mode` values that match this mode.
	pub context: &'static [&'static str],
	/// Active object types that allow this mode; empty: all.
	pub objects: &'static [&'static str],
}

const MESH: &[&str] = &["MESH"];
const GP: &[&str] = &["GREASEPENCIL"];

pub const MODES: &[Mode] = &[
	Mode {
		id: "OBJECT",
		label: "Object",
		color: "#F2A65A",
		icon: "mode-object",
		context: &["OBJECT"],
		objects: &[],
	},
	Mode {
		id: "EDIT",
		label: "Edit",
		color: "#7FD3F2",
		icon: "mode-edit",
		context: &[
			"EDIT_MESH",
			"EDIT_CURVE",
			"EDIT_CURVES",
			"EDIT_SURFACE",
			"EDIT_TEXT",
			"EDIT_ARMATURE",
			"EDIT_METABALL",
			"EDIT_LATTICE",
			"EDIT_GREASE_PENCIL",
			"EDIT_POINTCLOUD",
		],
		objects: &[
			"MESH",
			"CURVE",
			"CURVES",
			"SURFACE",
			"FONT",
			"ARMATURE",
			"META",
			"LATTICE",
			"GREASEPENCIL",
			"POINTCLOUD",
		],
	},
	Mode {
		id: "SCULPT",
		label: "Sculpt",
		color: "#F08A66",
		icon: "mode-sculpt",
		context: &["SCULPT"],
		objects: MESH,
	},
	Mode {
		id: "POSE",
		label: "Pose",
		color: "#9AD96B",
		icon: "mode-pose",
		context: &["POSE"],
		objects: &["ARMATURE"],
	},
	Mode {
		id: "WEIGHT_PAINT",
		label: "Weight",
		color: "#EE8FC0",
		icon: "mode-weight",
		context: &["PAINT_WEIGHT"],
		objects: MESH,
	},
	Mode {
		id: "VERTEX_PAINT",
		label: "Vertex",
		color: "#B79BF6",
		icon: "mode-vertex",
		context: &["PAINT_VERTEX"],
		objects: MESH,
	},
	Mode {
		id: "TEXTURE_PAINT",
		label: "Texture",
		color: "#D39BF2",
		icon: "mode-texture",
		context: &["PAINT_TEXTURE"],
		objects: MESH,
	},
	Mode {
		id: "PARTICLE_EDIT",
		label: "Particles",
		color: "#F2D45A",
		icon: "mode-particles",
		context: &["PARTICLE"],
		objects: MESH,
	},
	Mode {
		id: "SCULPT_CURVES",
		label: "Curves Sculpt",
		color: "#F08A66",
		icon: "mode-curves-sculpt",
		context: &["SCULPT_CURVES"],
		objects: &["CURVES"],
	},
	Mode {
		id: "PAINT_GREASE_PENCIL",
		label: "GP Draw",
		color: "#3CCBA6",
		icon: "mode-gp-draw",
		context: &["PAINT_GREASE_PENCIL"],
		objects: GP,
	},
	Mode {
		id: "SCULPT_GREASE_PENCIL",
		label: "Sculpt GP",
		color: "#F08A66",
		icon: "mode-gp-sculpt",
		context: &["SCULPT_GREASE_PENCIL"],
		objects: GP,
	},
	Mode {
		id: "WEIGHT_GREASE_PENCIL",
		label: "Weight GP",
		color: "#EE8FC0",
		icon: "mode-gp-weight",
		context: &["WEIGHT_GREASE_PENCIL"],
		objects: GP,
	},
	Mode {
		id: "VERTEX_GREASE_PENCIL",
		label: "Vertex GP",
		color: "#B79BF6",
		icon: "mode-gp-vertex",
		context: &["VERTEX_GREASE_PENCIL"],
		objects: GP,
	},
];

/// Grease Pencil edit: its own label, color and icon (“GP Edit” page).
pub const EDIT_GP: (&str, &str) = ("GP Edit", "#62C9D9");
const EDIT_GP_ICON: &str = "mode-gp-edit";

/// `tool_settings` attribute holding a mode's paint settings (`None`: no brush).
pub fn paint_attr(id: &str) -> Option<&'static str> {
	Some(match id {
		"SCULPT" => "sculpt",
		"VERTEX_PAINT" => "vertex_paint",
		"WEIGHT_PAINT" => "weight_paint",
		"TEXTURE_PAINT" => "image_paint",
		"SCULPT_CURVES" => "curves_sculpt",
		"PAINT_GREASE_PENCIL" => "gpencil_paint",
		"SCULPT_GREASE_PENCIL" => "gpencil_sculpt_paint",
		"WEIGHT_GREASE_PENCIL" => "gpencil_weight_paint",
		"VERTEX_GREASE_PENCIL" => "gpencil_vertex_paint",
		_ => return None,
	})
}

/// `mode.set` value for a saved mode: Grease Pencil edit is `EDIT` for Blender, but old
/// settings may hold the name of its page.
pub fn command_id(id: &str) -> &str {
	if id == "EDIT_GREASE_PENCIL" { "EDIT" } else { id }
}

pub fn by_id(id: &str) -> Option<&'static Mode> {
	let id = command_id(id);
	MODES.iter().find(|m| m.id == id)
}

/// The mode matching a `bpy.context.mode` value.
pub fn from_context(context: &str) -> Option<&'static Mode> {
	MODES.iter().find(|m| m.context.contains(&context))
}

impl Mode {
	/// Allowed with this active object (`None`: no active object).
	pub fn allowed(&self, object_type: Option<&str>) -> bool {
		match object_type {
			None => self.id == "OBJECT",
			Some(t) => self.objects.is_empty() || self.objects.contains(&t),
		}
	}

	fn is_edit_gp(&self, object_type: Option<&str>) -> bool {
		self.id == "EDIT" && object_type == Some("GREASEPENCIL")
	}

	/// Label and color, depending on the object or the current mode (GP Edit).
	pub fn look(&self, object_type: Option<&str>) -> (&'static str, &'static str) {
		if self.is_edit_gp(object_type) {
			EDIT_GP
		} else {
			(self.label, self.color)
		}
	}

	/// Name of the icon, depending on the object like `look`.
	pub fn icon(&self, object_type: Option<&str>) -> &'static str {
		if self.is_edit_gp(object_type) {
			EDIT_GP_ICON
		} else {
			self.icon
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn each_context_has_a_single_mode() {
		let mut seen = std::collections::HashSet::new();
		for mode in MODES {
			for c in mode.context {
				assert!(seen.insert(*c), "{c} duplicated");
			}
		}
		assert_eq!(from_context("EDIT_MESH").unwrap().id, "EDIT");
		assert_eq!(from_context("PAINT_WEIGHT").unwrap().id, "WEIGHT_PAINT");
		assert!(from_context("UNKNOWN").is_none());
		assert_eq!(by_id("EDIT_GREASE_PENCIL").unwrap().id, "EDIT", "old setting");
	}

	#[test]
	fn each_mode_has_its_icon() {
		for mode in MODES {
			assert!(crate::icons::by_name(mode.icon).is_some(), "{}", mode.icon);
		}
		let edit = by_id("EDIT").unwrap();
		assert!(crate::icons::by_name(edit.icon(Some("GREASEPENCIL"))).is_some());
		assert_ne!(edit.icon(Some("GREASEPENCIL")), edit.icon(Some("MESH")));
	}

	#[test]
	fn allowed_modes_depend_on_the_object() {
		let sculpt = by_id("SCULPT").unwrap();
		assert!(sculpt.allowed(Some("MESH")));
		assert!(!sculpt.allowed(Some("ARMATURE")));
		assert!(!sculpt.allowed(None));
		assert!(by_id("OBJECT").unwrap().allowed(None));
		assert_eq!(by_id("EDIT").unwrap().look(Some("GREASEPENCIL")).0, "GP Edit");
	}
}
