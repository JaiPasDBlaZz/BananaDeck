//! One image of a pack: read from an SVG or a PNG file, kept only if it is safe to draw,
//! then drawn inside the SVG of a key.

use anyhow::{Context, Result, bail};
use base64::Engine;

pub(super) const MAX_SVG: usize = 256 * 1024;
pub(super) const MAX_PNG: usize = 512 * 1024;
const MAX_NODES: usize = 5000;
/// Prefix of the ids of a pack's SVG: they share a document with the key's own ids.
const ID_PREFIX: &str = "p-";
/// Stands for `currentColor` until the color of the key is known.
pub(super) const CURRENT: &str = "currentColor";

#[derive(Clone, Debug, PartialEq)]
pub struct Svg {
	/// Presentation attributes of the root element, moved to the group that replaces it.
	pub(super) attrs: String,
	pub(super) body: String,
	/// `viewBox`: origin and size.
	view: [f32; 4],
}

#[derive(Clone, Debug, PartialEq)]
pub enum Image {
	Svg(Svg),
	/// Data URL.
	Png(String),
}

impl Image {
	/// SVG fragment of the image in the box (`x`, `y`, `w`, `h`), centered. `cover`: fills
	/// the box (the rest is cut by the caller's clip path) instead of fitting inside.
	pub fn fragment(&self, x: f32, y: f32, w: f32, h: f32, color: &str, cover: bool) -> String {
		match self {
			Self::Png(url) => format!(
				r#"<image x="{x}" y="{y}" width="{w}" height="{h}" href="{url}" preserveAspectRatio="xMidYMid {}"/>"#,
				if cover { "slice" } else { "meet" }
			),
			Self::Svg(svg) => {
				let [min_x, min_y, vw, vh] = svg.view;
				let (sx, sy) = (w / vw, h / vh);
				let s = if cover { sx.max(sy) } else { sx.min(sy) };
				let tx = x + (w - vw * s) / 2.0 - min_x * s;
				let ty = y + (h - vh * s) / 2.0 - min_y * s;
				format!(
					r#"<g transform="translate({tx} {ty}) scale({s})"{}>{}</g>"#,
					svg.attrs.replace(CURRENT, color),
					svg.body.replace(CURRENT, color)
				)
			}
		}
	}

	/// The image alone, as a data URL (lists of the settings).
	pub fn preview(&self, color: &str) -> String {
		match self {
			Self::Png(url) => url.clone(),
			Self::Svg(_) => crate::render::data_url(&format!(
				r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">{}</svg>"#,
				self.fragment(0.0, 0.0, 24.0, 24.0, color, false)
			)),
		}
	}
}

pub(super) fn png(content: &[u8]) -> Result<String> {
	if content.len() > MAX_PNG {
		bail!("too large (over {} KB)", MAX_PNG / 1024);
	}
	if !content.starts_with(b"\x89PNG\r\n\x1a\n") {
		bail!("not a PNG image");
	}
	Ok(format!(
		"data:image/png;base64,{}",
		base64::engine::general_purpose::STANDARD.encode(content)
	))
}

// --- SVG -------------------------------------------------------------------------------

/// Elements kept: what draws. Scripts, links, animations and foreign content are left out.
const ELEMENTS: &[&str] = &[
	"g",
	"path",
	"rect",
	"circle",
	"ellipse",
	"line",
	"polyline",
	"polygon",
	"defs",
	"lineargradient",
	"radialgradient",
	"stop",
	"clippath",
	"mask",
	"pattern",
	"symbol",
	"use",
	"text",
	"tspan",
	"style",
	"filter",
	"image",
];
/// Root attributes that place the drawing: replaced by the transform of the key.
const ROOT_ONLY: &[&str] = &[
	"width",
	"height",
	"viewbox",
	"x",
	"y",
	"version",
	"id",
	"preserveaspectratio",
	"baseprofile",
	"enable-background",
];
const XLINK: &str = "http://www.w3.org/1999/xlink";

