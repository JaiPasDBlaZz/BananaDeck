//! Automatic icons (#31): a key's icon is derived from its action.
//!
//! Approved catalog: “Automatic icons” sheet of the mockup (132 line paths in
//! 24×24, colored letters, view axis gizmo). Resolution, in order:
//! brush name (keywords) → exact operator or menu → operator family →
//! shortcut keys → initials.

mod catalog;

pub use catalog::{LABELS, PATHS};

/// Mockup colors.
pub const OPERATOR: &str = "#8AB6F7";
pub const KEY: &str = "#C9CCD3";
pub const UNKNOWN: &str = "#9A9DA5";
const AXIS_X: &str = "#F26B6B";
const AXIS_Y: &str = "#8FD14F";
const AXIS_Z: &str = "#5B97F7";

/// Numeric keypad view (axis gizmo).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
	Top,
	Front,
	Right,
	Bottom,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Glyph {
	/// Catalog path (name, SVG path).
	Path(&'static str, &'static str),
	/// Text instead of the icon (colored X, Shift…), as a big label.
	Letter(&'static str),
	/// Blender axis gizmo oriented by the view.
	Gizmo(View),
	/// Unknown action: its initials.
	Initials(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Icon {
	pub glyph: Glyph,
	pub color: &'static str,
}

impl Icon {
	fn path(name: &'static str, color: &'static str) -> Option<Self> {
		by_name(name).map(|d| Self {
			glyph: Glyph::Path(name, d),
			color,
		})
	}

	/// Catalog icon by its name.
	pub fn path_named(name: &'static str, color: &'static str) -> Option<Self> {
		Self::path(name, color)
	}

	pub fn name(&self) -> Option<&'static str> {
		match self.glyph {
			Glyph::Path(name, _) => Some(name),
			_ => None,
		}
	}

	/// SVG fragment of the icon, in a box of `size` px placed at (`x`, `y`), with the
	/// image of the icon pack in use if it has one.
	pub fn svg(&self, x: f32, y: f32, size: f32) -> String {
		self.svg_in(&crate::packs::active(), x, y, size)
	}

	/// The same, with the images of `pack`.
	pub fn svg_in(&self, pack: &crate::packs::Pack, x: f32, y: f32, size: f32) -> String {
		match &self.glyph {
			Glyph::Path(name, d) => match pack.icon(name) {
				Some(image) => image.fragment(x, y, size, size, self.color, false),
				None => format!(
					r#"<g transform="translate({x} {y}) scale({s})" fill="none" stroke="{c}" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="{d}"/></g>"#,
					s = size / 24.0,
					c = self.color
				),
			},
			Glyph::Gizmo(view) => gizmo(*view, x, y, size),
			Glyph::Letter(text) => text_svg(text, x, y, size, self.color, 0.75),
			Glyph::Initials(text) => text_svg(text, x, y, size, self.color, 0.62),
		}
	}
}

fn text_svg(text: &str, x: f32, y: f32, size: f32, color: &str, scale: f32) -> String {
	let font = (size * scale).round();
	format!(
		r#"<text x="{cx}" y="{base}" text-anchor="middle" font-family="Inter, 'Noto Sans', sans-serif" font-weight="700" font-size="{font}" fill="{color}">{text}</text>"#,
		cx = x + size / 2.0,
		base = y + size / 2.0 + font * 0.36,
		text = text.replace('&', "&amp;").replace('<', "&lt;")
	)
}

/// Axis in the screen plane: letter, color, direction.
type Axis = (&'static str, &'static str, f32, f32);

/// Axis gizmo: X red, Y green, Z blue; positive axis filled with its letter, negative
/// hollow; the axis facing the screen in the center (filled if it points to the viewer).
fn gizmo(view: View, x: f32, y: f32, size: f32) -> String {
	const R: &str = "#F2545B";
	const G: &str = "#8CD13F";
	const B: &str = "#3D8EF0";
	// (axis, color, dx, dy) in the screen plane, then the facing axis and its sign.
	let (plane, front): ([Axis; 2], (&str, &str, f32)) = match view {
		View::Top => ([("X", R, 1.0, 0.0), ("Y", G, 0.0, -1.0)], ("Z", B, 1.0)),
		View::Front => ([("X", R, 1.0, 0.0), ("Z", B, 0.0, -1.0)], ("Y", G, -1.0)),
		View::Right => ([("Y", G, 1.0, 0.0), ("Z", B, 0.0, -1.0)], ("X", R, 1.0)),
		View::Bottom => ([("X", R, 1.0, 0.0), ("Y", G, 0.0, 1.0)], ("Z", B, -1.0)),
	};
	let k = size / 34.0;
	let (cx, cy, r) = (x + 17.0 * k, y + 17.0 * k, 12.0 * k);
	let mut out = String::new();
	let dot = |px: f32, py: f32, d: f32, color: &str, filled: bool, letter: &str| {
		let mut s = format!(
			r#"<circle cx="{px}" cy="{py}" r="{rad}" fill="{fill}" stroke="{color}" stroke-width="{sw}"/>"#,
			rad = d * k / 2.0,
			fill = if filled { color } else { "rgba(14,15,18,.6)" },
			sw = 1.5 * k
		);
		if !letter.is_empty() {
			s += &format!(
				r##"<text x="{px}" y="{base}" text-anchor="middle" font-family="Inter, 'Noto Sans', sans-serif" font-weight="800" font-size="{f}" fill="#0E0F12">{letter}</text>"##,
				base = py + 2.6 * k,
				f = 7.5 * k
			);
		}
		s
	};
	for (_, color, dx, dy) in plane {
		out += &dot(cx - dx * r, cy - dy * r, 8.0, color, false, "");
	}
	for (_, color, dx, dy) in plane {
		out += &format!(
			r#"<line x1="{cx}" y1="{cy}" x2="{x2}" y2="{y2}" stroke="{color}" stroke-width="{w}" stroke-linecap="round"/>"#,
			x2 = cx + dx * r,
			y2 = cy + dy * r,
			w = 2.0 * k
		);
	}
	for (letter, color, dx, dy) in plane {
		out += &dot(cx + dx * r, cy + dy * r, 11.0, color, true, letter);
	}
	let (letter, color, sign) = front;
	out += &if sign > 0.0 {
		dot(cx, cy, 11.0, color, true, letter)
	} else {
		dot(cx, cy, 9.0, color, false, "")
	};
	out
}

/// Appearance settings shared by keys (#37), to flatten into an action's settings
/// (`#[serde(flatten)]`): forced icon (empty: automatic) and hidden detail.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Look {
	/// Name of a catalog icon; empty: the icon derived from the action.
	pub icon: String,
	/// Hides the small caption (shortcut, mode…).
	pub hide_detail: bool,
}

impl Look {
	/// The icon to draw: the forced one if it exists (in the automatic one's color),
	/// otherwise the automatic one.
	pub fn art(&self, auto: Option<Icon>, color: &'static str) -> Option<Icon> {
		let name = self.icon.trim();
		if name.is_empty() {
			return auto;
		}
		let color = auto.as_ref().map_or(color, |a| a.color);
		PATHS
			.iter()
			.find(|(n, _)| *n == name)
			.map(|(n, d)| Icon {
				glyph: Glyph::Path(n, d),
				color,
			})
			.or(auto)
	}

	/// The caption, unless it is hidden.
	pub fn detail<'a>(&self, detail: Option<&'a str>) -> Option<&'a str> {
		if self.hide_detail { None } else { detail }
	}
}

