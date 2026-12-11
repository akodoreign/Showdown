//! Live motion parity. World matrices represent joints, not skin palettes.
use glam::{DMat4, DQuat, DVec3};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::BufRead,
};
pub type Res<T> = Result<T, String>;
pub type Trs = [f64; 10];
const ANG: f64 = 0.001;
const DIST: f64 = 0.0001;
const FK: f64 = 0.00005;
fn unit(a: [f64; 4]) -> Res<DQuat> {
    let q = DQuat::from_array(a);
    let n = q.length();
    if n.is_finite() && n > 1e-12 {
        Ok(q / n)
    } else {
        Err("invalid quaternion".into())
    }
}
fn rot(p: Trs) -> Res<DQuat> {
    unit(p[3..7].try_into().unwrap())
}
pub fn angle(a: [f64; 4], b: [f64; 4]) -> Res<f64> {
    let q = unit(a)?.conjugate() * unit(b)?;
    Ok(2. * DVec3::new(q.x, q.y, q.z).length().atan2(q.w.abs()))
}
pub fn matrix(p: Trs) -> DMat4 {
    // FK uses raw xyzw just as Three.Matrix4.compose does.
    DMat4::from_scale_rotation_translation(
        DVec3::from_slice(&p[7..]),
        DQuat::from_array(p[3..7].try_into().unwrap()),
        DVec3::from_slice(&p[..3]),
    )
}
fn diff(a: DMat4, b: DMat4) -> f64 {
    (a - b)
        .to_cols_array()
        .into_iter()
        .map(f64::abs)
        .fold(0., f64::max)
}
fn nums<const N: usize>(v: &Value) -> Res<[f64; N]> {
    let a = v.as_array().ok_or("expected array")?;
    if a.len() != N {
        return Err(format!("expected {N} values, got {}", a.len()));
    }
    let mut out = [0.; N];
    for (o, x) in out.iter_mut().zip(a) {
        *o = x
            .as_f64()
            .filter(|x| x.is_finite())
            .ok_or("invalid finite number")?;
    }
    Ok(out)
}
fn text<'a>(v: &'a Value, k: &str) -> Res<&'a str> {
    v[k].as_str()
        .filter(|x| !x.is_empty())
        .ok_or_else(|| format!("missing {k}"))
}
fn uint(v: &Value, k: &str) -> Res<u64> {
    v[k].as_u64().ok_or_else(|| format!("invalid integer {k}"))
}
fn canon(n: &str) -> &str {
    // GLTFLoader strips ':'; Rust retains it. This alias is narrow, not fuzzy.
    n.strip_prefix("mixamorig")
        .map(|s| {
            s.trim_start_matches(|c: char| c.is_ascii_digit())
                .trim_start_matches(':')
        })
        .filter(|s| !s.is_empty())
        .unwrap_or(n)
}
#[derive(Clone, Debug)]
pub struct Node {
    pub name: String,
    pub parent: Option<usize>,
    pub joint: bool,
    pub rest: Trs,
}
#[derive(Clone, Debug)]
pub struct Rig {
    pub nodes: Vec<Node>,
    pub bind: String,
    pub plane: String,
    pub basis: DQuat,
    pub metres: f64,
    pub row_major: bool,
}
impl Rig {
    pub fn parse(v: &Value, fmt: &Value) -> Res<Self> {
        if uint(fmt, "hz")? != 60 {
            return Err("expected 60 Hz".into());
        }
        let metres = match text(fmt, "worldUnit")? {
            "metre" => 1.,
            "centimetre" => 0.01,
            _ => return Err("unknown world units".into()),
        };
        let row_major = match text(fmt, "worldMatrix")?.split_whitespace().next() {
            Some("row-major") => true,
            Some("column-major") => false,
            _ => return Err("unknown matrix layout".into()),
        };
        let basis = if !fmt["axesToCommon"].is_null() {
            unit(nums(&fmt["axesToCommon"])?)?
        } else if text(fmt, "axes")?.starts_with("+X arena right, +Y up, +Z depth") {
            DQuat::IDENTITY
        } else {
            return Err("unknown axes: declare axesToCommon".into());
        };
        if !v["issues"].as_array().is_some_and(Vec::is_empty) {
            return Err(format!("binding issues: {}", v["issues"]));
        }
        let mut nodes = Vec::new();
        for n in v["nodes"].as_array().ok_or("missing rig nodes")? {
            let parent = if n["parent"].is_null() {
                None
            } else {
                Some(uint(n, "parent")? as usize)
            };
            nodes.push(Node {
                name: n["name"].as_str().ok_or("missing raw name")?.into(),
                parent,
                joint: n["joint"].as_bool().ok_or("missing joint flag")?,
                rest: nums(&n["rest"])?,
            });
        }
        let bind = text(v, "bindSha")?.to_owned();
        if bind.len() != 64 || !bind.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err("invalid bind SHA-256".into());
        }
        let r = Self {
            nodes,
            bind,
            plane: text(fmt, "plane")?.into(),
            basis,
            metres,
            row_major,
        };
        r.names()?;
        Ok(r)
    }
    fn names(&self) -> Res<BTreeMap<&str, usize>> {
        let mut out = BTreeMap::new();
        for (i, n) in self.nodes.iter().enumerate() {
            if n.parent.is_some_and(|p| p >= i) {
                return Err(format!("bad parent/cycle at {}", n.name));
            }
            rot(n.rest)?;
            if n.joint {
                let k = canon(&n.name);
                if k.is_empty() {
                    return Err(format!("missing channel name at index {i}"));
                }
                if let Some(j) = out.insert(k, i) {
                    return Err(format!(
                        "ambiguous channel {k}: {:?}, {:?}",
                        self.nodes[j].name, n.name
                    ));
                }
            }
        }
        if out.is_empty() {
            return Err("zero skin joints".into());
        }
        Ok(out)
    }
    fn parent(&self, i: usize) -> Option<usize> {
        let mut p = self.nodes[i].parent;
        while let Some(j) = p {
            if self.nodes[j].joint {
                return p;
            }
            p = self.nodes[j].parent;
        }
        None
    }
    fn axes(&self, f: Option<&Frame>) -> Res<Vec<DQuat>> {
        let mut out = Vec::<DQuat>::new();
        for (i, n) in self.nodes.iter().enumerate() {
            // These capture schemas encode the displayed model transform at
            // index 0, after the separate placement slot. Keep its bind basis
            // but do not include dynamic model yaw/fall in skeletal deltas.
            let display = i == 0
                && !n.joint
                && matches!(
                    self.plane.as_str(),
                    "js-match-final-cpu"
                        | "js-training-motion-browser-cpu"
                        | "native-controller-poseframe"
                );
            let local = if display {
                n.rest
            } else {
                f.map_or(n.rest, |f| f.local[i + 1])
            };
            out.push(n.parent.map_or(self.basis, |p| out[p]) * rot(local)?);
        }
        Ok(out)
    }
    /// Local motion relative to the nearest skinned parent, including every
    /// intermediary; express the delta on the common bind-stage axes.
    fn delta(&self, i: usize, rest: &[DQuat], now: &[DQuat]) -> DQuat {
        let p = self.parent(i);
        let r = p.map_or(DQuat::IDENTITY, |p| rest[p]).conjugate() * rest[i];
        let n = p.map_or(DQuat::IDENTITY, |p| now[p]).conjugate() * now[i];
        rest[i] * r.conjugate() * n * rest[i].conjugate()
    }
    pub fn fk(&self, local: &[Trs]) -> Res<Vec<DMat4>> {
        if local.len() != self.nodes.len() + 1 {
            return Err("invalid local node count".into());
        }
        let mut out = vec![matrix(local[0])];
        for (i, n) in self.nodes.iter().enumerate() {
            out.push(out[n.parent.map_or(0, |p| p + 1)] * matrix(local[i + 1]));
        }
        Ok(out)
    }
    pub fn common_world(&self, m: DMat4) -> DMat4 {
        let basis = DMat4::from_quat(self.basis);
        let mut m = basis * m * basis.transpose();
        for i in 0..3 {
            m.w_axis[i] *= self.metres;
        }
        m
    }
    pub fn verify(&self, f: &Frame) -> Res<()> {
        let world = self.fk(&f.local)?;
        if world.len() != f.world.len() {
            return Err("invalid world node count".into());
        }
        for (i, (&a, b)) in f.world.iter().zip(world).enumerate() {
            let a = self.common_world(a);
            let b = self.common_world(b);
            let d = diff(a, b);
            if !a.is_finite() || !b.is_finite() || d > FK {
                return Err(format!(
                    "{} bone {:?}: FK/world/layout max={d:.8}",
                    f.label(),
                    i.checked_sub(1)
                        .map_or("<placement>", |j| self.nodes[j].name.as_str())
                ));
            }
        }
        Ok(())
    }
}
#[derive(Clone, Debug)]
pub struct Frame {
    pub scenario: String,
    pub slot: u64,
    pub wall: u64,
    pub sim: u64,
    pub facing: i64,
    pub sf: f64,
    pub mf: f64,
    pub state: String,
    pub mv: Option<String>,
    pub source: Value,
    pub local: Vec<Trs>,
    pub world: Vec<DMat4>,
}
impl Frame {
    pub fn parse(v: &Value, r: &Rig) -> Res<Self> {
        let (mut local, mut world) = (Vec::new(), Vec::new());
        for p in v["nodes"].as_array().ok_or("missing frame nodes")? {
            let a = nums::<26>(p)?;
            local.push(a[..10].try_into().unwrap());
            let m = DMat4::from_cols_array(a[10..].try_into().unwrap());
            world.push(if r.row_major { m.transpose() } else { m });
        }
        Self::metadata(v, local, world)
    }
    pub fn rotation_row(v: &Value, r: &Rig) -> Res<Self> {
        let rows = v["rotations"].as_array().ok_or("missing rotation rows")?;
        if rows.len() != r.nodes.len() + 1 {
            return Err("invalid rotation node count".into());
        }
        let mut local = Vec::with_capacity(rows.len());
        for (i, row) in rows.iter().enumerate() {
            let q = nums::<4>(row)?;
            if (DQuat::from_array(q).length_squared() - 1.).abs() > 0.000_21 {
                return Err(format!("invalid xyzw at rotation node {i}"));
            }
            let mut p = i
                .checked_sub(1)
                .map_or_else(super::neutral, |i| r.nodes[i].rest);
            p[3..7].copy_from_slice(&q);
            local.push(p);
        }
        // Rotation-only data contains no observed world matrices.
        Self::metadata(v, local, Vec::new())
    }
    fn metadata(v: &Value, local: Vec<Trs>, world: Vec<DMat4>) -> Res<Self> {
        let num = |k: &str| {
            v[k].as_f64()
                .filter(|x| x.is_finite())
                .ok_or_else(|| format!("invalid {k}"))
        };
        let f = Self {
            scenario: text(v, "scenario_id")?.into(),
            slot: uint(v, "actor_slot")?,
            wall: uint(v, "wall_tick")?,
            sim: uint(v, "sim_tick")?,
            facing: v["facing"].as_i64().ok_or("missing facing")?,
            sf: num("sf")?,
            mf: num("mf")?,
            state: text(v, "state")?.into(),
            mv: v["move"].as_str().map(str::to_owned),
            source: v["source"].clone(),
            local,
            world,
        };
        if ![1, 2].contains(&f.slot) || ![-1, 1].contains(&f.facing) || f.sim > f.wall {
            return Err(format!("invalid frame join: {}", f.label()));
        }
        if !f.source.as_array().is_some_and(|s| {
            !s.is_empty()
                && s.iter().all(|s| {
                    s["provider"].is_string()
                        && (s["source"].is_string() || s["source"].is_number())
                })
        }) {
            return Err("missing source/provider".into());
        }
        Ok(f)
    }
    pub fn line(l: &str, r: &Rig) -> Res<Self> {
        Self::parse(&serde_json::from_str(l).map_err(|e| e.to_string())?, r)
    }
    pub fn label(&self) -> String {
        format!(
            "{} actor={} facing={} wall={} sim={} {} sf={} mf={} move={:?}",
            self.scenario,
            self.slot,
            self.facing,
            self.wall,
            self.sim,
            self.state,
            self.sf,
            self.mf,
            self.mv
        )
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Exact,
    RestAxis,
}
pub struct Compare<'a> {
    a: &'a Rig,
    b: &'a Rig,
    mode: Mode,
    rows: Vec<(usize, usize)>,
    ar: Vec<DQuat>,
    br: Vec<DQuat>,
}
impl<'a> Compare<'a> {
    pub fn new(a: &'a Rig, b: &'a Rig, mode: Mode) -> Res<Self> {
        let l = a.names()?;
        let r = b.names()?;
        let missing = l.keys().filter(|k| !r.contains_key(*k)).collect::<Vec<_>>();
        let extra = r.keys().filter(|k| !l.contains_key(*k)).collect::<Vec<_>>();
        if !missing.is_empty() || !extra.is_empty() {
            return Err(format!(
                "missing native channels: {missing:?}; missing JS channels: {extra:?}"
            ));
        }
        let mut rows = Vec::new();
        for (i, n) in a.nodes.iter().enumerate().filter(|(_, n)| n.joint) {
            let j = r[canon(&n.name)];
            let l = a.parent(i).map(|p| canon(&a.nodes[p].name));
            let r = b.parent(j).map(|p| canon(&b.nodes[p].name));
            if l != r {
                return Err(format!(
                    "different skinned parent for {:?}: {l:?} vs {r:?}",
                    n.name
                ));
            }
            rows.push((i, j));
        }
        if mode == Mode::Exact && (a.bind != b.bind || a.plane != b.plane) {
            return Err(format!(
                "different bind or capture plane: {} {} vs {} {}; use explicit rest-axis diagnostic",
                a.bind, a.plane, b.bind, b.plane
            ));
        }
        Ok(Self {
            a,
            b,
            mode,
            rows,
            ar: a.axes(None)?,
            br: b.axes(None)?,
        })
    }
    pub fn frame(&self, a: &Frame, b: &Frame) -> Res<usize> {
        self.frame_with_policy(a, b, false, |_| false)
    }
    pub fn frame_with_policy(
        &self,
        a: &Frame,
        b: &Frame,
        rotation_only: bool,
        mut accept_rotation: impl FnMut(&str) -> bool,
    ) -> Res<usize> {
        if rotation_only && self.mode != Mode::RestAxis {
            return Err("rotation-only capture requires RestAxis".into());
        }
        let label = || {
            format!(
                "JS {} source={} | native {} source={}",
                a.label(),
                a.source,
                b.label(),
                b.source
            )
        };
        let key = |f: &Frame| (f.slot, f.wall, f.sim, f.facing, f.sf, f.mf);
        if key(a) != key(b) || a.scenario != b.scenario || a.state != b.state || a.mv != b.mv {
            return Err(format!("join divergence: {}", label()));
        }
        if rotation_only {
            if a.local.len() != self.a.nodes.len() + 1 || b.local.len() != self.b.nodes.len() + 1 {
                return Err(format!("rotation node count: {}", label()));
            }
        } else {
            self.a.verify(a)?;
            self.b.verify(b)?;
        }
        let axes = if self.mode == Mode::RestAxis {
            Some((self.a.axes(Some(a))?, self.b.axes(Some(b))?))
        } else {
            None
        };
        for &(i, j) in &self.rows {
            let p = a.local[i + 1];
            let q = b.local[j + 1];
            let (x, y) = if let Some((l, r)) = &axes {
                (self.a.delta(i, &self.ar, l), self.b.delta(j, &self.br, r))
            } else {
                (rot(p)?, rot(q)?)
            };
            let err = angle(x.to_array(), y.to_array())?;
            let fail = |metric: &str, err: f64, cap: f64| {
                Err(format!(
                    "{} bone {:?} / {:?}: {metric}={err:.8} > {cap}",
                    label(),
                    self.a.nodes[i].name,
                    self.b.nodes[j].name
                ))
            };
            if err > ANG {
                let message = format!(
                    "{} bone {:?} / {:?}: rotation_rad={err:.8} > {ANG}; JS local xyzw={:?}; native local xyzw={:?}; compared xyzw={:?} / {:?}",
                    label(),
                    self.a.nodes[i].name,
                    self.b.nodes[j].name,
                    &p[3..7],
                    &q[3..7],
                    x.to_array(),
                    y.to_array()
                );
                if !accept_rotation(&message) {
                    return Err(message);
                }
            }
            if self.mode == Mode::Exact {
                let local_m = (DVec3::from_slice(&p[..3]) * self.a.metres
                    - DVec3::from_slice(&q[..3]) * self.b.metres)
                    .length();
                if local_m > DIST {
                    return fail("local_translation_m", local_m, DIST);
                }
                let x = self.a.common_world(a.world[i + 1]);
                let y = self.b.common_world(b.world[j + 1]);
                let pos = (x.w_axis - y.w_axis).truncate().length();
                if pos > DIST {
                    return fail("world_position_m", pos, DIST);
                }
                let d = diff(x, y);
                if d > ANG {
                    return fail("world_matrix_component", d, ANG);
                }
                let s = (DVec3::from_slice(&p[7..]) - DVec3::from_slice(&q[7..]))
                    .abs()
                    .max_element();
                if s > DIST {
                    return fail("local_scale", s, DIST);
                }
            }
        }
        Ok(self.rows.len())
    }
    /// Ordered streaming join. Return the first divergent row and joint.
    pub fn lines(&self, a: impl BufRead, b: impl BufRead) -> Res<(usize, usize)> {
        let (mut n, mut joints, mut prev) = (0, 0, None::<Frame>);
        let (mut a, mut b) = (a.lines(), b.lines());
        let mut done = BTreeSet::new();
        loop {
            match (a.next(), b.next()) {
                (Some(l), Some(r)) => {
                    let l = Frame::line(&l.map_err(|e| e.to_string())?, self.a)
                        .map_err(|e| format!("JS row {}: {e}", n + 1))?;
                    let r = Frame::line(&r.map_err(|e| e.to_string())?, self.b)
                        .map_err(|e| format!("native row {}: {e}", n + 1))?;
                    if let Some(p) = &prev {
                        if p.scenario == l.scenario && p.slot == l.slot {
                            if l.wall != p.wall + 1 || !(p.sim..=p.sim + 1).contains(&l.sim) {
                                return Err(format!(
                                    "noncontiguous frame {} after {}",
                                    l.label(),
                                    p.label()
                                ));
                            }
                        } else {
                            done.insert((p.scenario.clone(), p.slot));
                            if done.contains(&(l.scenario.clone(), l.slot)) {
                                return Err(format!("duplicate scenario block: {}", l.label()));
                            }
                        }
                    }
                    joints += self.frame(&l, &r)?;
                    prev = Some(l);
                    n += 1;
                }
                (None, None) => {
                    return if n > 0 {
                        Ok((n, joints))
                    } else {
                        Err("empty trace is not parity evidence".into())
                    };
                }
                _ => return Err(format!("unequal frame count after {n} joined rows")),
            }
        }
    }
}
