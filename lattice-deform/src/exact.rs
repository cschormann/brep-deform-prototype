//! Exact programmed deformations (taper, twist, shear, bend) as a solidcore [`SpaceMap`], and
//! their composition with a [`LatticeMap`]: the procedural map first, the lattice second.
//!
//! The formulas are the viewer's (`viewer/live.js`, `applyMap`), on the body's (unpadded) box:
//! each deformation grows along its axis by a shared profile `f(t)`, `t = 0` at the box's low
//! end and `1` at its high end, a cubic with `f(0) = 0`, `f(1) = 1` and end slopes `s0`, `s1`,
//! carried on straight past the ends. The amount at `t` is `value · g(t)`, `g(t) = f(t) - f(pos)`,
//! zero at the section that stays put.
//!
//! Every formula is written once, generically over [`Num`]: `f64` for [`SpaceMap::map_point`],
//! and [`Jet`] (an interval value with interval first and second partials, outward rounded) for
//! the enclosures, so the enclosures are of the very map that is evaluated.
//!
//! A bend with a non-linear profile has no closed form: its spine is the integral of the
//! tangent `(cos φ, sin φ)`, `φ = θ·g(t)`. That integral is tabulated once per map with a
//! certified error (midpoint rule plus its exact remainder `Δ³/24 · h''(ξ)`, `h''` enclosed per
//! panel), and enclosed between nodes by the mean value theorem.

use std::ops::{Add, Mul, Sub};

use cad_geom::interval::{sin_cos_certified, Ivl};
use solidcore::deform::{
    BendMap, Box3, Hessian3, Jacobian3, JetEnclosure, Law, SecondJetEnclosure, SpaceMap, TaperMap, ThirdJetEnclosure,
    TwistMap,
};
use solidcore::curve::curve::Curve;
use solidcore::geom::extent1d::Extent1d;
use solidcore::geom::extent2d::Extent2d;
use solidcore::surface::surface::Surface;
use solidcore::error::{Result, SolidError};
use solidcore::geom::vector3d::Point3;
use solidcore::kernel::Kernel;

use crate::{det_positive_lower_bound, FoldCheck, LatticeMap};

/// Sine and cosine enclosed over `x` of any width. `sin_cos_certified` gives up (the whole line)
/// once its reduced argument passes 1.5 rad, which a box spanning a 90° twist does; split `x`
/// into pieces under 0.5 rad and join their enclosures, met with [-1, 1].
fn sin_cos(x: Ivl) -> (Ivl, Ivl) {
    let w = x.hi - x.lo;
    if !(w > 0.5) || !w.is_finite() {
        return sin_cos_certified(x);
    }
    let unit = Ivl::new(-1.0, 1.0);
    if w > 8.0 {
        return (unit, unit);
    }
    let n = (w / 0.5).ceil() as usize;
    let at = |i: usize| if i == n { x.hi } else { x.lo + w * i as f64 / n as f64 };
    let (mut s, mut c) = sin_cos_certified(Ivl::new(x.lo, at(1)));
    for i in 1..n {
        let (si, ci) = sin_cos_certified(Ivl::new(at(i), at(i + 1)));
        s = s.hull(si);
        c = c.hull(ci);
    }
    let meet = |a: Ivl| Ivl::new(a.lo.max(-1.0), a.hi.min(1.0));
    (meet(s), meet(c))
}

const OP: &str = "exact_deform";

// ---------------------------------------------------------------------------------------------
// Numbers: f64 for points, interval jets for enclosures
// ---------------------------------------------------------------------------------------------

/// An interval value with interval first and second partials in the three input coordinates.
#[derive(Clone, Copy, Debug)]
pub struct Jet {
    pub v: Ivl,
    pub d: [Ivl; 3],
    pub h: [[Ivl; 3]; 3],
}

const Z: Ivl = Ivl { lo: 0.0, hi: 0.0 };

impl Jet {
    fn constant(v: Ivl) -> Self {
        Self { v, d: [Z; 3], h: [[Z; 3]; 3] }
    }
    /// The input coordinate `a` over `x`.
    fn var(x: Ivl, a: usize) -> Self {
        let mut d = [Z; 3];
        d[a] = Ivl::from(1.0);
        Self { v: x, d, h: [[Z; 3]; 3] }
    }
    fn hull(self, o: Self) -> Self {
        Self {
            v: self.v.hull(o.v),
            d: std::array::from_fn(|i| self.d[i].hull(o.d[i])),
            h: std::array::from_fn(|i| std::array::from_fn(|j| self.h[i][j].hull(o.h[i][j]))),
        }
    }
    /// `F(self)` for a scalar function with value `f0`, slope `f1` and curvature `f2`, each
    /// enclosed over `self.v` (chain rule).
    fn apply(self, f0: Ivl, f1: Ivl, f2: Ivl) -> Self {
        Self {
            v: f0,
            d: std::array::from_fn(|i| f1 * self.d[i]),
            h: std::array::from_fn(|i| std::array::from_fn(|j| f1 * self.h[i][j] + f2 * self.d[i] * self.d[j])),
        }
    }
}

impl Add for Jet {
    type Output = Self;
    fn add(self, o: Self) -> Self {
        Self {
            v: self.v + o.v,
            d: std::array::from_fn(|i| self.d[i] + o.d[i]),
            h: std::array::from_fn(|i| std::array::from_fn(|j| self.h[i][j] + o.h[i][j])),
        }
    }
}
impl Sub for Jet {
    type Output = Self;
    fn sub(self, o: Self) -> Self {
        Self {
            v: self.v - o.v,
            d: std::array::from_fn(|i| self.d[i] - o.d[i]),
            h: std::array::from_fn(|i| std::array::from_fn(|j| self.h[i][j] - o.h[i][j])),
        }
    }
}
impl Mul for Jet {
    type Output = Self;
    fn mul(self, o: Self) -> Self {
        Self {
            v: self.v * o.v,
            d: std::array::from_fn(|i| self.d[i] * o.v + self.v * o.d[i]),
            h: std::array::from_fn(|i| {
                std::array::from_fn(|j| {
                    self.h[i][j] * o.v + self.d[i] * o.d[j] + o.d[i] * self.d[j] + self.v * o.h[i][j]
                })
            }),
        }
    }
}

/// What the deformation formulas compute with.
pub trait Num: Copy + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self> {
    fn k(x: f64) -> Self;
    fn scale(self, s: f64) -> Self;
    fn sin_cos(self) -> (Self, Self);
    /// The profile `f` at `self`.
    fn prof(self, p: &Profile) -> Self;
    /// `∫ cos φ` (or `sin φ`) from the table's start to `self`.
    fn integral(self, t: &Table, sine: bool) -> Self;
}