pub fn by_name(name: &str) -> Option<&'static str> {
	PATHS.iter().find(|(n, _)| *n == name).map(|(_, d)| *d)
}

/// Brush: keywords of its name, depending on the mode. `None`: no match.
pub fn for_brush(name: &str, mode: &str, color: &'static str) -> Option<Icon> {
	let n = name.to_lowercase();
	let has = |w: &str| n.contains(w);
	let gp = mode.contains("GREASE_PENCIL");
	let paint = matches!(mode, "WEIGHT_PAINT" | "VERTEX_PAINT" | "TEXTURE_PAINT");
	let icon = if gp {
		if has("eraser") {
			"eraser"
		} else if has("pencil") {
			"pencil"
		} else if has("pen") {
			"pen"
		} else if has("marker") {
			"marker"
		} else if has("airbrush") || has("air") {
			"air"
		} else if has("fill") {
			"bucket"
		} else if has("smooth") {
			"smooth"
		} else if has("blur") || has("soften") {
			"blur"
		} else if has("smear") {
			"smear"
		} else if has("tint") || has("paint") || has("draw") {
			"drop"
		} else {
			return None;
		}
	} else if paint {
		if has("mask") {
			"stencil"
		} else if has("blur") || has("soften") {
			"blur"
		} else if has("average") {
			"avg"
		} else if has("smear") {
			"smear"
		} else if has("clone") {
			"stamp"
		} else if has("fill") {
			"bucket"
		} else if has("paint") || has("draw") || has("airbrush") {
			"drop"
		} else {
			return None;
		}
	} else if has("clay") {
		"clay"
	} else if has("crease") {
		"crease"
	} else if has("inflate") || has("blob") {
		"inflate"
	} else if has("snake") {
		"snake"
	} else if has("grab") || has("elastic") || has("thumb") || has("pose") {
		"grab"
	} else if has("pinch") || has("magnify") {
		"pinch"
	} else if has("smooth") {
		"smooth"
	} else if has("scrape") || has("fill") {
		"scrape"
	} else if has("flatten") || has("plateau") || has("trim") {
		"flatten"
	} else if has("face set") {
		"facesets"
	} else if has("mask") {
		"mask"
	} else if has("layer") {
		"layer"
	} else if has("draw") || has("paint") {
		"draw"
	} else {
		return None;
	};
	Icon::path(icon, color)
}

