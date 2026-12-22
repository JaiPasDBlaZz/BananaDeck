//! Key images as SVG (144 px, base64 data URL). Mockup style:
//! dark background, thin outline, line icon, big label, small caption.

use base64::Engine;

pub const SIZE: u32 = 144;
pub const BG: &str = "#1C1D22";
pub const BORDER: &str = "#2A2C33";
pub const TEXT: &str = "#E6E7EA";
pub const MUTED: &str = "#8B8F98";
/// Text on a mode color.
pub const ON_ACCENT: &str = "#16120F";

/// Brush (without an icon of its own, see `icons`).
pub const ICON_BRUSH: &str = "M18 3l3 3-9 9-3-3zM9 12l-4 4a3 3 0 0 0-2 5c2 0 4-1 5-3l4-3";

/// Operator (lightning), menu (lines), tool (cursor).
pub const ICON_OPERATOR: &str = "M13 2L4 14h7l-1 8 9-12h-7z";
pub const ICON_MENU: &str = "M4 6h16M4 12h16M4 18h10";
pub const ICON_TOOL: &str = "M5 3l14 8-6 2-2 6z";
/// Operator color (mockup).
pub const OPERATOR: &str = "#8AB6F7";

/// Unplugged socket: Blender offline.
pub const ICON_PLUG: &str = "M9 7V3M15 7V3M7 7h10v4a5 5 0 0 1-10 0zM12 16v5M4 4l16 16";

#[derive(Clone, Debug, Default)]
pub struct Key<'a> {
	pub bg: &'a str,
	pub border: &'a str,
	pub fg: &'a str,
	/// Big label (mode name…).
	pub big: Option<&'a str>,
	/// Small caption under the label.
	pub label: Option<&'a str>,
	pub label_color: Option<&'a str>,
	/// Line icon (SVG path in 24×24).
	pub icon: Option<&'a str>,
	/// Catalog icon (#31), takes precedence over `icon`: colored path, gizmo, initials.
	pub art: Option<&'a crate::icons::Icon>,
	/// Big label color (default: `fg`).
	pub big_color: Option<&'a str>,
	/// Background image over the whole key (data URL, brush preview…); the icon is not
	/// drawn but keeps its space: the text does not move.
	pub picture: Option<&'a str>,
	/// Dot in the top right corner (active state).
	pub dot: Option<&'a str>,
	/// 1.0: normal; less: key unavailable.
	pub opacity: f32,
}