/// Reads an SVG file and keeps what can safely be drawn inside a key.
pub(super) fn svg(content: &[u8]) -> Result<Svg> {
	if content.len() > MAX_SVG {
		bail!("too large (over {} KB)", MAX_SVG / 1024);
	}
	let text = std::str::from_utf8(content).context("not UTF-8 text")?;
	let options = roxmltree::ParsingOptions {
		allow_dtd: true,
		nodes_limit: MAX_NODES as u32,
		..Default::default()
	};
	let document = roxmltree::Document::parse_with_options(text, options).context("not a valid SVG file")?;
	let root = document.root_element();
	if !root.tag_name().name().eq_ignore_ascii_case("svg") {
		bail!("not an SVG file");
	}
	let number = |name: &str| {
		let value = root.attribute(name)?.trim().trim_end_matches("px");
		value.parse::<f32>().ok().filter(|n| n.is_finite() && *n > 0.0)
	};
	let view_box: Vec<f32> = root
		.attribute("viewBox")
		.unwrap_or_default()
		.split([' ', ','])
		.filter(|part| !part.is_empty())
		.filter_map(|part| part.parse().ok())
		.collect();
	let view = match view_box.as_slice() {
		[x, y, w, h] if *w > 0.0 && *h > 0.0 && [x, y, w, h].iter().all(|n| n.is_finite()) => [*x, *y, *w, *h],
		_ => [
			0.0,
			0.0,
			number("width").unwrap_or(24.0),
			number("height").unwrap_or(24.0),
		],
	};
	let mut attrs = String::new();
	for attribute in root.attributes() {
		if !ROOT_ONLY.contains(&attribute.name().to_ascii_lowercase().as_str()) {
			write_attribute(&mut attrs, "svg", &attribute);
		}
	}
	let mut body = String::new();
	for child in root.children() {
		write_node(&mut body, child);
	}
	if !body.contains('<') {
		bail!("nothing to draw in this SVG");
	}
	Ok(Svg { attrs, body, view })
}

fn write_node(out: &mut String, node: roxmltree::Node) {
	if !node.is_element() {
		return;
	}
	let name = node.tag_name().name();
	let lower = name.to_ascii_lowercase();
	// Filter primitives: feGaussianBlur, feOffset…
	let filter_part = lower.starts_with("fe") && node.parent().is_some_and(|p| p.is_element());
	if !(ELEMENTS.contains(&lower.as_str()) || filter_part) {
		return;
	}
	let own_text: String = node
		.children()
		.filter(|c| c.is_text())
		.filter_map(|c| c.text())
		.collect();
	if lower == "style" && !safe_value(&own_text) {
		return;
	}
	if lower == "image"
		&& !node
			.attributes()
			.any(|a| a.name() == "href" && a.value().starts_with("data:image/"))
	{
		return;
	}
	*out += &format!("<{name}");
	for attribute in node.attributes() {
		write_attribute(out, &lower, &attribute);
	}
	*out += ">";
	match lower.as_str() {
		"style" => *out += &escape(&prefix_ids(&current(&own_text))),
		"text" | "tspan" => {
			for child in node.children() {
				match child.text().filter(|_| child.is_text()) {
					Some(text) => *out += &escape(text),
					None => write_node(out, child),
				}
			}
		}
		_ => {
			for child in node.children() {
				write_node(out, child);
			}
		}
	}
	*out += &format!("</{name}>");
}