/// Exact operator, then its family.
pub fn for_operator(idname: &str) -> Icon {
	let exact = match idname {
		"transform.translate" => Some("move"),
		"transform.rotate" => Some("rotate"),
		"transform.resize" => Some("scale"),
		"transform.mirror" => Some("mirror"),
		"object.duplicate_move" | "mesh.duplicate_move" => Some("dup"),
		"object.delete" | "mesh.delete" => Some("del"),
		"object.transform_apply" => Some("apply"),
		"object.origin_set" => Some("origin"),
		"view3d.view_selected" => Some("frame"),
		"view3d.view_all" => Some("frameall"),
		"view3d.toggle_xray" => Some("xray"),
		"view3d.localview" => Some("local"),
		"view3d.view_camera" => Some("cam"),
		"view3d.zoom" => Some("zin"),
		"view3d.select" => Some("select"),
		"view3d.select_box" => Some("selall"),
		"view3d.select_circle" => Some("circsel"),
		"screen.screen_full_area" => Some("full"),
		"mesh.loopcut" | "mesh.loopcut_slide" => Some("loopcut"),
		"mesh.bevel" => Some("bevel"),
		"mesh.inset" => Some("inset"),
		"mesh.knife_tool" => Some("knife"),
		"mesh.subdivide" | "grease_pencil.stroke_subdivide" => Some("subdiv"),
		"mesh.merge" => Some("merge"),
		"mesh.fill" | "mesh.fill_grid" => Some("fillf"),
		"mesh.separate" | "grease_pencil.separate" => Some("separate"),
		"mesh.mark_seam" => Some("seam"),
		"object.voxel_size_edit" => Some("voxel"),
		"object.voxel_remesh" | "object.quadriflow_remesh" => Some("remesh"),
		"paint.mask_flood_fill" => Some("invmask"),
		"gpencil.tool_wheel" => Some("wheel"),
		"gpencil.viewport_layer_nav_osd" => Some("layers"),
		"gpencil.straight_stroke" => Some("line"),
		"grease_pencil.join_selection" => Some("join"),
		"grease_pencil.set_stroke_type" => Some("curve"),
		"grease_pencil.layer_add" => Some("newlayer"),
		"grease_pencil.layer_merge" => Some("lmerge"),
		"grease_pencil.dissolve" => Some("dissolve"),
		"grease_pencil.stroke_simplify" => Some("simplify"),
		"grease_pencil.stroke_smooth" => Some("smooth"),
		"grease_pencil.cyclical_set" => Some("cyclic"),
		"grease_pencil.stroke_material_set" => Some("palette"),
		"pose.copy" => Some("copy"),
		"pose.paste" => Some("paste"),
		"pose.select_mirror" => Some("bone"),
		"pose.select_hierarchy" => Some("hier"),
		"pose.hide" => Some("hide"),
		"pose.reveal" => Some("local"),
		"pose.transforms_clear" | "pose.loc_clear" | "pose.rot_clear" | "pose.scale_clear" => Some("reset"),
		"paint.weight_gradient" => Some("grad"),
		"paint.weight_sample" | "paint.sample_color" => Some("pick"),
		"object.vertex_group_normalize_all" => Some("norm"),
		"paint.vertex_color_set" => Some("bucket"),
		"node.group_make" => Some("ngroup"),
		"node.group_ungroup" => Some("nungroup"),
		"node.join" => Some("nframe"),
		"node.mute_toggle" => Some("mute"),
		"node.link_viewer" => Some("local"),
		"uv.unwrap" => Some("unwrap"),
		"uv.smart_project" => Some("smartuv"),
		"uv.pack_islands" => Some("pack"),
		"object.join" => Some("joinobj"),
		"object.parent_set" => Some("parent"),
		"object.shade_smooth" => Some("solid"),
		"object.subdivision_set" => Some("modsub"),
		"object.mode_set" => Some("pie"),
		"screen.animation_play" => Some("play"),
		"screen.frame_offset" => Some("fnext"),
		"screen.frame_jump" => Some("jend"),
		"screen.keyframe_jump" => Some("knext"),
		"anim.keyframe_insert" | "anim.keyframe_insert_menu" => Some("key"),
		"anim.keyframe_delete" | "anim.keyframe_delete_v3d" => Some("kdel"),
		"render.render" => Some("render"),
		"wm.save_mainfile" => Some("save"),
		"wm.open_mainfile" => Some("open"),
		"wm.search_menu" | "wm.search_operator" => Some("search"),
		"ed.undo" => Some("undo"),
		"ed.redo" => Some("redo"),
		"wm.radial_control" => Some("size"),
		"wm.tool_set_by_id" => Some("select"),
		_ => None,
	};
	if let Some(icon) = exact.and_then(|n| Icon::path(n, OPERATOR)) {
		return icon;
	}
	if idname.starts_with("mesh.extrude") || idname.starts_with("grease_pencil.extrude") {
		return Icon::path("extrude", OPERATOR).unwrap();
	}
	let family = idname.split('.').next().unwrap_or_default();
	let by_family = match family {
		"transform" => Some("move"),
		"view3d" => Some("frame"),
		"object" | "mesh" | "curve" | "curves" => Some("cube"),
		"sculpt" => Some("draw"),
		"paint" => Some("drop"),
		"gpencil" | "grease_pencil" => Some("pen"),
		"pose" | "armature" => Some("bone"),
		"node" => Some("node"),
		"uv" => Some("unwrap"),
		"anim" | "action" | "graph" => Some("key"),
		"screen" => Some("full"),
		"render" => Some("render"),
		_ => None,
	};
	by_family
		.and_then(|n| Icon::path(n, OPERATOR))
		.unwrap_or_else(|| initials_of(idname))
}