impl Key<'_> {
	/// The key, with the images of the icon pack in use.
	pub fn svg(&self) -> String {
		self.svg_in(&crate::packs::active())
	}

	/// The same, with the images of `pack`.
	pub fn svg_in(&self, pack: &crate::packs::Pack) -> String {
		let mut body = String::new();
		let s = SIZE as f32;
		body += &format!(
			r#"<rect x="3" y="3" width="{w}" height="{w}" rx="26" fill="{}" stroke="{}" stroke-width="5"/>"#,
			self.bg,
			self.border,
			w = s - 6.0
		);
		// Over the whole key: the picture of the key (brush preview…), otherwise the image the
		// pack has for the whole key of this icon.
		let w = s - 6.0;
		let whole = self.art.and_then(|art| Some((pack.key(art.name()?)?, art.color)));
		let cover = match (self.picture, whole) {
			(Some(picture), _) => Some(format!(
				r#"<image x="3" y="3" width="{w}" height="{w}" href="{}" preserveAspectRatio="xMidYMid slice"/>"#,
				escape(picture)
			)),
			(None, Some((image, color))) => Some(image.fragment(3.0, 3.0, w, w, color, true)),
			(None, None) => None,
		};
		if let Some(cover) = &cover {
			// Inside the rounded corners, then a veil at the bottom for the text.
			body += &format!(
				r##"<defs><clipPath id="k"><rect x="3" y="3" width="{w}" height="{w}" rx="26"/></clipPath><linearGradient id="v" x1="0" y1="0" x2="0" y2="1"><stop offset="0.35" stop-color="#000" stop-opacity="0"/><stop offset="1" stop-color="#000" stop-opacity="0.75"/></linearGradient></defs><g clip-path="url(#k)">{cover}<rect x="3" y="3" width="{w}" height="{w}" fill="url(#v)"/></g><rect x="3" y="3" width="{w}" height="{w}" rx="26" fill="none" stroke="{}" stroke-width="5"/>"##,
				self.border,
			);
		}
		if let Some(dot) = self.dot {
			body += &format!(r#"<circle cx="120" cy="24" r="7" fill="{dot}"/>"#);
		}
		// Lines centered vertically: icon, big label, caption.
		let mut rows: Vec<(f32, String)> = Vec::new();
		let hidden = if cover.is_some() { r#" visibility="hidden""# } else { "" };
		if let Some(art) = self.art {
			rows.push((
				42.0,
				format!(
					r#"<g transform="translate(0 {{y}})"{hidden}>{}</g>"#,
					art.svg_in(pack, 51.0, 0.0, 42.0)
				),
			));
		} else if let Some(icon) = self.icon {
			rows.push((
				42.0,
				format!(
					r#"<g transform="translate({{x}} {{y}}) scale(1.75)" fill="none" stroke="{}" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"{}><path d="{}"/></g>"#,
					self.fg,
					hidden,
					escape(icon)
				),
			));
		}
		if let Some(big) = self.big {
			let size = match big.chars().count() {
				0..=7 => 28,
				8..=10 => 22,
				_ => 18,
			};
			rows.push((
				size as f32,
				format!(
					r#"<text x="72" y="{{base}}" text-anchor="middle" font-family="Inter, 'Noto Sans', sans-serif" font-weight="700" font-size="{size}" fill="{}">{}</text>"#,
					self.big_color.unwrap_or(self.fg),
					escape(big)
				),
			));
		}
		if let Some(label) = self.label {
			rows.push((
				16.0,
				format!(
					r#"<text x="72" y="{{base}}" text-anchor="middle" font-family="Inter, 'Noto Sans', sans-serif" font-weight="600" font-size="16" fill="{}">{}</text>"#,
					self.label_color.unwrap_or(self.fg),
					escape(label)
				),
			));
		}
		let gap = 8.0;
		let total: f32 = rows.iter().map(|r| r.0).sum::<f32>() + gap * rows.len().saturating_sub(1) as f32;
		let mut y = (s - total) / 2.0;
		for (height, row) in rows {
			let base = y + height * 0.8;
			body += &row
				.replace("{x}", &format!("{}", 72.0 - 21.0))
				.replace("{y}", &format!("{y}"))
				.replace("{base}", &format!("{base}"));
			y += height + gap;
		}
		format!(
			r#"<svg xmlns="http://www.w3.org/2000/svg" width="{SIZE}" height="{SIZE}" viewBox="0 0 {SIZE} {SIZE}"><g opacity="{}">{body}</g></svg>"#,
			self.opacity
		)
	}

	pub fn data_url(&self) -> String {
		data_url(&self.svg())
	}
}

pub fn data_url(svg: &str) -> String {
	format!(
		"data:image/svg+xml;base64,{}",
		base64::engine::general_purpose::STANDARD.encode(svg)
	)
}

fn escape(text: &str) -> String {
	text.replace('&', "&amp;")
		.replace('<', "&lt;")
		.replace('>', "&gt;")
		.replace('"', "&quot;")
		.replace('{', "&#123;") // `{y}`, `{base}`: placeholders of `Key::svg`
}

/// “Blender offline” key.
pub fn offline(label: &str) -> String {
	Key {
		bg: "#26272D",
		border: "#3A3C44",
		fg: TEXT,
		icon: Some(ICON_PLUG),
		label: Some(label),
		label_color: Some(MUTED),
		opacity: 0.8,
		..Default::default()
	}
	.data_url()
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn svg_escapes_text() {
		let svg = Key {
			big: Some("a<b&c"),
			opacity: 1.0,
			..Default::default()
		}
		.svg();
		assert!(svg.contains("a&lt;b&amp;c"));
		assert!(svg.starts_with("<svg"));
		let svg = Key {
			big: Some("{y}"),
			opacity: 1.0,
			..Default::default()
		}
		.svg();
		assert!(svg.contains("&#123;y}"), "not a position");
	}

	#[test]
	fn images_of_an_icon_pack() {
		use crate::icons::{Icon, KEY};
		let line = br#"<svg viewBox="0 0 24 24" stroke="currentColor"><path d="M1 1h9"/></svg>"#;
		let pack = crate::packs::Pack::from_files(
			"mine",
			vec![
				("save.svg".into(), line.to_vec()),
				("keys/undo.svg".into(), line.to_vec()),
			],
		);
		let key = |name| {
			Key {
				art: Icon::path_named(name, KEY).as_ref(),
				big: Some("Name"),
				opacity: 1.0,
				..Default::default()
			}
			.svg_in(&pack)
		};
		// Replaced: the image of the pack, in the color of the icon, where the icon was.
		let save = key("save");
		assert!(save.contains(r#"<path d="M1 1h9">"#) && save.contains(&format!(r#"stroke="{KEY}""#)));
		assert!(!save.contains(crate::icons::by_name("save").unwrap()));
		assert!(save.contains("translate(51 0) scale(1.75)") && !save.contains("clipPath"));
		// Whole key: behind the text, inside the corners; the icon keeps its room.
		let undo = key("undo");
		assert!(
			undo.contains(r#"<g clip-path="url(#k)"><g transform="translate(3 3) scale(5.75)""#),
			"{undo}"
		);
		assert!(undo.contains(r#"visibility="hidden""#));
		// Not in the pack: the built-in drawing, as without a pack.
		let bevel = key("bevel");
		assert!(bevel.contains(crate::icons::by_name("bevel").unwrap()));
		let none = crate::packs::Pack::default();
		for name in ["save", "undo", "bevel"] {
			let art = Icon::path_named(name, KEY);
			let plain = Key {
				art: art.as_ref(),
				opacity: 1.0,
				..Default::default()
			};
			assert!(plain.svg_in(&none).contains(crate::icons::by_name(name).unwrap()));
		}
	}

	#[test]
	fn data_url_base64() {
		assert!(offline("offline").starts_with("data:image/svg+xml;base64,"));
	}
}
