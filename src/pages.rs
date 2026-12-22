//! Page switching from the Blender context: the mode picks the page, unless the editor
//! under the mouse (`area.ui_type`) has a page of its own. In Sculpt mode, the mask tools
//! have their page too (`SCULPT_MASK`): it comes once a mask tool has been active for a
//! moment, and stays until the Back key of that page is pressed (`leave_mask`). Pure part.
//!
//! Convention of the “Blender” profile (taken over from the old plugin, and from the
//! existing OpenDeck profiles `Blender/0 Object` … `Blender/8 GP Edit`): page 0 Object,
//! 1 Edit, 2 Sculpt, 3 Pose, 4 Weight, 5 Vertex, 6 Texture, 7 GP Draw, 8 GP Edit,
//! 9 GP Sculpt, 10 GP Vertex, 11 GP Weight, 12 Particles; editor pages from 13
//! (13 Geometry Nodes … 34 Preferences, 35 to 39 Dope Sheet modes, see `EDITORS`);
//! 40 Sculpt Mask.

use std::collections::HashMap;

pub const PATH_MODE: &str = "mode";
pub const PATH_EDITOR: &str = "area.ui_type";
/// Sub-mode of the hovered editor (Dope Sheet: Action, Shape Key…).
pub const PATH_SPACE_MODE: &str = "space_data.ui_mode";
/// Editors whose sub-mode (`space_data.ui_mode`) picks a page: key `<ui_type>/<ui_mode>`.
const EDITORS_WITH_MODES: &[&str] = &["DOPESHEET"];
/// The 3D viewport always follows the mode.
pub const VIEW_3D: &str = "VIEW_3D";
/// Active tool of the 3D viewport in the current mode.
pub const PATH_TOOL: &str = "workspace.tools.from_space_view3d_mode(mode).idname";
/// Group of the Sculpt page shown while a mask tool is active; without a page, the Sculpt
/// page stays.
pub const SCULPT_MASK: &str = "SCULPT/MASK";
/// Type of the active Sculpt brush (`MASK`, `DRAW`…).
pub const PATH_BRUSH_TYPE: &str = "tool_settings.sculpt.brush.sculpt_brush_type";
/// Asset reference of the active Sculpt brush: library type, library, brush.
pub const PATHS_BRUSH: [&str; 3] = [
	"tool_settings.sculpt.brush_asset_reference.asset_library_type",
	"tool_settings.sculpt.brush_asset_reference.asset_library_identifier",
	"tool_settings.sculpt.brush_asset_reference.relative_asset_identifier",
];
/// Tool of the Sculpt brushes that have no tool of their own.
pub const BRUSH_TOOL: &str = "builtin.brush";
/// Sculpt tools that show the mask page. Blender picks `builtin_brush.mask` itself when a
/// mask brush is activated, and `BRUSH_TOOL` then brings the previous brush back. The
/// Bbrush add-on only has these tools while Ctrl is held, and adds two of its own; with
/// it, a mask brush stays on `BRUSH_TOOL` (see `masking`).
const MASK_TOOLS: &[&str] = &[
	"builtin_brush.mask",
	"builtin.box_mask",
	"builtin.lasso_mask",
	"builtin.line_mask",
	"builtin.polyline_mask",
	"builtin.mask_by_color",
	"bbrush.circular_mask",
	"bbrush.ellipse_mask",
];
const MASK_BRUSH: &str = "MASK";

/// Mode groups that each have their page, with their default page, in settings
/// order (#38). Keys: `mode.set` vocabulary (except GP, specific to `context.mode`), and
/// `<mode>/<tools>` for the page of some tools of a mode (`SCULPT_MASK`).
pub const GROUPS: &[(&str, u32)] = &[
	("OBJECT", 0),
	("EDIT", 1),
	("SCULPT", 2),
	(SCULPT_MASK, 40),
	("POSE", 3),
	("WEIGHT_PAINT", 4),
	("VERTEX_PAINT", 5),
	("TEXTURE_PAINT", 6),
	("PAINT_GREASE_PENCIL", 7),
	("EDIT_GREASE_PENCIL", 8),
	("SCULPT_GREASE_PENCIL", 9),
	("VERTEX_GREASE_PENCIL", 10),
	("WEIGHT_GREASE_PENCIL", 11),
	("PARTICLE_EDIT", 12),
];