impl Num for f64 {
    fn k(x: f64) -> Self {
        x
    }
    fn scale(self, s: f64) -> Self {
        self * s
    }
    fn sin_cos(self) -> (Self, Self) {
        self.sin_cos()
    }
    fn prof(self, p: &Profile) -> Self {
        p.f(self)
    }
    fn integral(self, t: &Table, sine: bool) -> Self {
        t.at(self, sine)
    }
}

impl Num for Jet {
    fn k(x: f64) -> Self {
        Jet::constant(Ivl::from(x))
    }
    fn scale(self, s: f64) -> Self {
        Self {
            v: self.v.mul_f64(s),
            d: std::array::from_fn(|i| self.d[i].mul_f64(s)),
            h: std::array::from_fn(|i| std::array::from_fn(|j| self.h[i][j].mul_f64(s))),
        }
    }
    fn sin_cos(self) -> (Self, Self) {
        let (s, c) = sin_cos(self.v);
        let neg = |x: Ivl| Z - x;
        (self.apply(s, c, neg(s)), self.apply(c, neg(s), neg(c)))
    }
    fn prof(self, p: &Profile) -> Self {
        // Piece by piece over the pieces `self.v` meets, hulled: each piece's enclosure over all
        // of `self.v` holds that piece's values on its part of it.
        let t = self.v;
        let mut out: Option<Jet> = None;
        let mut take = |j: Jet| out = Some(out.map_or(j, |o| o.hull(j)));
        if t.lo < 0.0 {
            take(self.scale(p.s0));
        }
        if t.hi >= 0.0 && t.lo <= 1.0 {
            // s0·t + c2·t² + c3·t³, by Horner
            let c = |x: f64| Jet::k(x);
            take(self * (c(p.s0) + self * (c(p.c2) + self * c(p.c3))));
        }
        if t.hi > 1.0 {
            take(Jet::k(1.0) + (self - Jet::k(1.0)).scale(p.s1));
        }
        out.unwrap_or(self)
    }
    fn integral(self, t: &Table, sine: bool) -> Self {
        let (v, h, dh) = t.enclose(self.v, sine);
        self.apply(v, h, dh)
    }
}

// ---------------------------------------------------------------------------------------------
// The profile
// ---------------------------------------------------------------------------------------------

/// `f(t) = s0·t + c2·t² + c3·t³` on `[0, 1]`, straight past the ends.
#[derive(Clone, Copy, Debug)]
pub struct Profile {
    pub s0: f64,
    pub s1: f64,
    c2: f64,
    c3: f64,
    /// The position whose section stays put, and `f` there.
    pub pos: f64,
    fpos: f64,
}

/// A profile slider's end slope: -1 → 3 (steep), 0 → 1 (linear), 1 → 0 (eases in).
pub fn slope_of(x: f64) -> f64 {
    if x < 0.0 {
        1.0 - 2.0 * x
    } else {
        1.0 - x
    }
}

impl Profile {
    /// From the viewer's sliders (`start`, `end` in `[-1, 1]`, `pos` in `[0, 1]`).
    pub fn from_sliders(start: f64, end: f64, pos: f64) -> Self {
        let (s0, s1) = (slope_of(start), slope_of(end));
        let mut p = Self { s0, s1, c2: 3.0 - 2.0 * s0 - s1, c3: s0 + s1 - 2.0, pos, fpos: 0.0 };
        p.fpos = p.f(pos);
        p
    }
    pub fn linear(&self) -> bool {
        (self.s0 - 1.0).abs() < 1e-12 && (self.s1 - 1.0).abs() < 1e-12
    }
    pub fn f(&self, t: f64) -> f64 {
        if t < 0.0 {
            self.s0 * t
        } else if t > 1.0 {
            1.0 + self.s1 * (t - 1.0)
        } else {
            t * (self.s0 + t * (self.c2 + t * self.c3))
        }
    }
    /// `(f, f', f'')` enclosed over `t`, hulled over the pieces it meets.
    fn enclose(&self, t: Ivl) -> (Ivl, Ivl, Ivl) {
        let mut out: Option<(Ivl, Ivl, Ivl)> = None;
        let mut take = |x: (Ivl, Ivl, Ivl)| out = Some(out.map_or(x, |o| (o.0.hull(x.0), o.1.hull(x.1), o.2.hull(x.2))));
        let c = Ivl::from;
        if t.lo < 0.0 {
            take((t * c(self.s0), c(self.s0), Z));
        }
        if t.hi >= 0.0 && t.lo <= 1.0 {
            let f = t * (c(self.s0) + t * (c(self.c2) + t * c(self.c3)));
            let f1 = c(self.s0) + t * (c(2.0 * self.c2) + t * c(3.0 * self.c3));
            let f2 = c(2.0 * self.c2) + t * c(6.0 * self.c3);
            take((f, f1, f2));
        }
        if t.hi > 1.0 {
            take((c(1.0) + (t - c(1.0)) * c(self.s1), c(self.s1), Z));
        }
        out.unwrap_or((Ivl::whole(), Ivl::whole(), Ivl::whole()))
    }
}

// ---------------------------------------------------------------------------------------------
// The bend's spine integral
// ---------------------------------------------------------------------------------------------

/// `A(t) = ∫_{T0}^{t} (cos φ, sin φ) dτ` with `φ = θ·(f(τ) - f(pos))`, tabulated on `[T0, T1]`.
#[derive(Clone, Debug)]
pub struct Table {
    th: f64,
    prof: Profile,
    /// Node values, certified: `[cos, sin]` integrals at `T0 + k·DT`.
    nodes: Vec<[Ivl; 2]>,
}

const T0: f64 = -0.25;
const DT: f64 = 1.0 / 4096.0;
const PANELS: usize = 6144; // up to 1.25: the padded box with room to spare