/// Name Blender shows for the operators whose identifier reads badly on a key
/// (`transform.translate` is “Move”). `None`: the identifier is clear enough.
pub fn operator_name(idname: &str) -> Option<&'static str> {
	Some(match idname {
		"transform.translate" => "Move",
		"transform.resize" => "Scale",
		"object.duplicate_move" | "mesh.duplicate_move" => "Duplicate",
		"object.transform_apply" => "Apply",
		"object.origin_set" => "Origin",
		"object.voxel_size_edit" => "Voxel size",
		"object.voxel_remesh" => "Remesh",
		"object.parent_set" => "Parent",
		"object.mode_set" => "Mode",
		"mesh.loopcut" | "mesh.loopcut_slide" => "Loop cut",
		"mesh.knife_tool" => "Knife",
		"mesh.extrude_region_move" | "mesh.extrude_context_move" => "Extrude",
		"mesh.fill_grid" => "Grid fill",
		"view3d.toggle_xray" => "X-ray",
		"view3d.view_selected" => "Frame",
		"view3d.view_all" => "Frame all",
		"view3d.view_camera" => "Camera",
		"view3d.localview" => "Local view",
		"screen.screen_full_area" => "Maximize",
		"screen.animation_play" => "Play",
		"gpencil.straight_stroke" => "Straight",
		"gpencil.viewport_layer_nav_osd" => "Nav Layer",
		"node.group_make" => "Group",
		"node.group_ungroup" => "Ungroup",
		"node.mute_toggle" => "Mute",
		"node.link_viewer" => "Viewer",
		"uv.smart_project" => "Smart UV",
		"anim.keyframe_insert" | "anim.keyframe_insert_menu" => "Keyframe",
		"anim.keyframe_delete" | "anim.keyframe_delete_v3d" => "Delete key",
		"wm.save_mainfile" => "Save",
		"wm.open_mainfile" => "Open",
		"wm.search_menu" | "wm.search_operator" => "Search",
		_ => return None,
	})
}

