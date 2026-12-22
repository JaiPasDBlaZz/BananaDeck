/* Shared base of the inspectors: connection to the host (Elgato app or OpenDeck), settings,
   bridge catalogs relayed by the plugin, mockup components and states.
   No dependency or build step: an inspector loads pi.css and pi.js, then calls
   PI.start({...}).

   Catalogs: the bridge refuses HTTP requests from an inspector (CORS), so they go through
   the plugin (`sendToPlugin`), which answers with `sendToPropertyInspector` (src/catalog.rs). */
(function () {
	'use strict';

	/* `mode.set` vocabulary → label and color, like the keys (src/modes.rs). */
	const MODES = {
		OBJECT: { label: 'Object', color: '#F2A65A' },
		EDIT: { label: 'Edit', color: '#7FD3F2' },
		SCULPT: { label: 'Sculpt', color: '#F08A66' },
		POSE: { label: 'Pose', color: '#9AD96B' },
		WEIGHT_PAINT: { label: 'Weight', color: '#EE8FC0' },
		VERTEX_PAINT: { label: 'Vertex', color: '#B79BF6' },
		TEXTURE_PAINT: { label: 'Texture', color: '#D39BF2' },
		SCULPT_CURVES: { label: 'Curves Sculpt', color: '#F08A66' },
		PAINT_GREASE_PENCIL: { label: 'GP Draw', color: '#3CCBA6' },
		EDIT_GREASE_PENCIL: { label: 'GP Edit', color: '#62C9D9' },
		SCULPT_GREASE_PENCIL: { label: 'Sculpt GP', color: '#F08A66' },
		VERTEX_GREASE_PENCIL: { label: 'Vertex GP', color: '#B79BF6' },
		WEIGHT_GREASE_PENCIL: { label: 'Weight GP', color: '#EE8FC0' },
		PARTICLE_EDIT: { label: 'Particles', color: '#F2D45A' }
	};
	/* Pages of some tools of a mode (src/pages.rs): rows of the page table only. */
	const TOOL_PAGES = {
		'SCULPT/MASK': { label: 'Sculpt: mask tools', color: '#F08A66' }
	};
	/* Modes a key can ask for: Grease Pencil edit has its page, but is `EDIT` for Blender. */
	const SET_MODES = Object.entries(MODES).filter(([id]) => id !== 'EDIT_GREASE_PENCIL');
	const setMode = (id) => id === 'EDIT_GREASE_PENCIL' ? 'EDIT' : id || '';

	/* Line icons (24 × 24), same paths as the keys. */
	const ICONS = {
		mode: 'M12 3l8 4.5v9L12 21l-8-4.5v-9zM12 12l8-4.5M12 12v9M12 12L4 7.5',
		brush: 'M3 17c4-4 6-9 9-9s3 7 9 3',
		operator: 'M4 20V10l6-6h10',
		radial: 'M12 4a8 8 0 1 0 0 16a8 8 0 1 0 0-16zM12 12l5-3',
		shortcut: 'M3 6h18v12H3zM7 10h.01M11 10h.01M15 10h.01M8 14h8',
		slot: 'M4 4h16v16H4z',
		script: 'M8 7l-5 5 5 5M16 7l5 5-5 5M14 4l-4 16',
		search: 'M11 4a7 7 0 1 0 0 14a7 7 0 1 0 0-14zM20 20l-4-4',
		plug: 'M9 7V3M15 7V3M7 7h10v4a5 5 0 0 1-10 0zM12 16v5M4 4l16 16',
		warn: 'M12 4l9 16H3zM12 10v4M12 17h.01',
		empty: 'M11 4a7 7 0 1 0 0 14a7 7 0 1 0 0-14zM20 20l-4-4M8 11h6'
	};

	/* DOM element: h('div', {class: 'x', onclick: f}, child, 'text'…). */
	function h(tag, attrs, ...children) {
		const el = document.createElement(tag);
		for (const [key, value] of Object.entries(attrs || {})) {
			if (value === undefined || value === null || value === false) continue;
			if (key.startsWith('on') && typeof value === 'function') el.addEventListener(key.slice(2), value);
			else if (key === 'style' && typeof value === 'object') Object.assign(el.style, value);
			else if (key in el && typeof value !== 'string') el[key] = value;
			else el.setAttribute(key, value === true ? '' : value);
		}
		for (const child of children.flat()) {
			if (child === undefined || child === null || child === false) continue;
			el.append(child instanceof Node ? child : document.createTextNode(String(child)));
		}
		return el;
	}

	function icon(name, color) {
		const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
		svg.setAttribute('viewBox', '0 0 24 24');
		svg.setAttribute('fill', 'none');
		svg.setAttribute('stroke', color || 'currentColor');
		svg.setAttribute('stroke-width', '1.75');
		svg.setAttribute('stroke-linecap', 'round');
		svg.setAttribute('stroke-linejoin', 'round');
		svg.setAttribute('aria-hidden', 'true');
		const path = document.createElementNS('http://www.w3.org/2000/svg', 'path');
		path.setAttribute('d', ICONS[name] || name);
		svg.append(path);
		return svg;
	}

	/* --- Components -------------------------------------------------------------- */

	/* Label + control. A <label> only around a simple field: around a
	   group of buttons, a click on the label would press the first button. */
	function field(label, control, hint) {
		const simple = control.matches && control.matches('input, select, textarea');
		const box = h(simple ? 'label' : 'div', { class: 'pi-field' }, h('span', { class: 'pi-label' }, label), control);
		if (hint) box.append(h('p', { class: 'pi-hint' }, hint));
		return box;
	}

	/* Button group: a single one pressed. `options`: [{value, label, color?}]. */
	function choice(kind, label, options, value, onChange) {
		const box = h('div', { class: kind, role: 'group', 'aria-label': label });
		let current = value;
		const draw = () => {
			box.replaceChildren(...options.map((o) => {
				const button = h('button', {
					type: 'button', 'aria-pressed': String(o.value === current),
					onclick: () => { if (o.value !== current) { current = o.value; draw(); onChange(o.value); } }
				});
				if (kind === 'pi-chips') {
					button.className = 'pi-chip';
					if (o.color) button.style.setProperty('--chip', o.color);
					button.append(h('span', { class: 'pi-dot' }));
				}
				button.append(o.label);
				return button;
			}));
		};
		draw();
		Object.defineProperty(box, 'value', { get: () => current, set: (v) => { current = v; draw(); } });
		box.setOptions = (next) => { options = next; draw(); };
		return box;
	}
	const seg = (label, options, value, onChange) => choice('pi-seg', label, options, value, onChange);
	const chips = (label, options, value, onChange) => choice('pi-chips', label, options, value, onChange);

	function search(placeholder, onInput) {
		const input = h('input', { type: 'search', placeholder, 'aria-label': placeholder, oninput: () => onInput(input.value.trim()) });
		const box = h('label', { class: 'pi-search' }, icon('search', '#9A9DA5'), input);
		box.input = input;
		return box;
	}

	/* Field with a list: click it to open the whole list, or type a few letters to filter
	   it. Arrows and Enter choose, Escape gives up. `options`: [{value, label, group?,
	   title?}], groups shown as titles in the full list. `opts`: {label (accessible name),
	   placeholder, disabled}. The box has `value`, `options` and `disabled`. */
	let pickCount = 0;
	function pick(options, value, onChange, opts) {
		const o = opts || {};
		const id = 'pi-pick-' + (++pickCount);
		let shown = [], at = 0;
		// A value missing from the list (another version, list not received yet) is shown as it is.
		const labelOf = (v) => (options.find((x) => x.value === v) || { label: String(v).split(':').pop() }).label;
		const input = h('input', { class: 'pi-input', role: 'combobox', 'aria-label': o.label, 'aria-expanded': 'false', 'aria-controls': id,
			autocomplete: 'off', spellcheck: 'false', placeholder: o.placeholder || 'Search', disabled: !!o.disabled });
		const list = h('div', { class: 'pi-list pi-pick-list', id, role: 'listbox', 'aria-label': o.label, hidden: true });
		const arrow = h('button', { type: 'button', class: 'pi-pick-open', tabIndex: -1, 'aria-label': 'Show the list', disabled: !!o.disabled,
			onmousedown: (e) => { e.preventDefault(); if (!list.hidden) close(); else if (document.activeElement === input) open(''); else input.focus(); } }, '▾');
		const box = h('div', { class: 'pi-pick' }, input, arrow, list);
		const rest = () => { if (list.hidden) input.value = labelOf(value); };
		function open(query) {
			shown = fuzzy(query, options, (x) => [x.label, (x.group || '') + ' ' + x.label]);
			at = query ? 0 : Math.max(0, shown.findIndex((x) => x.value === value));
			const rows = [];
			shown.forEach((x, i) => {
				// Groups only make sense in the full list: a search sorts by relevance.
				if (!query && x.group && (i === 0 || shown[i - 1].group !== x.group)) rows.push(h('span', { class: 'pi-group-title' }, x.group));
				rows.push(h('button', { type: 'button', class: 'pi-item', role: 'option', tabIndex: -1, title: x.title || null,
					onmousedown: (e) => { e.preventDefault(); choose(x.value); } },
					h('span', { class: 'pi-item-title' }, x.label), query && x.group ? h('span', { class: 'pi-item-sub' }, x.group) : null));
			});
			if (!shown.length) rows.push(h('span', { class: 'pi-hint' }, 'Nothing with this name.'));
			list.replaceChildren(...rows);
			list.hidden = false;
			input.setAttribute('aria-expanded', 'true');
			mark();
		}
		function mark() {
			list.querySelectorAll('.pi-item').forEach((row, i) => {
				row.setAttribute('aria-selected', String(i === at));
				if (i === at) row.scrollIntoView({ block: 'nearest' });
			});
		}
		function close() {
			list.hidden = true;
			input.setAttribute('aria-expanded', 'false');
			rest();
		}
		function choose(next) {
			const changed = next !== value;
			value = next;
			close();
			if (changed) onChange(next);
		}
		input.addEventListener('focus', () => { input.select(); open(''); });
		input.addEventListener('click', () => { if (list.hidden) open(''); });
		input.addEventListener('input', () => open(input.value.trim()));
		input.addEventListener('blur', close);
		input.addEventListener('keydown', (e) => {
			if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
				e.preventDefault();
				if (list.hidden) { open(''); return; }
				if (shown.length) at = (at + (e.key === 'ArrowDown' ? 1 : shown.length - 1)) % shown.length;
				mark();
			} else if (e.key === 'Enter' && !list.hidden) {
				e.preventDefault();
				if (shown[at]) choose(shown[at].value);
			} else if (e.key === 'Escape' && !list.hidden) {
				e.preventDefault();
				e.stopPropagation();
				close();
			}
		});
		Object.defineProperties(box, {
			value: { get: () => value, set: (v) => { value = v; rest(); } },
			// Kept open while the user types: the list under the text is drawn again.
			options: { set: (next) => { options = next; if (list.hidden) rest(); else open(input.value === labelOf(value) ? '' : input.value.trim()); } },
			disabled: { set: (off) => { input.disabled = arrow.disabled = !!off; } }
		});
		rest();
		return box;
	}

	/* State: 'loading' | 'offline' | 'empty' | 'error'. `action`: {label, run}. */
	function state(kind, opts) {
		const o = opts || {};
		if (kind === 'loading') {
			return h('div', { class: 'pi-state is-loading', role: 'status' },
				h('div', { class: 'pi-state-body', style: { flex: '1' } },
					h('span', {}, o.text || 'Reading from Blender…'),
					h('div', { class: 'pi-skeleton', 'aria-hidden': 'true' }, h('span'), h('span'), h('span'))));
		}
		const look = {
			offline: ['plug', '#F2A65A', "Blender can't be reached", 'Open Blender with the BananaDeck add-on enabled.'],
			empty: ['empty', '#9A9DA5', 'Nothing to show', ''],
			error: ['warn', '#F26B6B', 'Catalog unavailable', '']
		}[kind] || ['warn', '#F26B6B', '', ''];
		const body = h('div', { class: 'pi-state-body' },
			h('span', { class: 'pi-state-title' }, o.title || look[2]),
			(o.text || look[3]) && h('span', { class: 'pi-state-text' }, o.text || look[3]));
		if (o.action) body.append(h('button', { type: 'button', class: 'pi-button', onclick: o.action.run }, o.action.label));
		return h('div', { class: 'pi-state is-' + kind, role: kind === 'error' ? 'alert' : 'status' }, icon(look[0], look[1]), body);
	}

	/* --- Fuzzy search ----------------------------------------------------------------
	   Score of a text for a query: substring (better at a word start), otherwise
	   letters in order (better if consecutive); null if no match. */
	function fuzzyScore(query, text) {
		// Several words: each must match, in any order.
		const words = query.toLowerCase().trim().split(/\s+/).filter(Boolean);
		if (words.length > 1) {
			let total = 0;
			for (const w of words) {
				const sc = wordScore(w, String(text || '').toLowerCase());
				if (sc === null) return null;
				total += sc;
			}
			return total;
		}
		return wordScore(words[0] || '', String(text || '').toLowerCase());
	}

	function wordScore(q, t) {
		if (!q) return 0;
		if (!t) return null;
		const at = t.indexOf(q);
		if (at >= 0) {
			const wordStart = at === 0 || /[\s._\-/]/.test(t[at - 1]);
			return 1000 + (wordStart ? 400 : 0) - at * 4 - (t.length - q.length);
		}
		let score = 0, from = 0, run = 0;
		for (const c of q) {
			const i = t.indexOf(c, from);
			if (i < 0) return null;
			run = i === from ? run + 1 : 0;
			score += 10 + run * 8 + (i === 0 || /[\s._\-/]/.test(t[i - 1]) ? 15 : 0) - Math.min(i - from, 10);
			from = i + 1;
		}
		return score - t.length / 10;
	}

	/* Sorts `items` by the query: best score among `fields(item)` (texts). */
	function fuzzy(query, items, fields) {
		if (!query.trim()) return items.slice();
		const scored = [];
		for (const item of items) {
			let best = null;
			for (const text of fields(item)) {
				const sc = fuzzyScore(query, text);
				if (sc !== null && (best === null || sc > best)) best = sc;
			}
			if (best !== null) scored.push([best, item]);
		}
		return scored.sort((a, b) => b[0] - a[0]).map((x) => x[1]);
	}

	/* Latest choices (kept in the inspector, per list). */
	const recent = {
		get(list) { try { return JSON.parse(localStorage.getItem('banana-deck.recent.' + list) || '[]'); } catch (e) { return []; } },
		add(list, id) {
			try { localStorage.setItem('banana-deck.recent.' + list, JSON.stringify([id, ...recent.get(list).filter((x) => x !== id)].slice(0, 8))); } catch (e) { /* storage unavailable */ }
		}
	};

	/* --- Operator params form (query.ops schema) --------------------------------------
	   `params`: {name: {type, label, default, min, max, soft_min, soft_max, precision,
	   unit, subtype, array_length, enum, enum_items, enum_flag}}; `values`: the params
	   already set. A field left empty is not sent: Blender keeps its value.
	   `onChange(values)` receives the full object of the params set. */
	const UNITS = { LENGTH: 'm', ROTATION: '°', TIME: 's', MASS: 'kg', VELOCITY: 'm/s', ACCELERATION: 'm/s²', AREA: 'm²', VOLUME: 'm³' };
	const isAngle = (p) => p.unit === 'ROTATION' || p.subtype === 'ANGLE' || p.subtype === 'EULER';
	const show = (p, v) => (isAngle(p) ? v * 180 / Math.PI : v);
	const keep = (p, v) => (isAngle(p) ? v * Math.PI / 180 : v);
	const round = (v, digits) => Number(Number(v).toFixed(digits));
	const human = (p, v) => {
		if (v === undefined || v === null) return '';
		if (p.type === 'boolean') return v ? 'yes' : 'no';
		if (p.type === 'enum') {
			const label = (id) => ((p.enum_items || []).find((e) => e.id === id) || {}).label || id;
			return Array.isArray(v) ? (v.length ? v.map(label).join(', ') : 'none') : label(v);
		}
		if (Array.isArray(v)) return v.map((x) => human(Object.assign({}, p, { array_length: 0 }), x)).join(' · ');
		if (p.type === 'float') return String(round(show(p, v), Math.min(p.precision ?? 3, 4))) + (UNITS[p.unit] ? ' ' + UNITS[p.unit] : '');
		return String(v);
	};

	function paramsForm(params, values, onChange) {
		const current = Object.assign({}, values || {});
		const set = (name, value) => {
			if (value === undefined) delete current[name]; else current[name] = value;
			onChange(Object.assign({}, current));
		};
		const box = h('div', { class: 'pi-params' });
		const names = Object.keys(params || {}).filter((n) => ['boolean', 'int', 'float', 'string', 'enum'].includes(params[n].type));
		if (!names.length) {
			box.append(h('p', { class: 'pi-hint' }, 'This operator has no adjustable parameter.'));
			return box;
		}
		for (const name of names) {
			const p = params[name];
			const label = p.label || name;
			const slot = h('div', { class: 'pi-param-control' });
			const reset = h('button', {
				type: 'button', class: 'pi-reset', title: 'Back to the Blender value', 'aria-label': 'Back to the Blender value for ' + label,
				onclick: () => { set(name, undefined); draw(); }
			}, '×');
			const draw = () => {
				reset.hidden = !Object.prototype.hasOwnProperty.call(current, name);
				slot.replaceChildren(paramControl(p, current[name], (v) => { set(name, v); reset.hidden = v === undefined; }), reset);
			};
			draw();
			box.append(h('div', { class: 'pi-param', title: p.description || '' },
				h('span', { class: 'pi-param-name' }, label), slot,
				h('span', { class: 'pi-param-default' }, p.default !== undefined ? 'Blender: ' + human(p, p.default) : '')));
		}
		return box;
	}

	function paramControl(p, value, onValue) {
		if (p.type === 'boolean') {
			return pick([{ value: '', label: '—' }, { value: 'true', label: 'Yes' }, { value: 'false', label: 'No' }],
				value === undefined ? '' : String(!!value), (v) => onValue(v === '' ? undefined : v === 'true'), { label: p.label || p.name });
		}
		if (p.type === 'enum' && p.enum_flag) {
			const chosen = new Set(Array.isArray(value) ? value : []);
			const items = p.enum_items || (p.enum || []).map((id) => ({ id, label: id }));
			return h('div', { class: 'pi-chips' }, ...items.map((e) => {
				const b = h('button', { type: 'button', class: 'pi-chip', 'aria-pressed': String(chosen.has(e.id)), title: e.description || '', onclick: () => {
					chosen.has(e.id) ? chosen.delete(e.id) : chosen.add(e.id);
					b.setAttribute('aria-pressed', String(chosen.has(e.id)));
					onValue([...chosen].sort());
				} }, e.label);
				return b;
			}));
		}
		if (p.type === 'enum') {
			const items = p.enum_items || (p.enum || []).map((id) => ({ id, label: id }));
			return pick([{ value: '', label: '—' }].concat(items.map((e) => ({ value: e.id, label: e.label, title: e.description || '' }))),
				value === undefined ? '' : value, (v) => onValue(v || undefined), { label: p.label || p.name });
		}
		if (p.type === 'string') {
			const input = h('input', { class: 'pi-input', value: value ?? '', placeholder: p.default || '' });
			input.onchange = () => onValue(input.value === '' ? undefined : input.value);
			return input;
		}
		// Number, or array of numbers (vector, color…).
		const count = p.array_length || 0;
		const parse = (text) => {
			const n = Number(String(text).replace(',', '.'));
			if (text === '' || !Number.isFinite(n)) return undefined;
			let v = keep(p, n);
			if (p.type === 'int') v = Math.round(v);
			if (typeof p.min === 'number') v = Math.max(p.min, v);
			if (typeof p.max === 'number') v = Math.min(p.max, v);
			return v;
		};
		const fmt = (v) => (v === undefined || v === null ? '' : String(p.type === 'int' ? v : round(show(p, v), 6)));
		const unit = UNITS[p.unit];
		const input = (v, placeholder, change) => {
			const el = h('input', { class: 'pi-input pi-number', inputmode: 'decimal', value: fmt(v), placeholder: fmt(placeholder) });
			el.onchange = () => change(el.value.trim());
			return el;
		};
		if (count) {
			const values = Array.isArray(value) ? value.slice() : null;
			const base = Array.isArray(p.default) ? p.default : new Array(count).fill(0);
			const inputs = base.map((d, i) => input(values ? values[i] : undefined, d, () => {
				const all = inputs.map((el, j) => (el.value.trim() === '' ? undefined : parse(el.value.trim())));
				onValue(all.every((x) => x === undefined) ? undefined : all.map((x, j) => (x === undefined ? base[j] : x)));
			}));
			return h('div', { class: 'pi-vector' }, ...inputs);
		}
		const el = input(value, p.default, (text) => onValue(parse(text)));
		return unit ? h('span', { class: 'pi-unit' }, el, h('span', {}, unit)) : el;
	}

	/* --- Link with the host and the plugin ------------------------------------------ */

	class Inspector {
		constructor(options) {
			this.options = options;
			this.settings = {};
			this.online = null;
			this.pending = new Map();
			this.nextId = 1;
			this.cache = new Map();
			this.settingsListeners = [];
			this.statusListeners = [];
			this.keyListeners = [];
			this.runListeners = [];
			this.stale = new Map();
		}

		connect(port, uuid, registerEvent, info, actionInfo) {
			const parsed = JSON.parse(actionInfo);
			this.context = uuid;
			this.action = parsed.action;
			this.settings = (parsed.payload && parsed.payload.settings) || {};
			this.info = JSON.parse(info || '{}');
			this.socket = new WebSocket('ws://127.0.0.1:' + port);
			this.socket.onopen = () => {
				this.send({ event: registerEvent, uuid });
				this.watchStatus();
				if (this.options.ready) this.options.ready(this);
				// Always at the bottom, even if the page adds its content later.
				const panel = settingsPanel(this);
				document.body.append(panel);
				new MutationObserver(() => { if (document.body.lastElementChild !== panel) document.body.append(panel); })
					.observe(document.body, { childList: true });
			};
			this.socket.onmessage = (message) => this.receive(JSON.parse(message.data));
		}

		send(message) {
			if (this.socket && this.socket.readyState === WebSocket.OPEN) this.socket.send(JSON.stringify(message));
		}

		receive(data) {
			if (data.event === 'didReceiveSettings') {
				this.settings = (data.payload && data.payload.settings) || {};
				this.settingsListeners.forEach((f) => f(this.settings));
				return;
			}
			if (data.event !== 'sendToPropertyInspector') return;
			const payload = data.payload || {};
			if (payload.key && payload.id === undefined) { this.keyListeners.forEach((f) => f(payload.key)); return; }
			if (payload.run && payload.id === undefined) { this.runListeners.forEach((f) => f(payload.run)); return; }
			const waiting = this.pending.get(payload.id);
			if (!waiting) return;
			this.pending.delete(payload.id);
			clearTimeout(waiting.timer);
			if (payload.error) {
				const error = new Error(payload.error);
				error.offline = !!payload.offline;
				if (error.offline) this.setOnline(false);
				waiting.reject(error);
			} else {
				waiting.resolve(payload);
			}
		}

		/* Request to the plugin; rejected after `timeout` ms without an answer. */
		request(payload, timeout) {
			const id = this.nextId++;
			return new Promise((resolve, reject) => {
				const timer = setTimeout(() => {
					this.pending.delete(id);
					reject(new Error('the plugin does not answer'));
				}, timeout || 8000);
				this.pending.set(id, { resolve, reject, timer });
				this.send({ event: 'sendToPlugin', action: this.action, context: this.context, payload: Object.assign({ id }, payload) });
			});
		}

		/* Bridge catalog (`brushes`, `brush_previews`, `ops`, `menus`, `editors`,
		   `radial_controls`, `keymap`); kept for the inspector's lifetime. Offline, the
		   plugin returns the last known one: `staleSince(name, params)` then gives its date. */
		catalog(name, params, opts) {
			const key = name + JSON.stringify(params || {});
			if (!(opts && opts.fresh) && this.cache.has(key)) return this.cache.get(key);
			const promise = this.request({ request: 'catalog', name, params: params || {} }, opts && opts.timeout).then((p) => {
				if (p.stale) { this.stale.set(key, p.saved_at || 0); this.setOnline(false); }
				else { this.stale.delete(key); this.setOnline(true); }
				return p.result;
			});
			promise.catch(() => this.cache.delete(key));
			this.cache.set(key, promise);
			return promise;
		}

		/* Loads a catalog into `box`: skeleton, then `render(result)`, or the offline /
		   error state with a retry button. */
		load(box, name, params, render, opts) {
			const run = (fresh) => {
				box.replaceChildren(state('loading', { text: opts && opts.loading }));
				this.catalog(name, params, { fresh }).then((result) => {
					render(result);
					const since = this.staleSince(name, params);
					if (since !== null) box.prepend(staleBanner(since, () => run(true)));
				}, (error) => {
					const retry = { label: 'Retry', run: () => run(true) };
					box.replaceChildren(error.offline
						? state('offline', { text: opts && opts.offlineText, action: retry })
						: state('error', { text: 'The bridge answered: “' + error.message + '”.', action: retry }));
				});
			};
			run(false);
		}

		staleSince(name, params) {
			const key = name + JSON.stringify(params || {});
			return this.stale.has(key) ? this.stale.get(key) : null;
		}

		/* What the key shows: requested once, then pushed by the plugin on every
		   change. `f({image, title})`. */
		onKey(f) {
			this.keyListeners.push(f);
			this.request({ request: 'key' }, 3000).then((p) => { if (p.key) f(p.key); }, () => {});
		}

		/* Saves settings (merged with the current ones). */
		save(patch) {
			this.settings = Object.assign({}, this.settings, patch);
			this.send({ event: 'setSettings', context: this.context, payload: this.settings });
		}

		/* Outcome of a Script key pressed while its inspector is open. */
		onRun(f) { this.runListeners.push(f); }

		onSettings(f) { this.settingsListeners.push(f); }
		onStatus(f) { this.statusListeners.push(f); if (this.online !== null) f(this.online); }

		setOnline(online) {
			if (online === this.online) return;
			this.online = online;
			this.statusListeners.forEach((f) => f(online));
		}

		/* Bridge state: requested on opening, then every 3 s. */
		watchStatus() {
			const poll = () => this.request({ request: 'status' }, 3000)
				.then((p) => this.setOnline(!!(p.status && p.status.online)), () => this.setOnline(false));
			poll();
			this.statusTimer = setInterval(poll, 3000);
		}
	}

	/* “Last known catalog” banner (Blender offline). */
	function staleBanner(savedAt, retry) {
		const when = savedAt ? new Date(savedAt * 1000).toLocaleString([], { dateStyle: 'short', timeStyle: 'short' }) : '';
		return h('div', { class: 'pi-stale', role: 'status' },
			h('span', {}, 'Blender offline: last known list' + (when ? ' (' + when + ')' : '') + '.'),
			h('button', { type: 'button', class: 'pi-link', onclick: retry }, 'Retry'));
	}

	/* Live preview of the key (image rendered by the plugin). */
	function keyPreview(pi, caption) {
		const img = h('img', { class: 'pi-key-image', alt: '' });
		const box = h('div', { class: 'pi-key' }, img, h('span', { class: 'pi-hint' }, caption || 'On the key'));
		box.hidden = true;
		pi.onKey((key) => { if (key.image) { img.src = key.image; box.hidden = false; } });
		return box;
	}

	/* Key appearance (#37): icon derived from the action or forced from the
	   catalog, caption can be hidden. Settings `icon` (empty: automatic) and `hide_detail`. */
	function lookPicker(pi) {
		const svg = (d) => {
			const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
			s.setAttribute('viewBox', '0 0 24 24');
			s.setAttribute('aria-hidden', 'true');
			s.innerHTML = '<path fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" d="' + d + '"/>';
			return s;
		};
		// The image the icon pack in use has for this icon, otherwise the built-in drawing.
		const pic = (i) => i.image ? h('img', { src: i.image, alt: '' }) : svg(i.d);
		let icons = [];
		let auto = null;
		let query = '';
		const now = h('div', { class: 'pi-look-now' });
		const reset = h('button', { type: 'button', class: 'pi-button', onclick: () => { pi.save({ icon: '' }); draw(); } }, 'Back to automatic');
		const grid = h('div', { class: 'pi-grid pi-icons', role: 'listbox', 'aria-label': 'Icons' });
		const finder = search('Search an icon', (q) => { query = q; drawGrid(); });
		const picker = h('div', { class: 'pi-look-picker' }, finder, h('div', { class: 'pi-scroll' }, grid));
		picker.hidden = true;
		const toggle = h('button', { type: 'button', class: 'pi-button', 'aria-expanded': 'false', onclick: () => {
			picker.hidden = !picker.hidden;
			toggle.setAttribute('aria-expanded', String(!picker.hidden));
			toggle.textContent = picker.hidden ? 'Choose an icon' : 'Close';
			if (!picker.hidden) { drawGrid(); finder.input.focus(); }
		} }, 'Choose an icon');
		const hide = h('input', { type: 'checkbox', checked: !!pi.settings.hide_detail, onchange: () => pi.save({ hide_detail: hide.checked }) });
		const byName = (n) => icons.find((i) => i.name === n);
		function draw() {
			const forced = (pi.settings.icon || '').trim();
			const shown = byName(forced) || byName(auto);
			now.replaceChildren(
				h('span', { class: 'pi-tile-pic' }, shown ? pic(shown) : h('span', { class: 'pi-hint' }, 'Aa')),
				h('span', { class: 'pi-look-text' },
					h('b', {}, shown ? shown.label : 'Initials'),
					h('span', { class: 'pi-hint' }, forced ? 'Chosen icon' : 'Automatic, from the action')));
			reset.hidden = !forced;
			hide.checked = !!pi.settings.hide_detail;
			if (!picker.hidden) drawGrid();
		}
		function drawGrid() {
			const forced = (pi.settings.icon || '').trim();
			const list = query ? fuzzy(query, icons, (i) => [i.label, i.name]) : icons;
			grid.replaceChildren(...(list.length ? list.map((i) => h('button', {
				type: 'button', class: 'pi-tile', role: 'option', title: i.label,
				'aria-selected': String(i.name === (forced || auto)),
				onclick: () => { pi.save({ icon: i.name === auto ? '' : i.name }); draw(); }
			}, h('span', { class: 'pi-tile-pic' }, pic(i)), h('span', { class: 'pi-tile-name' }, i.label + (i.name === auto ? ' (auto)' : '')))) : [state('empty', { text: 'No icon for “' + query + '”' })]));
		}
		const load = () => pi.request({ request: 'icons' }).then((r) => { icons = r.icons || []; auto = r.auto || null; draw(); }).catch(() => {});
		load();
		// The action changed (idname, keys…): so did the derived icon.
		pi.onKey(() => load());
		pi.onSettings(() => draw());
		return h('div', { class: 'pi-look' },
			h('div', { class: 'pi-field' }, h('span', { class: 'pi-label' }, 'Icon'), now, h('div', { class: 'pi-row' }, toggle, reset), picker),
			h('label', { class: 'pi-check' }, hide, h('span', {}, h('b', {}, 'Hide the caption'), ' Only the icon and the label stay on the key.')));
	}

	/* Icon packs (`packs` request, src/packs.rs): the pack in use on every page, a .zip to
	   add, a pack to create from the built-in icons. `setPack(id)` stores the choice. */
	function packPicker(pi, setPack) {
		let data = null;
		let busy = false;
		const list = h('div', { class: 'pi-packs', role: 'radiogroup', 'aria-label': 'Icon pack' });
		const note = h('p', { class: 'pi-hint', role: 'status' });
		const problems = h('details', { class: 'pi-pack-problems', hidden: true });
		const say = (text, kind) => { note.textContent = text || ''; note.className = 'pi-hint' + (kind ? ' is-' + kind : ''); };
		const ask = (what, timeout) => pi.request({ request: 'packs', do: what }, timeout);
		const show = (r) => { data = r; draw(); return r; };
		const run = (what, timeout, done) => {
			if (busy) return;
			busy = true;
			draw();
			ask(what, timeout).then((r) => { show(r); done(r); }, (error) => say(error.message, 'warn'))
				.finally(() => { busy = false; draw(); });
		};
		const choose = (id) => { data.active = id; draw(); say(''); setPack(id); };
		const button = (label, onclick) => h('button', { type: 'button', class: 'pi-button', onclick }, label);
		const add = button('Add a pack (.zip)', () => run('add', 3600000, (r) => {
			if (r.cancelled) return;
			choose(r.added);
			say('Pack added and in use.', 'ok');
		}));
		const create = button('Create my pack', () => run('create', 20000, (r) => {
			choose(r.created);
			say('Your pack is in use and its folder is open: change the images you want, then click Refresh.', 'ok');
		}));
		const refresh = button('Refresh', () => run('refresh', 20000, () => say('Images read again.', 'ok')));
		const open = button('Open the folder', () => run('open', 20000, () => {}));
		const share = button('Share this pack', () => run('share', 20000, (r) => {
			const file = r.shared.file.split(/[\\/]/).pop();
			say(file + ' is ready, with ' + r.shared.count + (r.shared.count === 1 ? ' icon' : ' icons') + ': its folder is open. '
				+ r.shared.notes.join(' ') + ' Send the file on the BananaDeck Discord.', r.shared.notes.length ? 'warn' : 'ok');
		}));
		function draw() {
			for (const b of [add, create, refresh, open]) b.disabled = busy;
			if (!data) return;
			// Only a pack of the user's can be shared.
			const mine = data.packs.find((q) => q.id === data.active && q.id && !q.bundled);
			share.hidden = !mine;
			share.disabled = busy;
			const known = data.packs.some((q) => q.id === data.active);
			list.replaceChildren(...data.packs.map((q) => {
				const on = q.id === data.active;
				const radio = h('input', { type: 'radio', name: 'pi-pack', checked: on, onchange: () => choose(q.id) });
				const text = !q.id ? 'Line icons' : [q.bundled ? 'Comes with BananaDeck' : q.author ? 'By ' + q.author : 'Added by you',
					q.count + (q.count === 1 ? ' icon' : ' icons'), q.license].filter(Boolean).join(' · ');
				return h('label', { class: 'pi-pack' + (on ? ' is-on' : ''), title: q.description || '' }, radio,
					h('span', { class: 'pi-pack-text' }, h('b', {}, q.name), h('span', { class: 'pi-hint' }, text)),
					h('span', { class: 'pi-pack-samples', 'aria-hidden': 'true' }, ...q.samples.map((src) => h('img', { src, alt: '' }))));
			}));
			if (!known) list.append(h('p', { class: 'pi-hint is-warn' }, 'The pack “' + data.active + '” is not in the folder any more: the keys show the built-in icons.'));
			const current = data.packs.find((q) => q.id === data.active);
			const wrong = (current && current.problems) || [];
			problems.hidden = !wrong.length;
			problems.replaceChildren(h('summary', {}, wrong.length + (wrong.length === 1 ? ' file' : ' files') + ' of this pack not used'),
				h('ul', {}, ...wrong.map((text) => h('li', {}, text))));
		}
		const box = h('div', { class: 'pi-field' }, list, h('div', { class: 'pi-buttons' }, add, create), h('div', { class: 'pi-buttons' }, refresh, open), h('div', { class: 'pi-buttons' }, share), note, problems,
			h('p', { class: 'pi-hint' }, 'A pack is a folder or a .zip of SVG or PNG images named like the icons. “Create my pack” copies all the current icons into a folder, ready to change. Every key follows your choice at once, even with Blender closed.'));
		box.load = () => ask('list', 8000).then(show, () => {});
		// Chosen elsewhere (another inspector, the add-on).
		box.setActive = (id) => { if (data && data.active !== id) { data.active = id; box.load(); } };
		return box;
	}

	/* Global plugin settings (#38): collapsed panel at the bottom of each inspector.
	   Bridge address (reconnects without restarting), pages per mode, log. */
	function settingsPanel(pi) {
		let data = null;
		let timer = null;
		let drawn = '';
		const chip = h('span', { class: 'pi-conn' }, h('span', { class: 'pi-dot' }), h('span', {}, '…'));
		const summary = h('summary', { class: 'pi-settings-head' }, h('span', {}, 'Plugin settings'), chip);
		const url = h('input', { class: 'pi-input pi-mono', spellcheck: 'false', 'aria-label': 'Bridge address',
			onkeydown: (e) => { if (e.key === 'Enter') test(); } });
		const testBtn = h('button', { type: 'button', class: 'pi-button', onclick: () => test() }, 'Test');
		const status = h('p', { class: 'pi-hint', role: 'status' });
		const env = h('p', { class: 'pi-hint' });
		const follow = h('input', { type: 'checkbox', onchange: () => set({ follow: follow.checked }) });
		const followEditors = h('input', { type: 'checkbox', onchange: () => set({ follow_editors: followEditors.checked }) });
		const profile = h('input', { class: 'pi-input', 'aria-label': 'Profile', onchange: () => set({ profile: profile.value.trim() }) });
		// Elgato app: profile installed from Blender (src/imports.rs).
		const imports = h('input', { type: 'checkbox', onchange: () => set({ use_imports: imports.checked }) });
		const importsBox = h('label', { class: 'pi-check' }, imports, h('span', {}, h('b', {}, 'Use the pages installed from Blender'), ' Unchecked: the pages of the plugin.'));
		const decks = h('div', { class: 'pi-pages' });
		const rows = h('div', { class: 'pi-pages' });
		const editorRows = h('div', { class: 'pi-pages' });
		const logPath = h('code', { class: 'pi-mono pi-call-text' });
		const copy = h('button', { type: 'button', class: 'pi-button', onclick: () => {
			navigator.clipboard.writeText(logPath.textContent).then(() => { copy.textContent = 'Copied'; setTimeout(() => { copy.textContent = 'Copy'; }, 1200); }, () => {});
		} }, 'Copy');
		// Linux: the method depends on the desktop (src/keyboard/linux.rs).
		const keystrokes = h('code', { class: 'pi-mono pi-call-text' });
		const keystrokesBox = field('Keystrokes sent through', h('div', { class: 'pi-call' }, keystrokes));
		const logBox = field('Plugin log', h('div', { class: 'pi-call' }, logPath, copy));
		const packs = packPicker(pi, (id) => set({ icon_pack: id }));
		const body = h('div', { class: 'pi-settings-body' },
			h('div', { class: 'pi-group-title' }, 'Icon pack'),
			packs,
			h('div', { class: 'pi-group-title' }, 'BlueBerry'),
			field('Address', h('div', { class: 'pi-unit' }, url, testBtn)), status, env,
			h('div', { class: 'pi-group-title' }, 'Stream Decks with the Blender pages'),
			decks,
			h('p', { class: 'pi-hint' }, 'Unchecked: no Blender page is added or shown on it. Its current pages are kept.'),
			h('div', { class: 'pi-group-title' }, 'Pages per mode'),
			h('label', { class: 'pi-check' }, follow, h('span', {}, h('b', {}, 'Switch pages when the mode changes'))),
			h('label', { class: 'pi-check' }, followEditors, h('span', {}, h('b', {}, 'Also for the editor under the mouse'), ' Unchecked: the modes only.')),
			field('Profile', profile, 'Pages “Profile/0”, “Profile/1”… in OpenDeck, profile with the same name in Elgato.'),
			importsBox,
			rows,
			h('p', { class: 'pi-hint' }, 'A mode without a page stays on the current page.'),
			h('div', { class: 'pi-group-title' }, 'Pages per editor'),
			editorRows,
			h('p', { class: 'pi-hint' }, 'Used while the mouse is over that editor. “Follow mode”: the editor keeps the page of the current mode. With OpenDeck, a missing page is created from the bundled one.'),
			keystrokesBox,
			logBox);
		const panel = h('details', { class: 'pi-settings' }, summary, body);

		function draw() {
			if (!data) return;
			const g = data.globals;
			const online = data.status && data.status.online;
			chip.className = 'pi-conn ' + (online ? 'is-online' : 'is-offline');
			chip.lastChild.textContent = online ? 'Connected' : 'Unreachable';
			if (document.activeElement !== url) url.value = g.bridge || '';
			url.placeholder = data.default_url;
			status.textContent = online
				? 'Connected to ' + data.status.server + ' (' + data.url + ').'
				: 'No answer from ' + data.url + '. Is Blender open, with the BananaDeck add-on enabled? Retrying automatically.';
			status.className = 'pi-hint ' + (online ? 'is-ok' : 'is-warn');
			env.hidden = !data.env;
			env.textContent = data.env ? 'The BANANA_DECK_BRIDGE variable forces ' + data.env + ': the address above is used without it.' : '';
			follow.checked = !!g.follow;
			followEditors.checked = g.follow_editors !== false;
			followEditors.disabled = !g.follow;
			importsBox.hidden = !Object.keys(g.imports || {}).length;
			imports.checked = !!g.use_imports;
			if (document.activeElement !== profile) profile.value = g.profile || '';
			keystrokesBox.hidden = !data.keystrokes;
			keystrokes.textContent = data.keystrokes || '';
			logBox.hidden = !data.log;
			logPath.textContent = data.log || '';
			packs.setActive(g.icon_pack || '');
			// Rebuilt only when they change: the state is read again every 3 s, and a
			// list replaced while it is open closes under the pointer.
			const lists = JSON.stringify([data.decks, g.decks_off, g.follow, g.follow_editors, g.modes, g.editors]);
			if (lists === drawn) return;
			drawn = lists;
			decks.replaceChildren(...(data.decks || []).map((d) => {
				const on = h('input', { type: 'checkbox', checked: d.on, onchange: () => {
					const others = (g.decks_off || []).filter((id) => id !== d.id);
					set({ decks_off: on.checked ? others : others.concat(d.id) });
				} });
				return h('label', { class: 'pi-check' }, on, h('span', {}, h('b', {}, d.name || d.id), d.name ? ' ' + d.id : ''));
			}));
			const pageOptions = (none, count, usual) => [{ value: '', label: none }]
				.concat(Array.from({ length: count }, (_, i) => ({ value: String(i), label: 'Page ' + i + (i === usual ? ' (default)' : '') })));
			rows.replaceChildren(...g.modes.map((r) => {
				const m = MODES[r.mode] || TOOL_PAGES[r.mode] || { label: r.mode, color: '#9A9DA5' };
				const none = TOOL_PAGES[r.mode] ? 'Follow mode' : 'None';
				const select = pick(pageOptions(none, Math.max(13, r.default + 1, (r.page ?? 0) + 1), r.default), r.page === null ? '' : String(r.page), (v) => {
					const modes = {};
					for (const x of g.modes) modes[x.mode] = x.page;
					modes[r.mode] = v === '' ? null : Number(v);
					set({ modes });
				}, { label: 'Page of mode ' + m.label, disabled: !g.follow });
				return h('div', { class: 'pi-page-row' }, h('span', { class: 'pi-dot', style: { background: m.color } }), h('span', { class: 'pi-page-mode' }, m.label), select);
			}));
			editorRows.replaceChildren(...(g.editors || []).map((r) => {
				const select = pick(pageOptions('Follow mode', Math.max(40, (r.page ?? 0) + 1), r.default), r.page === null ? '' : String(r.page), (v) => {
					const editors = {};
					for (const x of g.editors) editors[x.editor] = x.page;
					editors[r.editor] = v === '' ? null : Number(v);
					set({ editors });
				}, { label: 'Page of editor ' + r.label, disabled: !g.follow || g.follow_editors === false });
				return h('div', { class: 'pi-page-row' }, h('span', { class: 'pi-dot', style: { background: '#9A9DA5' } }), h('span', { class: 'pi-page-mode' }, r.label), select);
			}));
		}
		const load = (extra) => pi.request(Object.assign({ request: 'globals' }, extra || {}), 4000)
			.then((r) => { data = r; draw(); return r; });
		const set = (patch) => load({ set: patch }).catch(() => {});
		// New address: the plugin reconnects to it right away; we follow for a few seconds.
		async function test() {
			testBtn.disabled = true;
			status.className = 'pi-hint';
			status.textContent = 'Connecting to ' + (url.value.trim() || data && data.default_url) + '…';
			try {
				await load({ set: { bridge: url.value.trim() } });
				for (let i = 0; i < 8 && !(data.status && data.status.online); i++) {
					await new Promise((r) => setTimeout(r, 500));
					await load();
				}
			} catch (e) { status.textContent = 'The plugin does not answer.'; }
			testBtn.disabled = false;
		}
		panel.addEventListener('toggle', () => {
			clearInterval(timer);
			if (panel.open) { load().catch(() => {}); packs.load(); timer = setInterval(() => load().catch(() => {}), 3000); }
		});
		load().catch(() => {});
		return panel;
	}

	/* Mockup header: icon, name, bridge state. */
	function header(pi, options) {
		const conn = h('span', { class: 'pi-conn', role: 'status' }, h('span', { class: 'pi-dot' }), h('span', {}, '…'));
		pi.onStatus((online) => {
			conn.className = 'pi-conn ' + (online ? 'is-online' : 'is-offline');
			conn.lastChild.textContent = online ? 'Blender' : 'Offline';
		});
		return h('div', { class: 'pi-head' }, icon(options.icon || 'operator', options.accent), h('span', { class: 'pi-title' }, options.title), conn);
	}

	/* Entry point: `options` = {title, icon, accent, ready(pi)}. The header is added
	   at the top of the body; `ready` is called once the connection to the host is open. */
	function start(options) {
		const pi = new Inspector(options);
		document.body.prepend(header(pi, options));
		window.connectElgatoStreamDeckSocket = (...args) => pi.connect(...args);
		return pi;
	}

	window.PI = { start, h, icon, field, seg, chips, search, pick, state, paramsForm, keyPreview, lookPicker, packPicker, fuzzy, recent, MODES, SET_MODES, setMode, ICONS };
})();