impl Table {
    fn phi(&self, t: Ivl) -> (Ivl, Ivl, Ivl) {
        let (f, f1, f2) = self.prof.enclose(t);
        let th = Ivl::from(self.th);
        (th * (f - Ivl::from(self.prof.fpos)), th * f1, th * f2)
    }
    fn new(th: f64, prof: Profile) -> Self {
        let mut t = Self { th, prof, nodes: Vec::with_capacity(PANELS + 1) };
        let mut acc = [Z, Z];
        t.nodes.push(acc);
        let dt = Ivl::from(DT);
        let r = dt * dt * dt / Ivl::from(24.0);
        for k in 0..PANELS {
            let a = T0 + k as f64 * DT; // exact: DT is a power of two
            let (pm, _, _) = t.phi(Ivl::from(a + 0.5 * DT));
            let (sm, cm) = sin_cos(pm);
            // h'' over the panel: cos φ'' = -cos φ φ'² - sin φ φ'', sin φ'' = -sin φ φ'² + cos φ φ''
            let (p, p1, p2) = t.phi(Ivl::new(a, a + DT));
            let (s, c) = sin_cos(p);
            let hc = Z - c * p1 * p1 - s * p2;
            let hs = Z - s * p1 * p1 + c * p2;
            acc = [acc[0] + dt * cm + r * hc, acc[1] + dt * sm + r * hs];
            t.nodes.push(acc);
        }
        t
    }
    /// `(A(t), h(t), h'(t))` enclosed over `t` (one component): the node at or below `t.lo`,
    /// plus `(t - t_k)·h` over `[t_k, t.hi]` by the mean value theorem.
    fn enclose(&self, t: Ivl, sine: bool) -> (Ivl, Ivl, Ivl) {
        let fk = ((t.lo - T0) / DT).floor();
        if !(fk >= 0.0 && t.hi <= T0 + PANELS as f64 * DT) {
            return (Ivl::whole(), Ivl::whole(), Ivl::whole());
        }
        let k = (fk as usize).min(PANELS);
        let tk = T0 + k as f64 * DT;
        let (p, p1, _) = self.phi(t);
        let (s, c) = sin_cos(p);
        let (h, dh) = if sine { (s, c * p1) } else { (c, Z - s * p1) };
        let (pw, _, _) = self.phi(Ivl::new(tk, t.hi.max(tk)));
        let (sw, cw) = sin_cos(pw);
        let hw = if sine { sw } else { cw };
        let i = usize::from(sine);
        let v = self.nodes[k][i] + (t - Ivl::from(tk)) * hw;
        (v, h, dh)
    }
    /// `A(t)` in floats: the node's midpoint plus Simpson's rule from the node to `t`.
    fn at(&self, t: f64, sine: bool) -> f64 {
        let k = (((t - T0) / DT).floor().max(0.0) as usize).min(PANELS);
        let tk = T0 + k as f64 * DT;
        let i = usize::from(sine);
        let base = self.nodes[k][i].mid();
        let h = |x: f64| {
            let ph = self.th * (self.prof.f(x) - self.prof.fpos);
            if sine {
                ph.sin()
            } else {
                ph.cos()
            }
        };
        let n = 8;
        let w = (t - tk) / n as f64;
        let mut s = 0.0;
        for j in 0..=n {
            let c = if j == 0 || j == n { 1.0 } else if j % 2 == 1 { 4.0 } else { 2.0 };
            s += c * h(tk + j as f64 * w);
        }
        base + s * w / 3.0
    }
    /// The largest width of a node value: how far the float evaluation may be off.
    fn width(&self) -> f64 {
        self.nodes.iter().flat_map(|n| n.iter()).map(|x| x.hi - x.lo).fold(0.0, f64::max)
    }
}

// ---------------------------------------------------------------------------------------------
// The procedural map
// ---------------------------------------------------------------------------------------------

/// One programmed deformation, as the viewer sends it.
#[derive(Clone, Debug)]
pub enum Op {
    /// The end's scale is `1 - v` times the start's, across `axis`.
    Taper { axis: usize, v: f64 },
    /// `v` degrees about `axis`.
    Twist { axis: usize, v: f64 },
    /// X leans by `v` over the box height.
    Shear { v: f64 },
    /// `v` degrees about `axis`, along the longer of the other two axes.
    Bend { axis: usize, v: f64, table: Option<Table> },
}

/// The programmed deformations in the order they apply, on the body's box.
#[derive(Clone, Debug)]
pub struct ProcMap {
    min: [f64; 3],
    max: [f64; 3],
    c: [f64; 3],
    prof: Profile,
    ops: Vec<Op>,
    /// Float evaluation error to cover (the bend tables'), mm.
    slack: f64,
    /// For a lone twist, taper or circular bend: jamnut's map that is the same map on the box
    /// ([`Twin`]), whose exact images and third derivatives the hooks take.
    twin: Option<Twin>,
}

/// jamnut's map equal to a lone programmed deformation over the body's box (checked at points
/// of it when made). Its exact images (`exact_surface`, `exact_curve`) are taken from it as
/// they are; its third-derivative enclosures only over boxes where the two maps agree.
#[derive(Clone, Debug)]
enum Twin {
    /// The twist or taper; their exact images come from the piece within the start and end planes.
    Twist(TwistMap),
    Taper(TaperMap),
    Bend(BendMap),
}

impl Twin {
    /// The smooth map the hooks ask: the twist's or taper's piece within its two planes (which
    /// is the whole map between them, its law unclamped), the bend itself.
    fn with<R>(&self, f: impl FnOnce(&dyn SpaceMap) -> R) -> Option<R> {
        match self {
            Twin::Twist(m) => m.pieces().get(1).map(|p| f(p.as_ref())),
            Twin::Taper(m) => m.pieces().get(1).map(|p| f(p.as_ref())),
            Twin::Bend(m) => Some(f(m)),
        }
    }
}

/// The bend's spine axis (the longer of the two besides `k`, ties preferring Z, then X) and the
/// axis it bends toward (`viewer/live.js` `bendFrame`).
fn bend_frame(min: [f64; 3], max: [f64; 3], k: usize) -> (usize, usize) {
    let ext = |i: usize| max[i] - min[i];
    let o: Vec<usize> = (0..3).filter(|&i| i != k).collect();
    let rank = |i: usize| ext(i) + if i == 2 { 1e-6 } else if i == 0 { 5e-7 } else { 0.0 };
    let a = if rank(o[0]) >= rank(o[1]) { o[0] } else { o[1] };
    (a, if o[0] == a { o[1] } else { o[0] })
}

/// Whether `op` leaves coordinate `i` where it is.
fn preserves(op: &Op, i: usize) -> bool {
    match op {
        Op::Shear { .. } => i != 0,
        Op::Taper { axis, .. } | Op::Twist { axis, .. } | Op::Bend { axis, .. } => i == *axis,
    }
}