/// Menu: a few known menus, pie menus, otherwise the menu icon.
pub fn for_menu(id: &str) -> Icon {
	let name = match id {
		"VIEW3D_MT_add" => "add",
		"VIEW3D_MT_mesh_add" => "addmesh",
		"NODE_MT_add" => "node",
		_ if id.ends_with("_pie") || id.contains("_PIE_") => "pie",
		_ => "menu",
	};
	Icon::path(name, OPERATOR).unwrap()
}

/// Tool (`builtin.*`).
pub fn for_tool(id: &str) -> Icon {
	let t = id.trim_start_matches("builtin.").trim_start_matches("builtin_brush.");
	let name = match t {
		"move" | "grab" => "move",
		"rotate" => "rotate",
		"scale" | "scale_cage" => "scale",
		"transform" => "move",
		"cursor" => "origin",
		"measure" => "line",
		"annotate" | "annotate_line" => "pen",
		"extrude_region" | "extrude_along_normals" | "extrude_individual" | "extrude_to_cursor" => "extrude",
		"inset_faces" => "inset",
		"bevel" => "bevel",
		"loop_cut" | "loop_cut_and_slide" | "offset_edge_loop_cut" => "loopcut",
		"knife" | "bisect" => "knife",
		"smooth" | "randomize" => "smooth",
		"shear" | "to_sphere" | "shrink_fatten" | "push_pull" => "scale",
		"poly_build" => "poly",
		"spin" => "rotate",
		"rip_region" | "rip_edge" => "separate",
		"box_mask" | "lasso_mask" | "line_mask" | "polyline_mask" => "mask",
		"box_face_set" | "lasso_face_set" => "facesets",
		"mesh_filter" | "cloth_filter" | "color_filter" => "smooth",
		"edit_face_set" => "facesets",
		"eyedropper" | "sample" => "pick",
		"gradient" => "grad",
		_ if t.starts_with("select") => "select",
		_ => "select",
	};
	Icon::path(name, OPERATOR).unwrap()
}