/// Editors that can have their own page (`area.ui_type`, label, default page), in
/// settings order. The 3D viewport is not listed: it always follows the mode.
/// Pages 0 to 12 are the modes' pages, so editor pages start at 13: one page each.
pub const EDITORS: &[(&str, &str, Option<u32>)] = &[
	("GeometryNodeTree", "Geometry Nodes", Some(13)),
	("ShaderNodeTree", "Shader Editor", Some(14)),
	("CompositorNodeTree", "Compositor", Some(15)),
	("TextureNodeTree", "Texture Nodes", Some(16)),
	("IMAGE_EDITOR", "Image Editor", Some(17)),
	("UV", "UV Editor", Some(18)),
	("SEQUENCE_EDITOR", "Video Sequencer", Some(19)),
	("CLIP_EDITOR", "Movie Clip", Some(20)),
	("DOPESHEET", "Dope Sheet", Some(21)),
	("DOPESHEET/ACTION", "Dope Sheet: Action Editor", Some(35)),
	("DOPESHEET/SHAPEKEY", "Dope Sheet: Shape Key Editor", Some(36)),
	("DOPESHEET/GPENCIL", "Dope Sheet: Grease Pencil", Some(37)),
	("DOPESHEET/MASK", "Dope Sheet: Mask", Some(38)),
	("DOPESHEET/CACHEFILE", "Dope Sheet: Cache File", Some(39)),
	("TIMELINE", "Timeline", Some(22)),
	("FCURVES", "Graph Editor", Some(23)),
	("DRIVERS", "Drivers", Some(24)),
	("NLA_EDITOR", "NLA", Some(25)),
	("TEXT_EDITOR", "Text Editor", Some(26)),
	("CONSOLE", "Python Console", Some(27)),
	("INFO", "Info", Some(28)),
	("OUTLINER", "Outliner", Some(29)),
	("PROPERTIES", "Properties", Some(30)),
	("FILES", "File Browser", Some(31)),
	("ASSETS", "Asset Browser", Some(32)),
	("SPREADSHEET", "Spreadsheet", Some(33)),
	("PREFERENCES", "Preferences", Some(34)),
];

/// Default page of an editor (`area.ui_type`); `None`: it follows the mode.
pub fn page_for_editor(ui_type: &str) -> Option<u32> {
	EDITORS
		.iter()
		.find(|(e, _, _)| *e == ui_type)
		.and_then(|(_, _, page)| *page)
}

/// Group of a mode (`bpy.context.mode`).
pub fn group(context: &str) -> Option<&'static str> {
	Some(match context {
		"OBJECT" => "OBJECT",
		"PAINT_GREASE_PENCIL" | "PAINT_GPENCIL" => "PAINT_GREASE_PENCIL",
		"EDIT_GREASE_PENCIL" | "EDIT_GPENCIL" => "EDIT_GREASE_PENCIL",
		"SCULPT_GREASE_PENCIL" | "SCULPT_GPENCIL" => "SCULPT_GREASE_PENCIL",
		"VERTEX_GREASE_PENCIL" | "VERTEX_GPENCIL" => "VERTEX_GREASE_PENCIL",
		"WEIGHT_GREASE_PENCIL" | "WEIGHT_GPENCIL" => "WEIGHT_GREASE_PENCIL",
		c if c.starts_with("EDIT_") => "EDIT",
		"SCULPT" | "SCULPT_CURVES" => "SCULPT",
		"POSE" => "POSE",
		"PAINT_WEIGHT" => "WEIGHT_PAINT",
		"PAINT_VERTEX" => "VERTEX_PAINT",
		"PAINT_TEXTURE" => "TEXTURE_PAINT",
		"PARTICLE" => "PARTICLE_EDIT",
		_ => return None,
	})
}