fn write_attribute(out: &mut String, element: &str, attribute: &roxmltree::Attribute) {
	let name = attribute.name();
	let lower = name.to_ascii_lowercase();
	// Editors' own data (inkscape:…, sodipodi:…) is dropped; `xlink:href` is a plain `href`.
	match attribute.namespace() {
		None => {}
		Some(XLINK) if lower == "href" => {}
		Some(_) => return,
	}
	let value = attribute.value();
	if lower.starts_with("on") || lower.starts_with("xmlns") {
		return;
	}
	let value = if lower == "href" {
		match value.strip_prefix('#') {
			Some(id) => format!("#{ID_PREFIX}{id}"),
			None if element == "image" && value.starts_with("data:image/") => value.to_owned(),
			None => return,
		}
	} else if lower == "id" {
		format!("{ID_PREFIX}{value}")
	} else if safe_value(value) {
		prefix_ids(&current(value))
	} else {
		return;
	};
	*out += &format!(r#" {name}="{}""#, escape(&value));
}

/// No link to anything outside the file, no script.
fn safe_value(value: &str) -> bool {
	let lower = value.to_ascii_lowercase();
	if lower.contains("javascript:") || lower.contains("@import") || lower.contains("expression(") {
		return false;
	}
	lower.split("url(").skip(1).all(|rest| {
		let target = rest.trim_start_matches([' ', '"', '\'']);
		target.starts_with('#')
	})
}

/// `url(#x)` → `url(#p-x)`, like the ids themselves.
fn prefix_ids(value: &str) -> String {
	let mut out = String::new();
	let mut rest = value;
	while let Some(at) = rest.find("url(") {
		let (before, after) = rest.split_at(at + 4);
		out += before;
		let quotes = after.len() - after.trim_start_matches([' ', '"', '\'']).len();
		out += &after[..quotes];
		rest = &after[quotes..];
		if let Some(id) = rest.strip_prefix('#') {
			out += "#";
			out += ID_PREFIX;
			rest = id;
		}
	}
	out + rest
}

/// One spelling of `currentColor`, whatever its case.
fn current(value: &str) -> String {
	let lower = value.to_ascii_lowercase();
	let mut out = String::new();
	let mut from = 0;
	while let Some(at) = lower[from..].find("currentcolor") {
		out += &value[from..from + at];
		out += CURRENT;
		from += at + CURRENT.len();
	}
	out + &value[from..]
}

fn escape(text: &str) -> String {
	text.replace('&', "&amp;")
		.replace('<', "&lt;")
		.replace('>', "&gt;")
		.replace('"', "&quot;")
		.replace('{', "&#123;") // `{y}`, `{base}`: placeholders of `render::Key::svg`
}

#[cfg(test)]
mod tests {
	use super::*;

	const PNG: &[u8] = b"\x89PNG\r\n\x1a\n....";
	const LINE: &[u8] = br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48" fill="none" stroke="currentcolor" stroke-width="4"><path d="M4 4h40"/></svg>"#;

	#[test]
	fn svg_takes_the_color_and_the_place_of_the_key() {
		let image = Image::Svg(svg(LINE).unwrap());
		let drawn = image.fragment(51.0, 10.0, 42.0, 42.0, "#8AB6F7", false);
		assert!(
			drawn.starts_with(r#"<g transform="translate(51 10) scale(0.875)""#),
			"{drawn}"
		);
		assert!(drawn.contains(r##"stroke="#8AB6F7""##) && drawn.contains(r#"stroke-width="4""#));
		assert!(drawn.contains(r#"<path d="M4 4h40">"#));
		// Wider than high: centered in the box; covering it: cut on the sides.
		let wide = Image::Svg(svg(br#"<svg viewBox="10 0 20 10"><rect width="5" height="5"/></svg>"#).unwrap());
		assert!(
			wide.fragment(0.0, 0.0, 40.0, 40.0, "", false)
				.contains("translate(-20 10) scale(2)")
		);
		assert!(
			wide.fragment(0.0, 0.0, 40.0, 40.0, "", true)
				.contains("translate(-60 0) scale(4)")
		);
		// No viewBox: the size of the file.
		let sized = svg(br#"<svg width="32px" height="16"><rect width="5" height="5"/></svg>"#).unwrap();
		assert_eq!(sized.view, [0.0, 0.0, 32.0, 16.0]);
	}

	#[test]
	fn svg_keeps_only_what_draws() {
		let source = br##"<?xml version="1.0"?>
<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd">
<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"
	xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" viewBox="0 0 24 24" onload="alert(1)" inkscape:version="1.3">
	<metadata>who made it</metadata>
	<script>alert(1)</script>
	<defs><linearGradient id="g"><stop offset="0" stop-color="#fc0"/></linearGradient></defs>
	<style>.a{fill:url(#g)} .b{fill:url(http://x/y.svg#z)}</style>
	<style>.a{stroke:CurrentColor}</style>
	<a xlink:href="https://example.com"><rect width="1" height="1"/></a>
	<foreignObject><p>hi</p></foreignObject>
	<rect id="r" class="a" width="4" height="4" fill="url(#g)" onclick="x()" style="stroke:url('#g')" inkscape:label="box"/>
	<rect width="4" height="4" fill="url(https://example.com/a.svg#b)"/>
	<use xlink:href="#r"/><use href="other.svg#r"/>
	<image href="https://example.com/a.png"/><image href="data:image/png;base64,AAAA" width="2" height="2"/>
	<text x="1" y="{y}">a&lt;b<tspan>c</tspan></text>
</svg>"##;
		let Svg { attrs, body, .. } = svg(source).unwrap();
		assert_eq!(attrs, "", "nothing of the root but its looks");
		for gone in [
			"script",
			"alert",
			"metadata",
			"example.com",
			"foreignObject",
			"onclick",
			"inkscape",
			"http://x",
			"other.svg",
		] {
			assert!(!body.contains(gone), "{gone} in {body}");
		}
		assert!(body.contains(r#"<linearGradient id="p-g">"#));
		assert!(
			body.contains(
				r#"<rect id="p-r" class="a" width="4" height="4" fill="url(#p-g)" style="stroke:url('#p-g')">"#
			),
			"{body}"
		);
		assert!(body.contains(r##"<use href="#p-r">"##));
		assert!(body.contains("<style>.a&#123;stroke:currentColor}</style>"), "{body}");
		assert_eq!(body.matches("<style>").count(), 1, "the one with a link is dropped");
		assert_eq!(body.matches("<image").count(), 1);
		assert!(
			body.contains(r#"<text x="1" y="&#123;y}">a&lt;b<tspan>c</tspan></text>"#),
			"{body}"
		);
	}

	#[test]
	fn files_that_are_not_images_are_refused() {
		assert!(svg(b"<html><body/></html>").is_err());
		assert!(svg(b"<svg></svg>").is_err(), "nothing to draw");
		assert!(svg(b"not xml").is_err());
		assert!(svg(&vec![b' '; MAX_SVG + 1]).is_err());
		assert!(png(&[PNG, &vec![0; MAX_PNG]].concat()).is_err());
	}
}