/// Shortcut: a few known Blender combinations. `key`: Blender name (`Z`,
/// `NUMPAD_7`…); `mode`: the shortcut's mode if known.
pub fn for_shortcut(key: &str, ctrl: bool, shift: bool, alt: bool, oskey: bool, mode: &str) -> Option<Icon> {
	let k = key.trim().to_uppercase();
	let plain = !ctrl && !shift && !alt && !oskey;
	let letter = |text: &'static str, color: &'static str| {
		Some(Icon {
			glyph: Glyph::Letter(text),
			color,
		})
	};
	let gizmo = |view| {
		Some(Icon {
			glyph: Glyph::Gizmo(view),
			color: KEY,
		})
	};
	let name = match (k.as_str(), ctrl, shift, alt) {
		("X", false, false, false) if plain => return letter("X", AXIS_X),
		("Y", false, false, false) if plain => return letter("Y", AXIS_Y),
		("Z", false, false, false) if plain => return letter("Z", AXIS_Z),
		("LEFT_SHIFT" | "RIGHT_SHIFT", ..) => return letter("Shift", "#E6E7EA"),
		("LEFT_CTRL" | "RIGHT_CTRL", ..) => return letter("Ctrl", "#E6E7EA"),
		("LEFT_ALT" | "RIGHT_ALT", ..) => return letter("Alt", "#E6E7EA"),
		("NUMPAD_7", false, false, false) => return gizmo(View::Top),
		("NUMPAD_1", false, false, false) => return gizmo(View::Front),
		("NUMPAD_3", false, false, false) => return gizmo(View::Right),
		("NUMPAD_9", false, false, false) | ("NUMPAD_7", true, false, false) => return gizmo(View::Bottom),
		("ESC", ..) => "esc",
		("DEL" | "X", false, false, false) => "del",
		("NUMPAD_PLUS", ..) => "zin",
		("NUMPAD_MINUS", ..) => "zout",
		("NUMPAD_0", ..) => "cam",
		("NUMPAD_SLASH", ..) => "local",
		("NUMPAD_PERIOD", ..) => "frame",
		("HOME", ..) => "frameall",
		("S", true, false, false) => "save",
		("O", true, false, false) => "open",
		("Z", true, false, false) => "undo",
		("Z", true, true, false) | ("Y", true, false, false) => "redo",
		("I", true, false, false) if mode == "SCULPT" => "invmask",
		("I", true, false, false) => "sync",
		("M", false, false, true) => "clearmask",
		("SPACE", true, true, false) => "playrev",
		("SPACE", ..) => "play",
		("LEFT_ARROW", _, true, _) => "jstart",
		("RIGHT_ARROW", _, true, _) => "jend",
		("LEFT_ARROW", ..) => "fprev",
		("RIGHT_ARROW", ..) => "fnext",
		("DOWN_ARROW", ..) => "kprev",
		("UP_ARROW", ..) => "knext",
		("I", false, false, true) => "kdel",
		("I", false, false, false) => "key",
		("F3", ..) => "search",
		("F12", ..) => "render",
		("H", false, false, true) => "local",
		("H", ..) => "hide",
		("C", true, false, false) => "copy",
		("V", true, false, false) => "paste",
		("A", false, false, true) => "desel",
		("A" | "B", false, false, false) => "selall",
		("C", false, false, false) => "circsel",
		("TAB", true, false, false) => "pie",
		("G" | "R" | "S", false, false, true) => "reset",
		("G", false, false, false) => "move",
		("R", false, false, false) => "rotate",
		("S", false, false, false) => "scale",
		("D", false, true, false) => "dup",
		("A", false, true, false) => "add",
		("E", false, false, false) => "extrude",
		("K", false, false, false) => "knife",
		("M", false, false, false) => "merge",
		("F", false, false, false) => "size",
		("F", false, true, false) => "strength",
		_ => return None,
	};
	Icon::path(name, KEY)
}

/// Initials: “view3d.snap” → “VS”, “Bevel” → “BE”.
pub fn initials(text: &str) -> String {
	let words: Vec<&str> = text
		.split(|c: char| !c.is_alphanumeric())
		.filter(|w| !w.is_empty())
		.collect();
	let s: String = match words.as_slice() {
		[] => "?".into(),
		[one] => one.chars().take(2).collect(),
		[first, second, ..] => first.chars().take(1).chain(second.chars().take(1)).collect(),
	};
	s.to_uppercase()
}

fn initials_of(idname: &str) -> Icon {
	Icon {
		glyph: Glyph::Initials(initials(idname)),
		color: UNKNOWN,
	}
}

pub fn label(name: &str) -> &str {
	LABELS.iter().find(|(n, _)| *n == name).map_or(name, |(_, l)| l)
}

#[cfg(test)]
mod tests {
	use super::*;