/// Default page of a mode (`bpy.context.mode`).
pub fn page_for_mode(context: &str) -> Option<u32> {
	let group = group(context)?;
	GROUPS.iter().find(|(g, _)| *g == group).map(|(_, page)| *page)
}

#[derive(Clone, Debug)]
pub struct Config {
	pub enabled: bool,
	/// Editors under the mouse pick their page too; off: only the mode does.
	pub follow_editors: bool,
	/// Profile name (Elgato) or profile folder name (OpenDeck).
	pub profile: String,
	/// Page chosen for an editor (`EDITORS`); `None`: this editor follows the mode.
	/// Missing: the editor's default page.
	pub editors: HashMap<String, Option<u32>>,
	/// Page chosen for a mode group (`GROUPS`); `None`: this mode does not change
	/// pages. Missing: the default page.
	pub modes: HashMap<String, Option<u32>>,
}

impl Config {
	/// Page of a mode (`bpy.context.mode`) according to the settings.
	pub fn page_for_mode(&self, context: &str) -> Option<u32> {
		match group(context).and_then(|g| self.modes.get(g)) {
			Some(choice) => *choice,
			None => page_for_mode(context),
		}
	}

	/// Page of a group of `GROUPS` according to the settings.
	pub fn page_for_group(&self, group: &str) -> Option<u32> {
		match self.modes.get(group) {
			Some(choice) => *choice,
			None => GROUPS.iter().find(|(g, _)| *g == group).map(|(_, page)| *page),
		}
	}

	/// Page of an editor (`area.ui_type`) according to the settings.
	pub fn page_for_editor(&self, ui_type: &str) -> Option<u32> {
		match self.editors.get(ui_type) {
			Some(choice) => *choice,
			None => page_for_editor(ui_type),
		}
	}
}

impl Default for Config {
	fn default() -> Self {
		Self {
			enabled: true,
			follow_editors: true,
			profile: "Blender".into(),
			editors: HashMap::new(),
			modes: HashMap::new(),
		}
	}
}

/// What to do after a change.
#[derive(Debug, PartialEq, Eq)]
pub enum Decision {
	Nothing,
	/// Switch right away.
	Now(u32),
	/// Switch once the mouse has settled (editor change only).
	Settle(u32),
	/// Switch if the mask tool is still active after a moment: a tool that only passes
	/// (Ctrl+Z with the Bbrush add-on, where Ctrl brings the mask tools) shows nothing.
	Hold(u32),
}

/// A brush asset, as `brush.activate` takes it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Brush {
	pub library_type: String,
	pub library_identifier: String,
	pub identifier: String,
}

/// What Blender has to do when the mask page is left (`Pages::leave_mask`).
#[derive(Debug, PartialEq, Eq)]
pub enum Leave {
	/// No mask tool is active: nothing.
	Nothing,
	/// Pick `BRUSH_TOOL`: Blender brings back the brush used before the mask tool.
	Tool,
	/// A mask brush is on `BRUSH_TOOL`: activate the brush used before it (`None`: unknown).
	Brush(Option<Brush>),
}

#[derive(Default)]
pub struct Pages {
	pub config: Config,
	mode: Option<String>,
	editor: Option<String>,
	/// Sub-mode of the hovered editor (`space_data.ui_mode`), if it has one.
	space_mode: Option<String>,
	/// Active tool of the 3D viewport (`PATH_TOOL`), if the mode has one.
	tool: Option<String>,
	/// Type of the active Sculpt brush (`PATH_BRUSH_TYPE`).
	brush_type: Option<String>,
	/// Last Sculpt brush that was not a mask brush: the one to go back to.
	last_brush: Option<Brush>,
	/// The mask page was shown: it stays, whatever the tool, until `leave_mask` or
	/// another mode.
	mask_held: bool,
	/// The mask page was left while a mask tool was still active: that tool does not
	/// bring it back.
	mask_left: bool,
	/// Last requested page (a single switch per actual change).
	shown: Option<u32>,
	/// Page waiting for the mouse to settle, with the number of that wait.
	waiting: Option<(u32, u64)>,
	waits: u64,
}

impl Pages {
	pub fn new(config: Config) -> Self {
		Self {
			config,
			..Default::default()
		}
	}