impl ProcMap {
    /// `ops`: `(kind, axis, value)` in the order they apply.
    ///
    /// # Errors
    /// [`SolidError::InvalidInput`] for an unknown kind, an axis past 2 or a flat box.
    pub fn new(min: [f64; 3], max: [f64; 3], prof: Profile, ops: &[(String, usize, f64)]) -> Result<Self> {
        if (0..3).any(|a| !(max[a] > min[a])) {
            return Err(SolidError::invalid_input(OP, "the box is flat"));
        }
        let mut out = Vec::new();
        let mut slack = 1e-12 * (0..3).map(|a| min[a].abs().max(max[a].abs())).fold(1.0, f64::max);
        for (kind, axis, v) in ops {
            if *axis > 2 || !v.is_finite() {
                return Err(SolidError::invalid_input(OP, "bad axis or value"));
            }
            if *v == 0.0 {
                continue;
            }
            out.push(match kind.as_str() {
                "taper" => Op::Taper { axis: *axis, v: *v },
                "twist" => Op::Twist { axis: *axis, v: *v },
                "shear" => Op::Shear { v: *v },
                "bend" => {
                    let table = (!prof.linear()).then(|| Table::new(v.to_radians(), prof));
                    if let Some(t) = &table {
                        let (s, _) = bend_frame(min, max, *axis);
                        slack += 4.0 * t.width() * (max[s] - min[s]);
                    }
                    Op::Bend { axis: *axis, v: *v, table }
                }
                _ => return Err(SolidError::invalid_input(OP, "unknown deformation")),
            });
        }
        let c = std::array::from_fn(|a| 0.5 * (min[a] + max[a]));
        let mut m = Self { min, max, c, prof, ops: out, slack, twin: None };
        m.twin = m.make_twin();
        Ok(m)
    }

    /// The profile as one of jamnut's laws in `u = t`: `f(u) - f(pos)`, and `f(u)` alone.
    fn law(&self, minus_fpos: bool) -> Law {
        let p = &self.prof;
        let u = Law::var;
        let f = u()
            .times(Law::constant(p.s0))
            .plus(u().powi(2).times(Law::constant(p.c2)))
            .plus(u().powi(3).times(Law::constant(p.c3)));
        if minus_fpos {
            f.minus(Law::constant(p.fpos))
        } else {
            f
        }
    }

    /// jamnut's map equal to this one over the box, for a lone twist, taper or bend with a
    /// linear profile (his bends are circular); `None` for anything else, or where his map,
    /// checked at the box's corners, edge middles and centre, is not this one.
    fn make_twin(&self) -> Option<Twin> {
        let [op] = self.ops.as_slice() else { return None };
        let (min, max, c) = (self.min, self.max, self.c);
        let unit = |a: usize| -> [f64; 3] { std::array::from_fn(|i| if i == a { 1.0 } else { 0.0 }) };
        let mut tries: Vec<Twin> = Vec::new();
        match op {
            Op::Twist { axis, v } => {
                let a = *axis;
                let mut o = c;
                o[a] = min[a];
                if let Ok(m) = TwistMap::with_law(o, unit(a), max[a] - min[a], v.to_radians(), self.law(true)) {
                    tries.push(Twin::Twist(m));
                }
            }
            Op::Taper { axis, v } => {
                let a = *axis;
                let mut o = c;
                o[a] = min[a];
                // s(u) = (1 - v f(u)) / d0 = 1 + (K - 1) F(u)
                let d0 = 1.0 - v * self.prof.fpos;
                let k_end = (1.0 - v) / d0;
                let (k, scale_by) = if (k_end - 1.0).abs() > 1e-9 { (k_end, k_end - 1.0) } else { (2.0, 1.0) };
                let s_minus_1 = Law::constant(1.0 / d0 - 1.0).minus(self.law(false).times(Law::constant(v / d0)));
                let law = s_minus_1.times(Law::constant(1.0 / scale_by));
                if let Ok(m) = TaperMap::with_law(o, unit(a), None, max[a] - min[a], k, law) {
                    tries.push(Twin::Taper(m));
                }
            }
            Op::Bend { axis, v, table: None } => {
                // A circle of radius ls / θ about the axis `k`, the section at `pos` kept.
                let th = v.to_radians();
                let (sx, ex) = bend_frame(min, max, *axis);
                let ls = max[sx] - min[sx];
                let r = ls / th;
                let mut o = c;
                o[sx] = min[sx] + self.prof.pos * ls;
                o[*axis] = 0.0;
                for ns in [1.0, -1.0] {
                    for as_ in [1.0, -1.0] {
                        let n: [f64; 3] = std::array::from_fn(|i| if i == ex { ns } else { 0.0 });
                        let ax: [f64; 3] = std::array::from_fn(|i| if i == *axis { as_ } else { 0.0 });
                        if let Ok(m) = BendMap::new(o, n, ax, r.abs()) {
                            tries.push(Twin::Bend(m));
                        }
                    }
                }
            }
            _ => {}
        }
        let k = Kernel::new(&solidcore::kernel::KernelOptions::default());
        let size = (0..3).map(|a| max[a] - min[a]).fold(0.0, f64::max).max(1.0);
        tries.into_iter().find(|t| {
            t.with(|m| {
                (0..27).all(|i| {
                    let f = [i % 3, (i / 3) % 3, i / 9].map(|j| j as f64 / 2.0);
                    let p: [f64; 3] = std::array::from_fn(|a| min[a] + f[a] * (max[a] - min[a]));
                    let want = self.eval(p);
                    m.map_point(&k, Point3::new(p[0], p[1], p[2]))
                        .is_ok_and(|q| (0..3).all(|r| ([q.x, q.y, q.z][r] - want[r]).abs() <= 1e-9 * size))
                })
            })
            .unwrap_or(false)
        })
    }

    /// The axis along which every step is affine on the planes square to it, with every step
    /// but the last leaving that coordinate alone: the map then takes each such plane to a
    /// plane affinely, so it keeps every direction square to the axis straight (evenly).
    fn slice_axis(&self) -> Option<usize> {
        let planar = |op: &Op| match op {
            Op::Shear { .. } => 2,
            Op::Taper { axis, .. } | Op::Twist { axis, .. } => *axis,
            Op::Bend { axis, .. } => bend_frame(self.min, self.max, *axis).0,
        };
        let first = planar(self.ops.first()?);
        let n = self.ops.len();
        self.ops
            .iter()
            .enumerate()
            .all(|(i, op)| planar(op) == first && (i + 1 == n || preserves(op, first)))
            .then_some(first)
    }

    pub fn is_identity(&self) -> bool {
        self.ops.is_empty()
    }

    fn g<N: Num>(&self, t: N) -> N {
        t.prof(&self.prof) - N::k(self.prof.fpos)
    }