	fn name(icon: Option<Icon>) -> Option<&'static str> {
		icon.and_then(|i| i.name())
	}

	#[test]
	fn all_used_paths_exist() {
		for n in [
			"extrude", "pie", "menu", "addmesh", "node", "select", "size", "strength", "cube", "drop", "bone",
		] {
			assert!(by_name(n).is_some(), "{n}");
		}
	}

	#[test]
	fn brushes_by_keywords() {
		let c = "#F08A66";
		assert_eq!(name(for_brush("Clay Strips", "SCULPT", c)), Some("clay"));
		assert_eq!(name(for_brush("Crease Sharp", "SCULPT", c)), Some("crease"));
		assert_eq!(name(for_brush("Inflate/Deflate", "SCULPT", c)), Some("inflate"));
		assert_eq!(name(for_brush("Pinch/Magnify", "SCULPT", c)), Some("pinch"));
		assert_eq!(name(for_brush("Scrape/Fill", "SCULPT", c)), Some("scrape"));
		assert_eq!(name(for_brush("Draw", "SCULPT", c)), Some("draw"));
		assert_eq!(name(for_brush("Ink Pen Rough", "PAINT_GREASE_PENCIL", c)), Some("pen"));
		assert_eq!(name(for_brush("Pencil", "PAINT_GREASE_PENCIL", c)), Some("pencil"));
		assert_eq!(name(for_brush("Eraser Soft", "PAINT_GREASE_PENCIL", c)), Some("eraser"));
		assert_eq!(name(for_brush("Fill", "PAINT_GREASE_PENCIL", c)), Some("bucket"));
		assert_eq!(name(for_brush("Average", "WEIGHT_PAINT", c)), Some("avg"));
		assert_eq!(for_brush("Zorglub", "SCULPT", c), None);
	}

	#[test]
	fn exact_operators_then_family_then_initials() {
		assert_eq!(for_operator("mesh.bevel").name(), Some("bevel"));
		assert_eq!(for_operator("mesh.extrude_region_move").name(), Some("extrude"));
		assert_eq!(for_operator("mesh.poke").name(), Some("cube"));
		assert_eq!(for_operator("view3d.snap_cursor_to_center").name(), Some("frame"));
		assert_eq!(for_operator("bcb.toggle_overlay").glyph, Glyph::Initials("BT".into()));
		assert_eq!(for_menu("VIEW3D_MT_sculpt_mask_edit_pie").name(), Some("pie"));
		assert_eq!(for_menu("VIEW3D_MT_add").name(), Some("add"));
		assert_eq!(for_tool("builtin.move").name(), Some("move"));
	}

	#[test]
	fn shortcuts() {
		let s = |k: &str, c, sh, a| for_shortcut(k, c, sh, a, false, "");
		assert_eq!(name(s("S", true, false, false)), Some("save"));
		assert_eq!(name(s("Z", true, true, false)), Some("redo"));
		assert_eq!(name(s("ESC", false, false, false)), Some("esc"));
		assert_eq!(s("X", false, false, false).unwrap().glyph, Glyph::Letter("X"));
		assert_eq!(
			s("NUMPAD_7", false, false, false).unwrap().glyph,
			Glyph::Gizmo(View::Top)
		);
		assert_eq!(
			name(for_shortcut("I", true, false, false, false, "SCULPT")),
			Some("invmask")
		);
		assert_eq!(name(s("I", true, false, false)), Some("sync"));
		assert_eq!(s("Q", true, true, true), None);
	}

	#[test]
	fn forced_then_automatic_icon() {
		let auto = Some(for_operator("mesh.bevel"));
		let forced = Look {
			icon: "knife".into(),
			..Default::default()
		};
		assert_eq!(forced.art(auto.clone(), KEY).unwrap().name(), Some("knife"));
		assert_eq!(forced.art(auto.clone(), KEY).unwrap().color, OPERATOR);
		assert_eq!(Look::default().art(auto.clone(), KEY).unwrap().name(), Some("bevel"));
		let unknown = Look {
			icon: "does_not_exist".into(),
			..Default::default()
		};
		assert_eq!(unknown.art(auto, KEY).unwrap().name(), Some("bevel"));
		let hidden = Look {
			hide_detail: true,
			..Default::default()
		};
		assert_eq!(hidden.detail(Some("Ctrl S")), None);
	}

	#[test]
	fn each_icon_has_its_name() {
		for (name, _) in PATHS {
			assert_ne!(label(name), *name, "{name} without a label");
		}
	}

	#[test]
	fn one_drawing_per_icon() {
		// Mode keys may share the drawing of the thing they edit.
		let icons: Vec<_> = PATHS.iter().filter(|(n, _)| !n.starts_with("mode-")).collect();
		for (i, (name, path)) in icons.iter().enumerate() {
			let twin = icons[..i].iter().find(|(_, p)| p == path);
			assert_eq!(twin.map(|(n, _)| n), None, "same drawing as {name}");
		}
	}

	#[test]
	fn initials_of_names() {
		assert_eq!(initials("view3d.snap"), "VS");
		assert_eq!(initials("Bevel"), "BE");
		assert_eq!(initials(""), "?");
	}

	#[test]
	fn valid_gizmo_and_svg() {
		for view in [View::Top, View::Front, View::Right, View::Bottom] {
			let svg = Icon {
				glyph: Glyph::Gizmo(view),
				color: KEY,
			}
			.svg(0.0, 0.0, 42.0);
			assert!(svg.matches("<circle").count() == 5, "{view:?}");
		}
	}
}