	/// Page wanted for the current context.
	pub fn target(&self) -> Option<u32> {
		let editor = self.editor.as_deref().filter(|_| self.config.follow_editors);
		if let Some(editor) = editor.filter(|e| *e != VIEW_3D) {
			// Editor sub-mode first (“DOPESHEET/ACTION”), then the editor itself.
			let sub = self
				.space_mode
				.as_deref()
				.filter(|_| EDITORS_WITH_MODES.contains(&editor))
				.and_then(|m| self.config.page_for_editor(&format!("{editor}/{m}")));
			if let Some(page) = sub.or_else(|| self.config.page_for_editor(editor)) {
				return Some(page);
			}
		}
		self.mask_page()
			.or_else(|| self.config.page_for_mode(self.mode.as_deref()?))
	}

	/// A mask tool is active in Sculpt mode: one of `MASK_TOOLS`, or a mask brush on the
	/// brush tool.
	fn masking(&self) -> bool {
		self.mode.as_deref() == Some("SCULPT")
			&& match self.tool.as_deref() {
				Some(BRUSH_TOOL) => self.brush_type.as_deref() == Some(MASK_BRUSH),
				Some(tool) => MASK_TOOLS.contains(&tool),
				None => false,
			}
	}

	/// The mask page, when it is the one to show in the 3D viewport.
	fn mask_page(&self) -> Option<u32> {
		let wanted = self.mask_held || (self.masking() && !self.mask_left);
		(wanted && self.mode.as_deref() == Some("SCULPT"))
			.then(|| self.config.page_for_group(SCULPT_MASK))
			.flatten()
	}

	/// New active tool (`None`: the mode has none) and Sculpt brush: its type, and its
	/// asset when known. The page follows at the next `update`.
	pub fn set_tool(&mut self, tool: Option<&str>, brush_type: Option<&str>, brush: Option<Brush>) {
		self.tool = tool.map(str::to_owned);
		self.brush_type = brush_type.map(str::to_owned);
		if brush_type.is_some_and(|t| t != MASK_BRUSH)
			&& let Some(brush) = brush.filter(|b| !b.identifier.is_empty())
		{
			self.last_brush = Some(brush);
		}
	}

	/// The Back key of the mask page was pressed: the page is left, and stays away until a
	/// mask tool is picked again. Returns what Blender has to do, `None` when the mask page
	/// is not the one wanted.
	pub fn leave_mask(&mut self) -> Option<Leave> {
		self.mask_page()?;
		let leave = match (self.masking(), self.tool.as_deref()) {
			(false, _) => Leave::Nothing,
			(true, Some(BRUSH_TOOL)) => Leave::Brush(self.last_brush.clone()),
			(true, _) => Leave::Tool,
		};
		self.mask_held = false;
		self.mask_left = self.masking();
		Some(leave)
	}

	/// New mode and/or editor values (`None`: unchanged).
	pub fn update(&mut self, mode: Option<&str>, editor: Option<&str>) -> Decision {
		self.update_with_space_mode(mode, editor, None)
	}

	/// Same, with the editor sub-mode: `None` unchanged, `Some(None)` the editor has none.
	pub fn update_with_space_mode(
		&mut self,
		mode: Option<&str>,
		editor: Option<&str>,
		space_mode: Option<Option<&str>>,
	) -> Decision {
		let space_mode_changed = space_mode.is_some_and(|m| self.space_mode.as_deref() != m);
		if let Some(m) = space_mode {
			self.space_mode = m.map(str::to_owned);
		}
		let editor_changed = space_mode_changed || editor.is_some_and(|e| self.editor.as_deref() != Some(e));
		let mode_changed = mode.is_some_and(|m| self.mode.as_deref() != Some(m));
		if let Some(mode) = mode {
			self.mode = Some(mode.to_owned());
		}
		if let Some(editor) = editor {
			self.editor = Some(editor.to_owned());
		}
		let waiting = self.waiting.take();
		if !self.masking() {
			self.mask_left = false;
		}
		if self.mode.as_deref() != Some("SCULPT") || self.config.page_for_group(SCULPT_MASK).is_none() {
			self.mask_held = false;
		}
		if !self.config.enabled {
			return Decision::Nothing;
		}
		match self.target() {
			Some(page) if Some(page) != self.shown => {
				if !mode_changed && waiting.is_some_and(|(p, _)| p == page) {
					// Same values received again (full state after a `watch`): the wait goes on.
					self.waiting = waiting;
					Decision::Nothing
				} else if !self.mask_held && self.mask_page() == Some(page) {
					self.waits += 1;
					self.waiting = Some((page, self.waits));
					Decision::Hold(page)
				} else if editor_changed && !mode_changed {
					self.waits += 1;
					self.waiting = Some((page, self.waits));
					Decision::Settle(page)
				} else {
					Decision::Now(page)
				}
			}
			_ => Decision::Nothing,
		}
	}