    /// The map, in any [`Num`].
    pub fn eval<N: Num>(&self, p: [N; 3]) -> [N; 3] {
        let (min, max, c) = (self.min, self.max, self.c);
        let mut q = p;
        for op in &self.ops {
            let p = q;
            match op {
                Op::Shear { v } => {
                    let lz = max[2] - min[2];
                    let tz = (p[2] - N::k(min[2])).scale(1.0 / lz);
                    q[0] = p[0] + self.g(tz).scale(v * lz);
                }
                Op::Taper { axis, v } => {
                    let a = *axis;
                    let (u, w) = ((a + 1) % 3, (a + 2) % 3);
                    let t = (p[a] - N::k(min[a])).scale(1.0 / (max[a] - min[a]));
                    let d0 = 1.0 - v * self.prof.fpos;
                    let s = (N::k(1.0) - t.prof(&self.prof).scale(*v)).scale(1.0 / d0);
                    q[u] = N::k(c[u]) + (p[u] - N::k(c[u])) * s;
                    q[w] = N::k(c[w]) + (p[w] - N::k(c[w])) * s;
                }
                Op::Twist { axis, v } => {
                    let a = *axis;
                    let (u, w) = ((a + 1) % 3, (a + 2) % 3);
                    let t = (p[a] - N::k(min[a])).scale(1.0 / (max[a] - min[a]));
                    let (sn, cs) = self.g(t).scale(v.to_radians()).sin_cos();
                    let (x, y) = (p[u] - N::k(c[u]), p[w] - N::k(c[w]));
                    q[u] = N::k(c[u]) + cs * x - sn * y;
                    q[w] = N::k(c[w]) + sn * x + cs * y;
                }
                Op::Bend { axis, v, table } => {
                    let th = v.to_radians();
                    let (s, e) = bend_frame(min, max, *axis);
                    let ls = max[s] - min[s];
                    let ts = (p[s] - N::k(min[s])).scale(1.0 / ls);
                    let sp = min[s] + self.prof.pos * ls;
                    let phi = self.g(ts).scale(th);
                    let (sn, cs) = phi.sin_cos();
                    let d = p[e] - N::k(c[e]);
                    let (xs, xe) = match table {
                        None => {
                            let r = ls / th;
                            (sn.scale(r), (N::k(1.0) - cs).scale(r))
                        }
                        Some(tab) => {
                            let a0c = N::k(self.prof.pos).integral(tab, false);
                            let a0s = N::k(self.prof.pos).integral(tab, true);
                            ((ts.integral(tab, false) - a0c).scale(ls), (ts.integral(tab, true) - a0s).scale(ls))
                        }
                    };
                    q[s] = N::k(sp) + xs - d * sn;
                    q[e] = N::k(c[e]) + xe + d * cs;
                }
            }
        }
        q
    }

    fn jets(&self, b: Box3) -> [Jet; 3] {
        self.eval(std::array::from_fn(|a| Jet::var(Ivl::checked(b[a].0, b[a].1), a)))
    }

    /// Derivative and second derivative enclosures over `b` (`None` where not finite).
    fn jac_hess(&self, b: Box3) -> Option<([[Ivl; 3]; 3], [[[Ivl; 3]; 3]; 3], [Ivl; 3])> {
        let j = self.jets(b);
        let ok = |x: Ivl| x.lo.is_finite() && x.hi.is_finite();
        if !j.iter().all(|x| ok(x.v) && x.d.iter().all(|&y| ok(y)) && x.h.iter().flatten().all(|&y| ok(y))) {
            return None;
        }
        Some((std::array::from_fn(|r| j[r].d), std::array::from_fn(|r| j[r].h), std::array::from_fn(|r| j[r].v)))
    }

    /// The map's image of `b`: the plain enclosure met with the mean-value form about `b`'s midpoint.
    fn image(&self, b: Box3) -> Option<[Ivl; 3]> {
        let (jac, _, naive) = self.jac_hess(b)?;
        let m: [f64; 3] = std::array::from_fn(|a| 0.5 * (b[a].0 + b[a].1));
        let pm = self.jets(std::array::from_fn(|a| (m[a], m[a])));
        let dx: [Ivl; 3] = std::array::from_fn(|a| Ivl::checked(b[a].0, b[a].1) - Ivl::from(m[a]));
        Some(std::array::from_fn(|r| {
            let mvf = pm[r].v + jac[r][0] * dx[0] + jac[r][1] * dx[1] + jac[r][2] * dx[2];
            let (lo, hi) = (naive[r].lo.max(mvf.lo), naive[r].hi.min(mvf.hi));
            if lo <= hi {
                Ivl::new(lo - self.slack, hi + self.slack)
            } else {
                Ivl::new(mvf.lo - self.slack, mvf.hi + self.slack)
            }
        }))
    }
}

fn to_box(v: [Ivl; 3]) -> Box3 {
    std::array::from_fn(|r| (v[r].lo, v[r].hi))
}
fn to_jac(j: &[[Ivl; 3]; 3]) -> Jacobian3 {
    std::array::from_fn(|r| std::array::from_fn(|c| (j[r][c].lo, j[r][c].hi)))
}
fn from_jac(j: &Jacobian3) -> [[Ivl; 3]; 3] {
    std::array::from_fn(|r| std::array::from_fn(|c| Ivl::new(j[r][c].0, j[r][c].1)))
}

// ---------------------------------------------------------------------------------------------
// Procedural first, lattice second
// ---------------------------------------------------------------------------------------------

/// `Φ = L ∘ P`: the exact programmed deformations `P`, then the lattice `L` (if any).
pub struct ExactThenLattice {
    pub proc: ProcMap,
    pub lattice: Option<LatticeMap>,
}

