import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { createCompiler } from '@pandacss/compiler'
import { describe, expect, it } from 'vitest'
import { createSourceTransformer } from '../src'
import { bundle, createFixtureCompiler } from './fixtures/styled-system'

describe('transformed source tree shaking', () => {
  it('drops unused transformed recipe factories and their runtime', async () => {
    const compiler = createFixtureCompiler()
    const transformed = createSourceTransformer(compiler).transformSource({
      path: 'src/app.tsx',
      source: [
        "import { styled } from '@panda/jsx'",
        "import { cva, sva } from '@panda/css'",
        "const Card = styled('article', { base: { bg: 'red', borderRadius: 'xl' } })",
        "const button = cva({ base: { bg: 'red' } })",
        "const slots = sva({ slots: ['root'], base: { root: { bg: 'red' } } })",
        'export function App() { return <Card /> }',
      ].join('\n'),
    })

    const code = await bundle(compiler, transformed.code)

    expect(code).toMatchInlineSnapshot(`
      "import "react";
      import { jsx } from "react/jsx-runtime";
      //#region entry.tsx
      function App() {
      	return /* @__PURE__ */ jsx("article", { className: "bg_red bdr_xl" });
      }
      //#endregion
      export { App };
      "
    `)
  })

  it('ships only the recipe surface helper for an exported recipe, not the cva runtime', async () => {
    const compiler = createFixtureCompiler()
    const transformed = createSourceTransformer(compiler).transformSource({
      path: 'src/button.ts',
      source: [
        "import { cva } from '@panda/css'",
        'export const button = cva({',
        "  base: { bg: 'red' },",
        "  variants: { rounded: { true: { borderRadius: 'xl' } } },",
        '})',
      ].join('\n'),
    })

    const code = await bundle(compiler, transformed.code)

    expect(code).toMatchInlineSnapshot(`
      "//#region \\0pandacss:internal:css
      var z = "_";
      var X = 2048;
      var M = 32;
      var G = 33;
      var _ = 4;
      function H(e = X) {
      	let o = 0, t = /* @__PURE__ */ new Map(), s = /* @__PURE__ */ new Map(), r = (i, n) => {
      		t.set(i, n), ++o > e && (o = 0, s = t, t = /* @__PURE__ */ new Map());
      	};
      	return {
      		get(i) {
      			let n = t.get(i);
      			return n === void 0 && (n = s.get(i)) !== void 0 && r(i, n), n;
      		},
      		set: r
      	};
      }
      function W(e, o, t, s) {
      	let r = 0, i = e.length > 0, n = 0;
      	for (let l = 0; l <= e.length; l++) {
      		let a = l === e.length ? M : e.charCodeAt(l);
      		if (a !== M && (a < 9 || a > 13)) continue;
      		if ((a !== M || l === n) && (i = !1), l === n) {
      			n = l + 1;
      			continue;
      		}
      		let C = s + r * _;
      		r++, t[C] = n, t[C + 1] = l, t[C + 2] = -1;
      		let m = l;
      		e.charCodeAt(m - 1) === G && m--;
      		let u = 0, y = n;
      		for (let R = n; R < m; R++) {
      			let g = e.charCodeAt(R);
      			g === 91 ? u++ : g === 93 ? u-- : g === 58 && u === 0 && (y = R + 1);
      		}
      		let f = e.indexOf(o, y);
      		if (f > y && f < m) {
      			let R = 2166136261;
      			for (let g = n; g < f; g++) R = Math.imul(R ^ e.charCodeAt(g), 16777619);
      			t[C + 2] = f, t[C + 3] = R;
      		}
      		n = l + 1;
      	}
      	return i ? r : -r;
      }
      function K(e = {}) {
      	let o = e.separator ?? z, t = H(), s = H(512), r = [], i = /* @__PURE__ */ new Int32Array(256), n = /* @__PURE__ */ new Int32Array(64), l = /* @__PURE__ */ new Int32Array(64), a = 128, C = new Int32Array(a), m = new Int32Array(a), u = 0;
      	function y(c) {
      		if (c) if (typeof c == "string") r.push(c);
      		else for (let d = 0; d < c.length; d++) y(c[d]);
      	}
      	function f(c) {
      		if (c <= n.length) return;
      		let d = n.length;
      		for (; d < c;) d *= 2;
      		let w = (S, b) => {
      			let p = new Int32Array(b);
      			return p.set(S), p;
      		};
      		i = w(i, d * _), n = w(n, d), l = w(l, d);
      	}
      	function R(c, d) {
      		let w = i[c * _], S = i[d * _], b = i[c * _ + 2] - w;
      		if (i[d * _ + 2] - S !== b) return !1;
      		let p = r[n[c]], A = r[n[d]];
      		for (let h = 0; h < b; h++) if (p.charCodeAt(w + h) !== A.charCodeAt(S + h)) return !1;
      		return !0;
      	}
      	function g() {
      		let c = 0, d = !0;
      		for (let p = 0; p < r.length; p++) {
      			let A = r[p], h = t.get(A), P;
      			if (h !== void 0) {
      				P = h[0], f(c + Math.abs(P));
      				let T = c * _;
      				for (let V = 1; V < h.length; V++) i[T + V - 1] = h[V];
      			} else if (f(c + A.length), P = W(A, o, i, c * _), s.get(A) === void 0) s.set(A, !0);
      			else {
      				let T = new Int32Array(1 + Math.abs(P) * _);
      				T[0] = P, T.set(i.subarray(c * _, (c + Math.abs(P)) * _), 1), t.set(A, T);
      			}
      			P <= 0 && (d = !1);
      			let O = c + Math.abs(P);
      			for (; c < O; c++) n[c] = p;
      		}
      		if (c * 2 > a) {
      			for (; c * 2 > a;) a *= 2;
      			C = new Int32Array(a), m = new Int32Array(a), u = 0;
      		}
      		++u === 2147483647 && (u = 1, m.fill(0));
      		let w = a - 1, S = !1;
      		for (let p = 0; p < c; p++) {
      			if (l[p] = p, i[p * _ + 2] < 0) continue;
      			let A = i[p * _ + 3], h = A & w, P = -1;
      			for (; m[h] === u;) {
      				let O = C[h];
      				if (i[O * _ + 3] === A && R(O, p)) {
      					P = O;
      					break;
      				}
      				h = h + 1 & w;
      			}
      			P === -1 ? (m[h] = u, C[h] = p) : (l[P] = p, l[p] = -1, S = !0);
      		}
      		if (!S && d) {
      			let p = r[0];
      			for (let A = 1; A < r.length; A++) p += " " + r[A];
      			return p;
      		}
      		let b = "";
      		for (let p = 0; p < c; p++) {
      			let A = l[p];
      			if (A === -1) continue;
      			let h = r[n[A]].slice(i[A * _], i[A * _ + 1]);
      			b = b ? b + " " + h : h;
      		}
      		return b;
      	}
      	return function(...d) {
      		r.length = 0;
      		for (let S = 0; S < d.length; S++) y(d[S]);
      		let w = r.length;
      		return w === 0 ? "" : w === 1 ? r[0] : g();
      	};
      }
      var x = /* @__PURE__ */ K();
      var j = (e) => e !== null && (typeof e == "object" || typeof e == "function");
      var F = [
      	"true",
      	"false",
      	"null"
      ];
      function q(e, o, t, s) {
      	let r = 1, i = [], n = [], l = [], a = [], C = o.map((y) => {
      		let f = /* @__PURE__ */ Object.create(null), R = 1;
      		for (let g of t[y]) f[g] = R++;
      		if (s) n.push(R++), l.push(R++), a.push(R++);
      		else {
      			for (let g of F) f[g] ??= R++;
      			n.push(f.true), l.push(f.false), a.push(f.null);
      		}
      		return i.push(R), r *= R, f;
      	});
      	if (r > 256) return null;
      	let m = new Array(r), u;
      	return (y) => {
      		if (y == null) return u === void 0 ? u = e() : u;
      		let f = 0;
      		for (let g = 0; g < o.length; g++) {
      			let c = y[o[g]], d = 0;
      			if (c === !0) d = n[g];
      			else if (c === !1) d = l[g];
      			else if (c === null) d = a[g];
      			else if (typeof c == "string") d = C[g][c];
      			else if (c !== void 0) {
      				if (s || j(c)) return e(y);
      				d = C[g][String(c)];
      			}
      			if (d === void 0) return e(y);
      			f = f * i[g] + d;
      		}
      		let R = m[f];
      		return R === void 0 && (m[f] = R = e(y)), R;
      	};
      }
      function J(e, o) {
      	let t = o.length, s = new Array(16 * t), r = new Array(16), i = 0, n = 0, l;
      	return (a) => {
      		if (a == null) return l === void 0 ? l = e() : l;
      		e: for (let u = 0; u < i; u++) {
      			let y = u * t;
      			for (let f = 0; f < t; f++) if (a[o[f]] !== s[y + f]) continue e;
      			return r[u];
      		}
      		for (let u = 0; u < t; u++) if (j(a[o[u]])) return e(a);
      		let C = e(a), m = n * t;
      		for (let u = 0; u < t; u++) s[m + u] = a[o[u]];
      		return r[n] = C, n === i && i++, n = (n + 1) % 16, C;
      	};
      }
      function k(e, o, t) {
      	let s = Object.keys(o);
      	return s.length === 0 ? e : q(e, s, o, !!t) ?? J(e, s);
      }
      function E(e, o) {
      	let t = { ...e };
      	for (let s in o) o[s] !== void 0 && (t[s] = o[s]);
      	return t;
      }
      function B(e, o) {
      	for (let t in e) {
      		if (t === "css" || t === "className" || t === "classNames") continue;
      		let s = e[t], r = o[t];
      		if (Array.isArray(s)) {
      			if (!s.includes(r)) return !1;
      		} else if (r !== s) return !1;
      	}
      	return !0;
      }
      var D = (e) => e != null && typeof e == "object" && !Array.isArray(e);
      function I(...e) {
      	let o = {};
      	for (let t of e) if (D(t)) for (let s in t) {
      		let r = t[s];
      		o[s] = D(r) ? I(o[s], r) : r;
      	}
      	return o;
      }
      function v(e, o, t = (s) => s) {
      	let s = E(e.defaultVariants ?? {}, o), r = e.variants ?? {}, i = [t(e.base)];
      	for (let n in s) i.push(t(r[n]?.[s[n]]));
      	for (let n of e.compoundVariants ?? []) B(n, s) && i.push(t(n.css));
      	return I(...i);
      }
      function Q(e, o) {
      	let t = {};
      	for (let s of e.slots ?? Object.keys(e.base ?? {})) t[s] = v(e, o, (r) => r?.[s]);
      	return t;
      }
      function U(e, o) {
      	let t = {
      		...e.config?.defaultVariants,
      		...o.config?.defaultVariants
      	}, s = [.../* @__PURE__ */ new Set([...e.variantKeys ?? [], ...o.variantKeys ?? []])], r = (n = {}) => E(t, n), i = L((n) => {
      		let l = r(n);
      		return x(e(l), o(l));
      	}, {
      		defaultVariants: t,
      		compoundVariants: [...e.config?.compoundVariants ?? [], ...o.config?.compoundVariants ?? []]
      	}, s, {
      		...e.variantMap,
      		...o.variantMap
      	});
      	return i.raw = (n) => {
      		let l = r(n);
      		return I(e.raw(l), o.raw(l));
      	}, i;
      }
      function L(e, o, t, s, r) {
      	let i = o, n = i.defaultVariants ?? {}, l = k(e, s, i.compoundVariants?.length);
      	return Object.assign(l, {
      		__cva__: !r,
      		variantKeys: t,
      		variantMap: s,
      		...r && { classNameMap: r },
      		config: o,
      		raw: (a = {}) => r ? Q(i, a) : v(i, a),
      		merge: (a, C) => C ? C(o).merge(a) : U(l, a),
      		getVariantProps: (a = {}) => E(n, a),
      		splitVariantProps: (a) => {
      			let C = {}, m = {};
      			for (let u of Object.keys(a)) {
      				let y = t.includes(u) ? C : m, f = Object.getOwnPropertyDescriptor(a, u);
      				f?.get || f?.set ? Object.defineProperty(y, u, f) : y[u] = a[u];
      			}
      			return [C, m];
      		}
      	});
      }
      //#endregion
      //#region entry.tsx
      const button = /* @__PURE__ */ L((p = {}) => {
      	p ??= {};
      	const _p0 = p["rounded"];
      	return x("bg_red", { true: "bdr_xl" }[_p0 === void 0 ? void 0 : _p0]);
      }, {
      	base: { bg: "red" },
      	variants: { rounded: { true: { borderRadius: "xl" } } }
      }, ["rounded"], { rounded: ["true"] });
      //#endregion
      export { button };
      "
    `)
  })

  it('drops imported cva and sva recipes once every call site in another file folds', async () => {
    const dir = join(__dirname, 'fixtures/imported-recipe')
    const compiler = createCompiler({
      cwd: dir,
      outdir: 'styled-system',
      importMap: { css: ['@panda/css'] },
      utilities: { backgroundColor: { className: 'bg', shorthand: 'bg' }, fontSize: { className: 'fs' } },
    })
    const transformer = createSourceTransformer(compiler)
    const transform = (file: string) =>
      transformer.transformSource({ path: join(dir, file), source: readFileSync(join(dir, file), 'utf8') }).code

    const code = await bundle(compiler, transform('app.tsx'), {
      modules: { '/button.js': transform('button.js'), '/tabs.js': transform('tabs.js') },
    })

    expect(code).toMatchInlineSnapshot(`
      "//#region entry.tsx
      const __ps0 = {
      	root: "bg_red",
      	trigger: "fs_12px"
      };
      const large = "bg_red fs_16px";
      const small = "bg_red fs_12px";
      const slots = __ps0;
      //#endregion
      export { large, slots, small };
      "
    `)
  })
})