	/// Number of the current wait, to give back to `settled`.
	pub fn wait(&self) -> u64 {
		self.waits
	}

	/// The mouse settled: the page of wait number `wait` is requested, unless the context
	/// changed since.
	pub fn settled(&mut self, wait: u64) -> bool {
		match self.waiting {
			Some((page, number)) if number == wait => {
				// The mask tool stayed: its page stays too.
				self.mask_held |= self.mask_page() == Some(page);
				self.shown(page);
				true
			}
			_ => false,
		}
	}

	/// Page to show on every deck now; `None`: no switching.
	pub fn wanted(&self) -> Option<u32> {
		self.shown.filter(|_| self.config.enabled)
	}

	/// The page was requested from the host.
	pub fn shown(&mut self, page: u32) {
		self.shown = Some(page);
		self.waiting = None;
	}

	/// Blender lost, or settings changed: the next page will be requested again.
	pub fn forget(&mut self) {
		self.shown = None;
		self.waiting = None;
	}
}

/// OpenDeck profile of page `page`: file `<profile>/<page>.json` or
/// `<profile>/<page> <label>.json` among `names` (names without extension).
pub fn opendeck_profile(profile: &str, page: u32, names: &[String]) -> Option<String> {
	let wanted = page.to_string();
	let mut sorted: Vec<&String> = names.iter().collect();
	sorted.sort();
	let found = sorted.iter().find(|n| **n == &wanted).or_else(|| {
		sorted.iter().find(|n| {
			n.strip_prefix(&wanted)
				.is_some_and(|rest| rest.starts_with([' ', '_', '-']))
		})
	})?;
	Some(format!("{profile}/{found}"))
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn mode_pages() {
		assert_eq!(page_for_mode("OBJECT"), Some(0));
		assert_eq!(page_for_mode("EDIT_MESH"), Some(1));
		assert_eq!(page_for_mode("EDIT_ARMATURE"), Some(1));
		assert_eq!(page_for_mode("EDIT_GREASE_PENCIL"), Some(8));
		assert_eq!(page_for_mode("PAINT_GREASE_PENCIL"), Some(7));
		assert_eq!(page_for_mode("SCULPT"), Some(2));
		assert_eq!(page_for_mode("UNKNOWN"), None);
	}

	#[test]
	fn single_switch_per_page() {
		let mut pages = Pages::default();
		assert_eq!(pages.update(Some("OBJECT"), Some("VIEW_3D")), Decision::Now(0));
		pages.shown(0);
		assert_eq!(pages.update(Some("OBJECT"), None), Decision::Nothing);
		assert_eq!(pages.update(Some("SCULPT"), None), Decision::Now(2));
		pages.shown(2);
		// The mouse goes over an editor without a page (status bar): we stay.
		assert_eq!(pages.update(None, Some("STATUSBAR")), Decision::Nothing);
		pages.forget();
		assert_eq!(pages.update(None, None), Decision::Now(2));
	}

	#[test]
	fn editor_with_a_page_waits_for_the_mouse() {
		let mut config = Config::default();
		config.editors.insert("ShaderNodeTree".into(), Some(9));
		let mut pages = Pages::new(config);
		pages.update(Some("OBJECT"), Some("VIEW_3D"));
		pages.shown(0);
		assert_eq!(pages.update(None, Some("ShaderNodeTree")), Decision::Settle(9));
		pages.shown(9);
		// Back in the 3D viewport: the mode's page.
		assert_eq!(pages.update(None, Some("VIEW_3D")), Decision::Settle(0));
	}

	#[test]
	fn same_state_again_does_not_lose_the_page() {
		let mut pages = Pages::default();
		pages.update(Some("OBJECT"), Some("VIEW_3D"));
		pages.shown(0);
		assert_eq!(pages.update(None, Some("ShaderNodeTree")), Decision::Settle(14));
		let wait = pages.wait();
		// Full state after a `watch`, with the same values.
		assert_eq!(pages.update(Some("OBJECT"), Some("ShaderNodeTree")), Decision::Nothing);
		assert_eq!(pages.wanted(), Some(0), "not requested yet");
		assert!(pages.settled(wait));
		assert_eq!(pages.wanted(), Some(14));
		assert!(!pages.settled(wait), "only once");
	}

	#[test]
	fn crossing_an_editor_cancels_its_wait() {
		let mut pages = Pages::default();
		pages.update(Some("OBJECT"), Some("VIEW_3D"));
		pages.shown(0);
		pages.update(None, Some("ShaderNodeTree"));
		let first = pages.wait();
		assert_eq!(pages.update(None, Some("VIEW_3D")), Decision::Nothing);
		assert!(!pages.settled(first));
		// Back on it: a new full wait, the first one no longer counts.
		assert_eq!(pages.update(None, Some("ShaderNodeTree")), Decision::Settle(14));
		assert!(!pages.settled(first));
		assert!(pages.settled(pages.wait()));
	}

	#[test]
	fn geometry_nodes_has_its_page_by_default() {
		let mut pages = Pages::default();
		pages.update(Some("OBJECT"), Some("VIEW_3D"));
		pages.shown(0);
		assert_eq!(pages.update(None, Some("GeometryNodeTree")), Decision::Settle(13));
		let mut config = Config::default();
		config.editors.insert("GeometryNodeTree".into(), None);
		assert_eq!(config.page_for_editor("GeometryNodeTree"), None, "editor without page");
		assert_eq!(config.page_for_editor("OUTLINER"), Some(29));
		assert_eq!(config.page_for_editor("VIEW_3D"), None);
		for (e, _, page) in EDITORS {
			assert!(EDITORS.iter().filter(|(x, _, _)| x == e).count() == 1);
			assert!(page.is_none_or(|p| p > 12), "editor pages come after the mode pages");
		}
	}

	#[test]
	fn dope_sheet_modes_have_their_pages() {
		let mut pages = Pages::default();
		pages.update(Some("OBJECT"), Some("VIEW_3D"));
		pages.shown(0);
		assert_eq!(
			pages.update_with_space_mode(None, Some("DOPESHEET"), Some(Some("DOPESHEET"))),
			Decision::Settle(21)
		);
		pages.shown(21);
		assert_eq!(
			pages.update_with_space_mode(None, None, Some(Some("ACTION"))),
			Decision::Settle(35)
		);
		pages.shown(35);
		// Unknown sub-mode: the Dope Sheet page.
		assert_eq!(
			pages.update_with_space_mode(None, None, Some(Some("TIMELINE"))),
			Decision::Settle(21)
		);
		pages.shown(21);
		// Another editor with a `ui_mode` (Image Editor) ignores it.
		assert_eq!(
			pages.update_with_space_mode(None, Some("IMAGE_EDITOR"), Some(Some("PAINT"))),
			Decision::Settle(17)
		);
		pages.shown(17);
		assert_eq!(
			pages.update_with_space_mode(None, Some("VIEW_3D"), Some(None)),
			Decision::Settle(0)
		);
	}

	#[test]
	fn editable_mode_table() {
		let mut config = Config::default();
		config.modes.insert("SCULPT".into(), Some(5));
		config.modes.insert("POSE".into(), None);
		assert_eq!(config.page_for_mode("SCULPT"), Some(5));
		assert_eq!(config.page_for_mode("POSE"), None, "mode without page");
		assert_eq!(config.page_for_mode("EDIT_MESH"), Some(1), "default");
		for (g, page) in GROUPS {
			assert!(GROUPS.iter().filter(|(x, _)| x == g).count() == 1);
			assert!(*page <= 12 || *g == SCULPT_MASK);
		}
	}

	fn tool(pages: &mut Pages, tool: &str, brush: &str) -> Decision {
		let asset = Brush {
			library_type: "ESSENTIALS".into(),
			library_identifier: String::new(),
			identifier: format!("brushes/sculpt.blend/Brush/{brush}"),
		};
		pages.set_tool(Some(tool), Some(brush), Some(asset));
		pages.update(None, None)
	}

	/// The wait of a `Hold` or of a `Settle` is over.
	fn settle(pages: &mut Pages) {
		assert!(pages.settled(pages.wait()));
	}

	#[test]
	fn sculpt_mask_page_comes_with_a_mask_tool_and_stays() {
		let mut pages = Pages::default();
		pages.update(Some("SCULPT"), Some("VIEW_3D"));
		pages.shown(2);
		assert_eq!(tool(&mut pages, BRUSH_TOOL, "GRAB"), Decision::Nothing);
		// Blender picks this tool when a mask brush is activated.
		assert_eq!(tool(&mut pages, "builtin_brush.mask", "MASK"), Decision::Hold(40));
		assert_eq!(pages.wanted(), Some(2), "not yet");
		settle(&mut pages);
		assert_eq!(pages.wanted(), Some(40));
		// Whatever the tool then, the page stays.
		assert_eq!(tool(&mut pages, "builtin.box_mask", "MASK"), Decision::Nothing);
		assert_eq!(tool(&mut pages, BRUSH_TOOL, "GRAB"), Decision::Nothing);
		// Over an editor with a page, then back: the mask page again.
		assert_eq!(pages.update(None, Some("OUTLINER")), Decision::Settle(29));
		pages.shown(29);
		assert_eq!(pages.update(None, Some("VIEW_3D")), Decision::Settle(40));
		pages.shown(40);
		// Another mode ends it.
		assert_eq!(pages.update(Some("OBJECT"), None), Decision::Now(0));
		pages.shown(0);
		assert_eq!(pages.update(Some("SCULPT"), None), Decision::Now(2));
	}

	#[test]
	fn a_mask_tool_that_only_passes_shows_nothing() {
		let mut pages = Pages::default();
		pages.update(Some("SCULPT"), Some("VIEW_3D"));
		pages.shown(2);
		tool(&mut pages, BRUSH_TOOL, "DRAW");
		// Bbrush: Ctrl brings the mask tools, and takes them away when released (Ctrl+Z).
		assert_eq!(tool(&mut pages, "builtin_brush.mask", "MASK"), Decision::Hold(40));
		let wait = pages.wait();
		assert_eq!(tool(&mut pages, BRUSH_TOOL, "DRAW"), Decision::Nothing);
		assert!(!pages.settled(wait));
		assert_eq!(pages.wanted(), Some(2));
		// The same values again do not restart the wait.
		assert_eq!(tool(&mut pages, "bbrush.ellipse_mask", "DRAW"), Decision::Hold(40));
		let wait = pages.wait();
		assert_eq!(tool(&mut pages, "bbrush.ellipse_mask", "DRAW"), Decision::Nothing);
		assert!(pages.settled(wait));
		assert_eq!(pages.wanted(), Some(40));
	}

	#[test]
	fn back_key_leaves_the_mask_page() {
		let mut pages = Pages::default();
		pages.update(Some("SCULPT"), Some("VIEW_3D"));
		pages.shown(2);
		assert_eq!(pages.leave_mask(), None, "not on the mask page");
		tool(&mut pages, BRUSH_TOOL, "GRAB");
		let grab = pages.last_brush.clone();
		assert!(grab.as_ref().is_some_and(|b| b.identifier.ends_with("/GRAB")));

		// A mask tool is active: Blender goes back to the brush tool, and its brush.
		tool(&mut pages, "builtin.lasso_mask", "GRAB");
		settle(&mut pages);
		assert_eq!(pages.leave_mask(), Some(Leave::Tool));
		assert_eq!(pages.update(None, None), Decision::Now(2));
		pages.shown(2);
		// The tool is still there until Blender answers: it does not bring the page back.
		assert_eq!(tool(&mut pages, "builtin.lasso_mask", "GRAB"), Decision::Nothing);
		assert_eq!(tool(&mut pages, BRUSH_TOOL, "GRAB"), Decision::Nothing);

		// Bbrush: a mask brush stays on the brush tool, so the brush before it is activated.
		assert_eq!(tool(&mut pages, BRUSH_TOOL, "MASK"), Decision::Hold(40));
		settle(&mut pages);
		assert_eq!(pages.leave_mask(), Some(Leave::Brush(grab)));
		assert_eq!(pages.update(None, None), Decision::Now(2));
		pages.shown(2);
		tool(&mut pages, BRUSH_TOOL, "GRAB");

		// The page stayed after the tool was gone: nothing to do in Blender.
		tool(&mut pages, "builtin_brush.mask", "MASK");
		settle(&mut pages);
		tool(&mut pages, BRUSH_TOOL, "GRAB");
		assert_eq!(pages.wanted(), Some(40));
		assert_eq!(pages.leave_mask(), Some(Leave::Nothing));
		assert_eq!(pages.update(None, None), Decision::Now(2));
	}

	#[test]
	fn sculpt_mask_page_can_be_changed_or_turned_off() {
		let mut config = Config::default();
		config.modes.insert(SCULPT_MASK.into(), Some(41));
		let mut pages = Pages::new(config);
		pages.set_tool(Some("builtin.lasso_mask"), None, None);
		// As Blender left it: the mask tool of the last time.
		assert_eq!(pages.update(Some("SCULPT"), Some("VIEW_3D")), Decision::Hold(41));
		settle(&mut pages);
		pages.config.modes.insert(SCULPT_MASK.into(), None);
		assert_eq!(
			pages.update(None, None),
			Decision::Now(2),
			"no mask page: the Sculpt page"
		);
		assert_eq!(pages.leave_mask(), None);
		assert_eq!(page_for_mode("SCULPT/MASK"), None, "not a Blender mode");
		// The tool of another mode never shows the mask page.
		pages.config.modes.remove(SCULPT_MASK);
		pages.shown(2);
		assert_eq!(pages.update(Some("OBJECT"), None), Decision::Now(0));
	}

	#[test]
	fn modes_only() {
		let mut pages = Pages::new(Config {
			follow_editors: false,
			..Default::default()
		});
		assert_eq!(pages.update(Some("OBJECT"), Some("VIEW_3D")), Decision::Now(0));
		pages.shown(0);
		assert_eq!(pages.update(None, Some("ShaderNodeTree")), Decision::Nothing);
		assert_eq!(
			pages.update(Some("SCULPT"), None),
			Decision::Now(2),
			"the mode still does"
		);
		pages.shown(2);
		// Turned on again over an editor: its page.
		pages.config.follow_editors = true;
		assert_eq!(pages.update(None, None), Decision::Now(14));
	}

	#[test]
	fn disabled() {
		let mut pages = Pages::new(Config {
			enabled: false,
			..Default::default()
		});
		assert_eq!(pages.update(Some("SCULPT"), None), Decision::Nothing);
	}

	#[test]
	fn opendeck_profiles() {
		let names: Vec<String> = ["0 Object", "1 Edit", "2 Sculpt", "10", "12-Particle"]
			.map(String::from)
			.into();
		assert_eq!(
			opendeck_profile("Blender", 2, &names).as_deref(),
			Some("Blender/2 Sculpt")
		);
		assert_eq!(
			opendeck_profile("Blender", 1, &names).as_deref(),
			Some("Blender/1 Edit")
		);
		assert_eq!(opendeck_profile("Blender", 10, &names).as_deref(), Some("Blender/10"));
		assert_eq!(
			opendeck_profile("Blender", 12, &names).as_deref(),
			Some("Blender/12-Particle")
		);
		assert_eq!(opendeck_profile("Blender", 5, &names), None);
	}
}