impl ExactThenLattice {
    /// `(J, H, image)` of the composite over `b`, by the chain rule:
    /// `J = J_L(P(b))·J_P(b)`, `H_r,ab = Σ H_L,r,ij J_P,ia J_P,jb + Σ J_L,ri H_P,i,ab`.
    fn jets(&self, k: &Kernel, b: Box3, second: bool) -> Result<Option<([[Ivl; 3]; 3], Option<[[[Ivl; 3]; 3]; 3]>)>> {
        let Some((jp, hp, _)) = self.proc.jac_hess(b) else { return Ok(None) };
        let Some(l) = &self.lattice else {
            return Ok(Some((jp, second.then_some(hp))));
        };
        let Some(pb) = self.proc.image(b) else { return Ok(None) };
        let pb = to_box(pb);
        let (jl, hl) = if second {
            match l.enclose_second_jet(k, pb)? {
                Some((j, h)) => (from_jac(&j), Some(std::array::from_fn(|r| std::array::from_fn(|a| std::array::from_fn(|c| Ivl::new(h[r][a][c].0, h[r][a][c].1)))))),
                None => return Ok(None),
            }
        } else {
            match l.enclose_jet(k, pb)? {
                Some((j, _)) => (from_jac(&j), None),
                None => return Ok(None),
            }
        };
        let j: [[Ivl; 3]; 3] = std::array::from_fn(|r| std::array::from_fn(|c| (0..3).fold(Z, |s, i| s + jl[r][i] * jp[i][c])));
        let h = hl.map(|hl: [[[Ivl; 3]; 3]; 3]| {
            std::array::from_fn(|r| {
                std::array::from_fn(|a| {
                    std::array::from_fn(|c| {
                        let mut s = Z;
                        for i in 0..3 {
                            for jj in 0..3 {
                                s = s + hl[r][i][jj] * jp[i][a] * jp[jj][c];
                            }
                            s = s + jl[r][i] * hp[i][a][c];
                        }
                        s
                    })
                })
            })
        });
        Ok(Some((j, h)))
    }

    /// Proves `det DΦ > 0` over `region` by subdividing it, at most `max_boxes` boxes.
    pub fn certify_no_fold(&self, k: &Kernel, region: Box3, max_boxes: usize) -> Result<FoldCheck> {
        let mut work = vec![region];
        let mut boxes = 0usize;
        let mut min_det = f64::INFINITY;
        while let Some(b) = work.pop() {
            boxes += 1;
            if boxes > max_boxes {
                return Ok(FoldCheck::Undecided { at: b });
            }
            if let Some((j, _)) = self.jets(k, b, false)? {
                if let Some(d) = det_positive_lower_bound(&j) {
                    min_det = min_det.min(d);
                    continue;
                }
            }
            // A sampled determinant at the middle that is not positive is a fold.
            let m: [f64; 3] = std::array::from_fn(|a| 0.5 * (b[a].0 + b[a].1));
            if let Some((j, _)) = self.jets(k, std::array::from_fn(|a| (m[a], m[a])), false)? {
                let jm: [[f64; 3]; 3] = std::array::from_fn(|r| std::array::from_fn(|c| j[r][c].mid()));
                let d = jm[0][0] * (jm[1][1] * jm[2][2] - jm[1][2] * jm[2][1]) - jm[0][1] * (jm[1][0] * jm[2][2] - jm[1][2] * jm[2][0])
                    + jm[0][2] * (jm[1][0] * jm[2][1] - jm[1][1] * jm[2][0]);
                if d <= 0.0 {
                    return Ok(FoldCheck::Folds { at: b });
                }
            }
            let a = (0..3).max_by(|&x, &y| (b[x].1 - b[x].0).total_cmp(&(b[y].1 - b[y].0))).unwrap_or(0);
            let mid = 0.5 * (b[a].0 + b[a].1);
            let (mut lo, mut hi) = (b, b);
            lo[a].1 = mid;
            hi[a].0 = mid;
            work.push(lo);
            work.push(hi);
        }
        Ok(FoldCheck::Proved { min_det_lower_bound: min_det, boxes })
    }
}

impl SpaceMap for ExactThenLattice {
    fn map_point(&self, k: &Kernel, p: Point3) -> Result<Point3> {
        let q = self.proc.eval([p.x, p.y, p.z]);
        let q = Point3::new(q[0], q[1], q[2]);
        let q = match &self.lattice {
            Some(l) => l.map_point(k, q)?,
            None => q,
        };
        if [q.x, q.y, q.z].iter().all(|x| x.is_finite()) {
            Ok(q)
        } else {
            Err(SolidError::invalid_input(OP, "the exact map produced a non-finite point"))
        }
    }

    fn enclose_box(&self, k: &Kernel, p_box: Box3) -> Result<Option<Box3>> {
        let Some(pb) = self.proc.image(p_box) else { return Ok(None) };
        match &self.lattice {
            Some(l) => l.enclose_box(k, to_box(pb)),
            None => Ok(Some(to_box(pb))),
        }
    }

    fn enclose_jet(&self, k: &Kernel, p_box: Box3) -> Result<Option<JetEnclosure>> {
        let Some((j, _)) = self.jets(k, p_box, false)? else { return Ok(None) };
        // The mean value theorem on the convex box, J enclosing DΦ over it; the slack covers the
        // float evaluation of the midpoint (the bend tables, rounding), carried through the lattice.
        let mag = |r: usize| (0..3).map(|c| j[r][c].mag()).fold(0.0, f64::max).max(1.0);
        let s = self.proc.slack;
        let slack: Box3 = std::array::from_fn(|r| (-3.0 * s * mag(r) - 1e-12, 3.0 * s * mag(r) + 1e-12));
        Ok(Some((to_jac(&j), slack)))
    }

    fn enclose_second_jet(&self, k: &Kernel, p_box: Box3) -> Result<Option<SecondJetEnclosure>> {
        let Some((j, Some(h))) = self.jets(k, p_box, true)? else { return Ok(None) };
        let hess: Hessian3 = std::array::from_fn(|r| std::array::from_fn(|a| std::array::from_fn(|c| (h[r][a][c].lo, h[r][a][c].hi))));
        Ok(Some((to_jac(&j), hess)))
    }

    fn as_sync(&self) -> Option<&(dyn SpaceMap + Sync)> {
        if std::env::var_os("SC_DEFORM_SERIAL").is_some() {
            return None;
        }
        Some(self)
    }

    // The hooks hold only for the programmed map alone: a lattice edit after it keeps no line
    // straight and no surface's kind. `SC_DEFORM_HOOKS=0` turns them off (to compare).

    /// A lone twist or taper's third derivatives from its twin, over a box between its start
    /// and end planes (outside them ours runs on straight and his piece does not); a circular
    /// bend's anywhere.
    fn enclose_third_jet(&self, k: &Kernel, p_box: Box3) -> Result<Option<ThirdJetEnclosure>> {
        let Some(twin) = self.hooks() else { return Ok(None) };
        let inside = |a: usize| p_box[a].0 >= self.proc.min[a] && p_box[a].1 <= self.proc.max[a];
        let ok = match (twin, self.proc.ops.first()) {
            (Twin::Bend(_), _) => true,
            (_, Some(Op::Twist { axis, .. } | Op::Taper { axis, .. })) => inside(*axis),
            _ => false,
        };
        if !ok {
            return Ok(None);
        }
        twin.with(|m| m.enclose_third_jet(k, p_box)).unwrap_or(Ok(None))
    }

