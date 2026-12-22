/* Operator inspector, shared by the Operator action and filled Slots
   (slot.html): `PI.mountOperator(pi, root)` builds it into `root`. */
(function () {
	'use strict';
	/* Full search: #35. Here: type, search (family then operator, or menu, or
	   tool), typed parameters (query.ops schema), launch, mode, editor. */
	const { h, field, seg, search, state, fuzzy, recent, keyPreview } = PI;
	const TOOLS = ['builtin.select_box', 'builtin.select_circle', 'builtin.select_lasso', 'builtin.cursor', 'builtin.move',
		'builtin.rotate', 'builtin.scale', 'builtin.transform', 'builtin.annotate', 'builtin.measure', 'builtin.extrude_region',
		'builtin.inset_faces', 'builtin.bevel', 'builtin.loop_cut', 'builtin.knife', 'builtin.poly_build', 'builtin.spin',
		'builtin.smooth', 'builtin.shrink_fatten', 'builtin.shear', 'builtin.rip_region', 'builtin.brush'];
	const MAX = 60;

	PI.mountOperator = function (pi, root) {
		let query = pi.settings.idname || '';
		const results = h('div', { class: 'pi-list', role: 'listbox', 'aria-label': 'Results' });
		const finder = search('Search', (q) => { query = q; find(); });
		finder.input.value = query;
		const opOnly = h('div', { style: { display: 'flex', flexDirection: 'column', gap: '14px' } });
		const label = h('input', { class: 'pi-input', value: pi.settings.label || '', placeholder: 'Empty: the name', onchange: () => pi.save({ label: label.value.trim() }) });

		const item = (title, sub, selected, choose) => h('button', { type: 'button', class: 'pi-item', role: 'option', 'aria-selected': String(selected), onclick: choose },
			h('span', { class: 'pi-item-text' }, h('span', { class: 'pi-item-title' }, title), sub && h('span', { class: 'pi-item-sub' }, sub)));
		const pick = (idname, name) => {
			const changed = idname !== pi.settings.idname;
			pi.save(changed ? { idname, args: {} } : { idname });
			recent.add(pi.settings.kind || 'operator', idname);
			if (changed) drawParams();
			if (!label.value && name) label.placeholder = 'Empty: ' + name;
			find();
		};
		const show = (rows, browse) => {
			if (!query.trim()) rows = rows.concat(rows.length && browse.length ? [h('div', { class: 'pi-group-title' }, 'All')] : [], browse);
			results.replaceChildren(...(rows.length ? rows.slice(0, MAX) : [state('empty', { title: 'No result for “' + query + '”.' })]));
		};

		/* Fuzzy search (idname, label, family); without a query, the latest choices
		   then the families. */
		const short = (idname) => idname.split('.').slice(1).join('.');
		function find() {
			const kind = pi.settings.kind || 'operator';
			opOnly.hidden = kind !== 'operator';
			const mark = (id) => id === pi.settings.idname;
			const withRecent = (all, idOf, row) => {
				if (query.trim()) return fuzzy(query, all, (x) => row.fields(x)).map((x) => row.item(x));
				const ids = recent.get(kind);
				const first = ids.map((id) => all.find((x) => idOf(x) === id)).filter(Boolean);
				return first.length ? [h('div', { class: 'pi-group-title' }, 'Recent'), ...first.map((x) => row.item(x))] : [];
			};
			if (kind === 'tool') {
				show(withRecent(TOOLS, (t) => t, {
					fields: (t) => [t, t.replace('builtin.', '').replace(/_/g, ' ')],
					item: (t) => item(t.replace('builtin.', ''), t, mark(t), () => pick(t))
				}), TOOLS.map((t) => item(t.replace('builtin.', ''), t, mark(t), () => pick(t))));
			} else if (kind === 'menu') {
				pi.load(results, 'menus', {}, (r) => {
					const menus = r.menus || [];
					const row = {
						fields: (m) => [m.bl_label, m.bl_idname, (m.bl_label || '') + ' ' + m.bl_idname],
						item: (m) => item(m.bl_label || m.bl_idname, m.bl_idname, mark(m.bl_idname), () => pick(m.bl_idname, m.bl_label))
					};
					show(withRecent(menus, (m) => m.bl_idname, row), menus.map(row.item));
				});
			} else {
				pi.load(results, 'ops', { index: true }, (r) => {
					const ops = r.index || [];
					const row = {
						fields: (o) => [short(o.idname), o.label, o.idname, (o.label || '') + ' ' + o.idname],
						item: (o) => item(o.label || o.idname, o.idname, mark(o.idname), () => pick(o.idname, o.label))
					};
					const families = (r.categories || []).map((f) => item(f + '.', 'family', false, () => { query = f + '.'; finder.input.value = query; finder.input.focus(); find(); }));
					show(withRecent(ops, (o) => o.idname, row), families);
				}, { loading: 'Reading operators from Blender…' });
			}
		}

		const kind = seg('Type', [{ value: 'operator', label: 'Operator' }, { value: 'menu', label: 'Menu' }, { value: 'tool', label: 'Tool' }],
			pi.settings.kind || 'operator', (k) => { pi.save({ kind: k }); query = ''; finder.input.value = ''; find(); drawParams(); });

		/* Params: typed form from the query.ops schema; JSON remains for
		   what the form does not cover (pointers, collections). */
		const paramsBox = h('div');
		const args = h('textarea', { class: 'pi-input pi-mono', rows: 3, style: { height: 'auto', padding: '8px 10px' }, placeholder: '{"type": "FILL"}' });
		const argsError = h('p', { class: 'pi-hint', role: 'alert', hidden: true, style: { color: '#F26B6B' } });
		const showJson = () => { args.value = pi.settings.args && Object.keys(pi.settings.args).length ? JSON.stringify(pi.settings.args) : ''; };
		showJson();
		args.addEventListener('change', () => {
			argsError.hidden = true;
			const fail = (text) => { argsError.textContent = text; argsError.hidden = false; };
			const text = args.value.trim();
			let value = {};
			if (text) {
				try { value = JSON.parse(text); } catch (e) { fail('Invalid JSON'); return; }
				if (!value || typeof value !== 'object' || Array.isArray(value)) { fail('An object { … } is required'); return; }
			}
			pi.save({ args: value });
			drawParams();
		});
		const advanced = h('details', {}, h('summary', { class: 'pi-hint', style: { cursor: 'pointer' } }, 'Arguments as JSON'), h('div', { class: 'pi-field', style: { marginTop: '8px' } }, args, argsError));
		function drawParams() {
			const idname = pi.settings.idname || '';
			const family = idname.split('.')[0];
			if ((pi.settings.kind || 'operator') !== 'operator' || !idname.includes('.')) { paramsBox.replaceChildren(); return; }
			pi.load(paramsBox, 'ops', { category: family }, (r) => {
				const op = (r.ops || []).find((o) => o.idname === idname);
				if (!op) { paramsBox.replaceChildren(PI.state('empty', { title: 'Operator unknown to Blender: ' + idname })); return; }
				paramsBox.replaceChildren(field('Parameters', PI.paramsForm(op.params, pi.settings.args, (values) => { pi.save({ args: values }); showJson(); }),
					'A parameter left empty keeps the Blender value.'));
			});
		}
		/* Python line equivalent to the press, to copy into the Blender console. */
		const py = (v) => {
			if (typeof v === 'boolean') return v ? 'True' : 'False';
			if (typeof v === 'string') return "'" + JSON.stringify(v).slice(1, -1).replace(/\\"/g, '"').replace(/'/g, "\\'") + "'";
			if (typeof v === 'number') return Number.isInteger(v) ? String(v) : String(v);
			if (Array.isArray(v)) {
				if (v.length && v.every((x) => typeof x === 'string')) return '{' + v.map(py).join(', ') + '}';
				return '(' + v.map(py).join(', ') + (v.length === 1 ? ',' : '') + ')';
			}
			if (v && typeof v === 'object') return '{' + Object.entries(v).map(([k, x]) => py(k) + ': ' + py(x)).join(', ') + '}';
			return 'None';
		};
		const callLine = () => {
			const s = pi.settings;
			const kind = s.kind || 'operator';
			if (!s.idname) return '';
			if (kind === 'menu') return 'bpy.ops.wm.call_menu(name=' + py(s.idname) + ')';
			if (kind === 'tool') return 'bpy.ops.wm.tool_set_by_id(name=' + py(s.idname) + ')';
			if (!s.idname.includes('.')) return '';
			const parts = s.execute ? [] : ["'INVOKE_DEFAULT'"];
			for (const [k, v] of Object.entries(s.args || {})) parts.push(k + '=' + py(v));
			return 'bpy.ops.' + s.idname + '(' + parts.join(', ') + ')';
		};
		const callText = h('code', { class: 'pi-mono pi-call-text' });
		const copy = h('button', { type: 'button', class: 'pi-button', onclick: () => {
			navigator.clipboard.writeText(callText.textContent).then(() => { copy.textContent = 'Copied'; setTimeout(() => { copy.textContent = 'Copy'; }, 1200); }, () => {
				const r = document.createRange(); r.selectNodeContents(callText); getSelection().removeAllRanges(); getSelection().addRange(r);
			});
		} }, 'Copy');
		const callBox = field('Call in Blender', h('div', { class: 'pi-call' }, callText, copy),
			'What the key does, to paste into the Blender Python console. The mode and editor chosen below are not included.');
		const drawCall = () => { const line = callLine(); callText.textContent = line; callBox.hidden = !line; };
		const save = pi.save.bind(pi);
		pi.save = (patch) => { const r = save(patch); drawCall(); return r; };

		const run = seg('Launch', [{ value: false, label: 'Like a keystroke' }, { value: true, label: 'Directly' }], !!pi.settings.execute, (v) => pi.save({ execute: v }));
		const mode = PI.pick([{ value: '', label: 'As is' }].concat(PI.SET_MODES.map(([id, m]) => ({ value: id, label: m.label }))),
			PI.setMode(pi.settings.mode), (value) => pi.save({ mode: value }), { label: 'Mode first', placeholder: 'Search a mode' });
		const editor = PI.pick([{ value: '', label: '3D Viewport' }], pi.settings.editor || '', (value) => pi.save({ editor: value }),
			{ label: 'Editor', placeholder: 'Search an editor' });
		pi.catalog('editors').then((r) => {
			editor.options = [{ value: '', label: '3D Viewport' }]
				.concat((r.editors || []).filter((e) => e.ui_type !== 'VIEW_3D').map((e) => ({ value: e.ui_type, label: e.label || e.ui_type })));
		}, () => {});
		opOnly.append(paramsBox, advanced,
			h('div', { class: 'pi-field' }, h('span', { class: 'pi-label' }, 'Launch'), run),
			h('div', { style: { display: 'grid', gridTemplateColumns: 'repeat(2, minmax(0, 1fr))', gap: '10px' } }, field('Mode first', mode), field('Editor', editor)));
		root.append(kind, finder, results, opOnly, callBox, field('Label', label), PI.lookPicker(pi), keyPreview(pi));
		find();
		drawParams();
		drawCall();
	};
})();
