/* Brush inspector, shared by the Brush action and filled Slots
   (slot.html): `PI.mountBrush(pi, root)` builds it into `root`. */
(function () {
	'use strict';
	/* Mode first (Sculpt by default, or the one of the set brush), then the grid of
	   brushes for that mode: Blender's, then the user's assets. Previews from
	   query.brush_previews; the key preview updates on every choice. */
	const { h, icon, field, chips, seg, search, state, keyPreview, MODES } = PI;
	const ORDER = ['SCULPT', 'VERTEX_PAINT', 'WEIGHT_PAINT', 'TEXTURE_PAINT', 'SCULPT_CURVES', 'PAINT_GREASE_PENCIL',
		'SCULPT_GREASE_PENCIL', 'VERTEX_GREASE_PENCIL', 'WEIGHT_GREASE_PENCIL'];
	const RANK = { essentials: 0, library: 1, local: 2 };
	const group = (b) => b.source === 'essentials' ? 'Blender brushes'
		: b.source === 'library' ? 'My assets · ' + b.asset_library_identifier : 'Open file';
	const same = (a, s) => a.relative_asset_identifier === s.relative_asset_identifier && a.asset_library_type === s.asset_library_type;
	const keyOf = (b) => [b.asset_library_type, b.asset_library_identifier || '', b.relative_asset_identifier].join('|');

	PI.mountBrush = function (pi, root) {
		const box = h('div', { style: { display: 'flex', flexDirection: 'column', gap: '14px' } });
		const look = seg('On the key', [{ value: 'preview', label: 'Blender preview' }, { value: 'icon', label: 'Line icon' }],
			pi.settings.look || 'preview', (v) => pi.save({ look: v }));
		const label = h('input', { class: 'pi-input', value: pi.settings.label || '', placeholder: 'Empty: the brush name', onchange: () => pi.save({ label: label.value.trim() }) });
		const footer = h('div', { style: { display: 'flex', flexDirection: 'column', gap: '14px' } },
			keyPreview(pi), field('On the key', look), field('Label', label), PI.lookPicker(pi));
		root.append(box, footer);

		let previews = {};
		pi.load(box, 'brushes', {}, (result) => {
			const brushes = (result.brushes || []).filter((b) => b.activatable)
				.sort((a, b) => (RANK[a.source] ?? 3) - (RANK[b.source] ?? 3) || a.name.localeCompare(b.name));
			const present = ORDER.filter((id) => brushes.some((b) => b.mode === id));
			let mode = present.includes(pi.settings.mode) ? pi.settings.mode : present.includes('SCULPT') ? 'SCULPT' : present[0];
			let source = '', query = '';
			const grid = h('div', { class: 'pi-grid pi-scroll', role: 'listbox', 'aria-label': 'Brushes' });
			const loadPreviews = () => pi.catalog('brush_previews', { mode }, { timeout: 20000 })
				.then((r) => { previews = Object.assign({}, previews, (r && r.previews) || {}); draw(); }, () => {});
			const choose = (b) => {
				pi.save({ name: b.name, mode: b.mode, asset_library_type: b.asset_library_type,
					asset_library_identifier: b.asset_library_identifier || '', relative_asset_identifier: b.relative_asset_identifier,
					preview: previews[keyOf(b)] || '' });
				label.placeholder = 'Empty: ' + b.name;
				draw();
			};
			const tile = (b) => {
				const url = previews[keyOf(b)];
				return h('button', {
					type: 'button', class: 'pi-tile', role: 'option', title: b.name, 'aria-selected': String(same(b, pi.settings)), onclick: () => choose(b)
				}, h('span', { class: 'pi-tile-pic' }, url ? h('img', { src: url, alt: '', loading: 'lazy' }) : icon('brush')),
				h('span', { class: 'pi-tile-name' }, b.name));
			};
			const draw = () => {
				document.documentElement.style.setProperty('--accent', (MODES[mode] || {}).color || '#8AB6F7');
				const shown = brushes.filter((b) => b.mode === mode && (!source || b.source === source)
					&& (!query || b.name.toLowerCase().includes(query.toLowerCase())));
				if (!shown.length) {
					grid.replaceChildren(state('empty', { title: query ? 'No brush “' + query + '” in ' + MODES[mode].label + '.' : 'No brush for this filter.' }));
					return;
				}
				const items = [];
				let last = null;
				for (const b of shown) {
					if (group(b) !== last) { last = group(b); items.push(h('div', { class: 'pi-group-title' }, last)); }
					items.push(tile(b));
				}
				grid.replaceChildren(...items);
			};
			box.replaceChildren(
				field('Mode', chips('Mode', present.map((id) => ({ value: id, label: MODES[id].label, color: MODES[id].color })), mode, (m) => { mode = m; draw(); loadPreviews(); })),
				field('Source', seg('Source', [{ value: '', label: 'All' }, { value: 'essentials', label: 'Blender' }, { value: 'library', label: 'My assets' }], '', (v) => { source = v; draw(); })),
				search('Search a brush', (q) => { query = q; draw(); }),
				grid);
			const current = brushes.find((b) => same(b, pi.settings));
			if (current) label.placeholder = 'Empty: ' + current.name;
			draw();
			loadPreviews().then(() => {
				// Preview missing from an old setting: filled in without changing anything else.
				const now = brushes.find((b) => same(b, pi.settings));
				const url = now && previews[keyOf(now)];
				if (url && pi.settings.preview !== url) pi.save({ preview: url });
			});
		}, { loading: 'Reading brushes from Blender…' });
	};
})();