    /// The twin's exact image. (A plane square to an axis every step leaves alone maps into
    /// itself, but where the map moves its points within it the kernel keeps the face's old
    /// trims on it, so such planes are refitted.)
    fn exact_surface(&self, k: &Kernel, surface: &Surface, domain: &Extent2d) -> Result<Option<Surface>> {
        match self.hooks() {
            Some(twin) => Ok(twin.with(|m| m.exact_surface(k, surface, domain)).transpose()?.flatten()),
            None => Ok(None),
        }
    }

    /// The twin's exact image of the edge.
    fn exact_curve(&self, k: &Kernel, curve: &Curve, interval: Extent1d) -> Result<Option<(Curve, Extent1d)>> {
        if !self.hooks_on() {
            return Ok(None);
        }
        match &self.proc.twin {
            Some(twin) => Ok(twin.with(|m| m.exact_curve(k, curve, interval)).transpose()?.flatten()),
            None => Ok(None),
        }
    }

    /// Every direction square to the slice axis ([`ProcMap::slice_axis`]), with the stretch
    /// bound from our own derivative enclosure over the box (`sqrt(|J|_1 |J|_inf)`).
    fn straight_direction_near(&self, k: &Kernel, p_box: Box3, dir: [f64; 3]) -> Result<Option<([f64; 3], f64)>> {
        k.check_cancelled(OP)?;
        if !self.hooks_on() {
            return Ok(None);
        }
        let Some(a) = self.proc.slice_axis() else { return Ok(None) };
        let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
        if !(len.is_finite() && len > 0.0) || (dir[a] / len).abs() > 1e-6 {
            return Ok(None);
        }
        let mut kept = dir;
        kept[a] = 0.0;
        let kl = (kept[0] * kept[0] + kept[1] * kept[1] + kept[2] * kept[2]).sqrt();
        if !(kl > 0.0) {
            return Ok(None);
        }
        let kept = kept.map(|x| x / kl);
        let Some((j, _, _)) = self.proc.jac_hess(p_box) else { return Ok(None) };
        let n_inf = (0..3).map(|r| (0..3).map(|c| j[r][c].mag()).sum::<f64>()).fold(0.0, f64::max);
        let n_one = (0..3).map(|c| (0..3).map(|r| j[r][c].mag()).sum::<f64>()).fold(0.0, f64::max);
        let lip = (n_inf * n_one).sqrt() * (1.0 + 1e-9);
        Ok(lip.is_finite().then_some((kept, lip)))
    }
}

impl ExactThenLattice {
    fn hooks_on(&self) -> bool {
        self.lattice.is_none() && std::env::var_os("SC_DEFORM_HOOKS").is_none_or(|v| v != "0")
    }
    fn hooks(&self) -> Option<&Twin> {
        if self.hooks_on() {
            self.proc.twin.as_ref()
        } else {
            None
        }
    }
}

/// Deforms `brep` by the exact programmed deformations, then the lattice: proves the composite
/// free of folds over `region` (the padded body box), then refits and certifies it.
///
/// # Errors
/// [`SolidError::InvalidInput`] where it folds or the fold check is undecided, and every error
/// of [`solidcore::deform::deform_brep`].
pub fn exact_deform(
    k: &mut Kernel,
    brep: &solidcore::topology::Brep,
    map: &ExactThenLattice,
    region: Box3,
    options: &solidcore::deform::DeformOptions,
) -> Result<solidcore::topology::Brep> {
    match map.certify_no_fold(k, region, 200_000)? {
        FoldCheck::Proved { .. } => {}
        FoldCheck::Folds { .. } => return Err(SolidError::invalid_input(OP, "the deformation folds space (det J <= 0)")),
        FoldCheck::Undecided { .. } => {
            return Err(SolidError::invalid_input(OP, "could not prove the deformation free of folds (det J > 0)"))
        }
    }
    solidcore::deform::deform_brep(k, brep, map, options)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn maps() -> Vec<ProcMap> {
        let (min, max) = ([-10.0, -10.0, 0.0], [10.0, 10.0, 40.0]);
        let ops = |k: &str, a: usize, v: f64| vec![(k.to_string(), a, v)];
        let mut out = Vec::new();
        for (s, e, pos) in [(0.0, 0.0, 0.5), (-1.0, 0.6, 0.0), (0.7, -0.4, 0.3)] {
            let p = Profile::from_sliders(s, e, pos);
            for o in [ops("taper", 2, 0.5), ops("twist", 2, 90.0), ops("shear", 2, 0.25), ops("bend", 1, 60.0)] {
                out.push(ProcMap::new(min, max, p, &o).unwrap());
            }
            let all = vec![("taper".to_string(), 2, 0.3), ("twist".to_string(), 2, 45.0), ("bend".to_string(), 1, 40.0)];
            out.push(ProcMap::new(min, max, p, &all).unwrap());
        }
        out
    }

    /// A lone twist or taper under any profile, and a bend with a linear one, get jamnut's map
    /// as their twin (checked equal when made, and here at other points); an eased bend and a
    /// chain get none.
    #[test]
    fn lone_steps_get_their_twin() {
        let k = Kernel::new(&solidcore::kernel::KernelOptions::default());
        let (min, max) = ([-10.0, -10.0, 0.0], [10.0, 10.0, 40.0]);
        let one = |kind: &str, a: usize, v: f64, p: Profile| ProcMap::new(min, max, p, &[(kind.to_string(), a, v)]).unwrap();
        for (s, e, pos) in [(0.0, 0.0, 0.5), (1.0, 1.0, 0.5), (-1.0, 0.6, 0.0), (0.7, -0.4, 0.3)] {
            let p = Profile::from_sliders(s, e, pos);
            for m in [one("twist", 2, 90.0, p), one("twist", 0, -45.0, p), one("taper", 2, 0.5, p), one("taper", 1, -0.3, p)] {
                let twin = m.twin.as_ref().unwrap_or_else(|| panic!("no twin for {:?} {s} {e} {pos}", m.ops));
                twin.with(|t| {
                    for i in 0..50 {
                        let f = [(i * 7 % 11) as f64 / 10.0, (i * 3 % 7) as f64 / 6.0, (i * 5 % 13) as f64 / 12.0];
                        let q: [f64; 3] = std::array::from_fn(|a| min[a] + f[a] * (max[a] - min[a]));
                        let (w, g) = (m.eval(q), t.map_point(&k, Point3::new(q[0], q[1], q[2])).unwrap());
                        assert!((w[0] - g.x).abs() + (w[1] - g.y).abs() + (w[2] - g.z).abs() < 1e-9, "{:?} at {q:?}", m.ops);
                    }
                });
            }
            let bend = one("bend", 1, 60.0, p);
            assert_eq!(bend.twin.is_some(), p.linear(), "bend twin with profile {s} {e}");
        }
        let lin = Profile::from_sliders(0.0, 0.0, 0.5);
        assert!(one("bend", 0, -75.0, lin).twin.is_some());
        let chain = ProcMap::new(min, max, lin, &[("twist".into(), 2, 30.0), ("taper".into(), 2, 0.3)]).unwrap();
        assert!(chain.twin.is_none());
        assert_eq!(chain.slice_axis(), Some(2));
        let bent = ProcMap::new(min, max, lin, &[("twist".into(), 2, 30.0), ("bend".into(), 1, 40.0)]).unwrap();
        assert_eq!(bent.slice_axis(), Some(2));
        let crossed = ProcMap::new(min, max, lin, &[("bend".into(), 1, 40.0), ("twist".into(), 2, 30.0)]).unwrap();
        assert_eq!(crossed.slice_axis(), None);
    }

    /// Every enclosure holds the float map and its finite-difference derivatives at points of
    /// the box, including boxes reaching past the profile's ends.
    #[test]
    fn enclosures_hold_the_map() {
        let k = Kernel::new(&solidcore::kernel::KernelOptions::default());
        let mut seed = 7u64;
        let mut rnd = || {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (seed >> 11) as f64 / (1u64 << 53) as f64
        };
        for m in maps() {
            let e = ExactThenLattice { proc: m.clone(), lattice: None };
            for _ in 0..200 {
                let c = [-11.0 + 22.0 * rnd(), -11.0 + 22.0 * rnd(), -1.0 + 42.0 * rnd()];
                let w = 0.05 + 3.0 * rnd();
                let b: Box3 = std::array::from_fn(|a| (c[a] - w, c[a] + w));
                let img = e.enclose_box(&k, b).unwrap().unwrap();
                let (jac, _) = e.enclose_jet(&k, b).unwrap().unwrap();
                for _ in 0..10 {
                    let p: [f64; 3] = std::array::from_fn(|a| b[a].0 + (b[a].1 - b[a].0) * rnd());
                    let q = m.eval(p);
                    for r in 0..3 {
                        assert!(img[r].0 <= q[r] && q[r] <= img[r].1, "image {r}: {q:?} not in {img:?} at {p:?}");
                    }
                    let hh = 1e-6;
                    for a in 0..3 {
                        let (mut p1, mut p0) = (p, p);
                        p1[a] += hh;
                        p0[a] -= hh;
                        if (b[a].0..=b[a].1).contains(&p1[a]) && (b[a].0..=b[a].1).contains(&p0[a]) {
                            let (q1, q0) = (m.eval(p1), m.eval(p0));
                            for r in 0..3 {
                                let d = (q1[r] - q0[r]) / (2.0 * hh);
                                assert!(jac[r][a].0 - 1e-5 <= d && d <= jac[r][a].1 + 1e-5, "J[{r}][{a}] {d} not in {:?}", jac[r][a]);
                            }
                        }
                    }
                }
            }
        }
    }

    /// The bend's spine table against plain fine Simpson quadrature.
    #[test]
    fn bend_table_matches_quadrature() {
        let p = Profile::from_sliders(-1.0, 0.6, 0.2);
        let t = Table::new(1.2, p);
        assert!(t.width() < 1e-9, "table width {}", t.width());
        for &x in &[-0.1, 0.0, 0.37, 0.5, 0.999, 1.1] {
            let n = 20000;
            let h = (x - T0) / n as f64;
            let f = |tau: f64| (1.2 * (p.f(tau) - p.f(0.2))).cos();
            let mut s = 0.0;
            for j in 0..=n {
                let c = if j == 0 || j == n { 1.0 } else if j % 2 == 1 { 4.0 } else { 2.0 };
                s += c * f(T0 + j as f64 * h);
            }
            let want = s * h / 3.0;
            let got = t.at(x, false);
            let enc = t.enclose(Ivl::from(x), false).0;
            assert!((got - want).abs() < 1e-9, "at {x}: {got} vs {want}");
            assert!(enc.lo <= want + 1e-12 && want - 1e-12 <= enc.hi, "at {x}: {want} not in {enc:?}");
        }
    }

    /// The linear profile reproduces the viewer's closed-form arc: the section at the position
    /// stays put and the ends turn by the bend's angle between them.
    #[test]
    fn wide_sin_cos_stays_bounded() {
        // A box across a whole 90° twist: the plain enclosure gives up here.
        for (lo, hi) in [(0.0, 1.6), (-0.01, 1.59), (-3.0, 3.5), (0.2, 0.3), (1.0, 7.5)] {
            let (s, c) = sin_cos(Ivl::new(lo, hi));
            assert!(s.lo >= -1.0 && s.hi <= 1.0 && c.lo >= -1.0 && c.hi <= 1.0);
            for i in 0..=200 {
                let x = lo + (hi - lo) * i as f64 / 200.0;
                assert!(s.lo <= x.sin() && x.sin() <= s.hi, "sin {x} not in {s:?}");
                assert!(c.lo <= x.cos() && x.cos() <= c.hi, "cos {x} not in {c:?}");
            }
            if hi - lo < 2.0 {
                assert!(s.hi - s.lo < 1.2 && c.hi - c.lo < 1.2, "loose: {s:?} {c:?}");
            }
        }
    }

    #[test]
    fn linear_bend_is_an_arc() {
        let m = ProcMap::new([-10.0, -10.0, 0.0], [10.0, 10.0, 40.0], Profile::from_sliders(0.0, 0.0, 0.5), &[("bend".into(), 1, 90.0)]).unwrap();
        let mid = m.eval([0.0, 0.0, 20.0]);
        assert!((mid[0]).abs() < 1e-12 && (mid[2] - 20.0).abs() < 1e-12, "{mid:?}");
        // the spine's ends lie on a circle of radius 40/(π/2) about (r, 0, 20)
        let r = 40.0 / std::f64::consts::FRAC_PI_2;
        for z in [0.0, 40.0] {
            let q = m.eval([0.0, 0.0, z]);
            let d = ((q[0] - r).powi(2) + (q[2] - 20.0).powi(2)).sqrt();
            assert!((d - r).abs() < 1e-9, "{q:?}: {d} vs {r}");
        }
    }
}
