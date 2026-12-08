//! The Mixamo humanoid skeleton: canonical bone names, parents, name
//! normalisation and rig validation.
//!
//! Mixamo exports name bones `mixamorig:Hips`; re-exports from Blender and
//! other tools number the namespace (`mixamorig1:Hips`, `mixamorig12:Hips`),
//! and three.js' `GLTFLoader` sanitizes `:` away (`mixamorigHips`). All of
//! them map to one canonical bare name (`Hips`) via [`canonical_name`], which
//! is how the rest of the port addresses bones.
//!
//! A rig is accepted in two forms (see [`validate`]):
//! * [`Form::Full`] — all 65 bones, including the three leaf "end" bones
//!   (`HeadTop_End`, `LeftToe_End`, `RightToe_End`);
//! * [`Form::NoEnds`] — the 62 deforming bones with none of the end bones
//!   (the pre-Mixamo-rename fighter GLBs).

/// The 65 canonical Mixamo bones with their canonical parents, parents first.
pub const BONES: [(&str, Option<&str>); 65] = [
    ("Hips", None),
    ("Spine", Some("Hips")),
    ("Spine1", Some("Spine")),
    ("Spine2", Some("Spine1")),
    ("Neck", Some("Spine2")),
    ("Head", Some("Neck")),
    ("HeadTop_End", Some("Head")),
    ("LeftShoulder", Some("Spine2")),
    ("LeftArm", Some("LeftShoulder")),
    ("LeftForeArm", Some("LeftArm")),
    ("LeftHand", Some("LeftForeArm")),
    ("LeftHandThumb1", Some("LeftHand")),
    ("LeftHandThumb2", Some("LeftHandThumb1")),
    ("LeftHandThumb3", Some("LeftHandThumb2")),
    ("LeftHandThumb4", Some("LeftHandThumb3")),
    ("LeftHandIndex1", Some("LeftHand")),
    ("LeftHandIndex2", Some("LeftHandIndex1")),
    ("LeftHandIndex3", Some("LeftHandIndex2")),
    ("LeftHandIndex4", Some("LeftHandIndex3")),
    ("LeftHandMiddle1", Some("LeftHand")),
    ("LeftHandMiddle2", Some("LeftHandMiddle1")),
    ("LeftHandMiddle3", Some("LeftHandMiddle2")),
    ("LeftHandMiddle4", Some("LeftHandMiddle3")),
    ("LeftHandRing1", Some("LeftHand")),
    ("LeftHandRing2", Some("LeftHandRing1")),
    ("LeftHandRing3", Some("LeftHandRing2")),
    ("LeftHandRing4", Some("LeftHandRing3")),
    ("LeftHandPinky1", Some("LeftHand")),
    ("LeftHandPinky2", Some("LeftHandPinky1")),
    ("LeftHandPinky3", Some("LeftHandPinky2")),
    ("LeftHandPinky4", Some("LeftHandPinky3")),
    ("RightShoulder", Some("Spine2")),
    ("RightArm", Some("RightShoulder")),
    ("RightForeArm", Some("RightArm")),
    ("RightHand", Some("RightForeArm")),
    ("RightHandThumb1", Some("RightHand")),
    ("RightHandThumb2", Some("RightHandThumb1")),
    ("RightHandThumb3", Some("RightHandThumb2")),
    ("RightHandThumb4", Some("RightHandThumb3")),
    ("RightHandIndex1", Some("RightHand")),
    ("RightHandIndex2", Some("RightHandIndex1")),
    ("RightHandIndex3", Some("RightHandIndex2")),
    ("RightHandIndex4", Some("RightHandIndex3")),
    ("RightHandMiddle1", Some("RightHand")),
    ("RightHandMiddle2", Some("RightHandMiddle1")),
    ("RightHandMiddle3", Some("RightHandMiddle2")),
    ("RightHandMiddle4", Some("RightHandMiddle3")),
    ("RightHandRing1", Some("RightHand")),
    ("RightHandRing2", Some("RightHandRing1")),
    ("RightHandRing3", Some("RightHandRing2")),
    ("RightHandRing4", Some("RightHandRing3")),
    ("RightHandPinky1", Some("RightHand")),
    ("RightHandPinky2", Some("RightHandPinky1")),
    ("RightHandPinky3", Some("RightHandPinky2")),
    ("RightHandPinky4", Some("RightHandPinky3")),
    ("LeftUpLeg", Some("Hips")),
    ("LeftLeg", Some("LeftUpLeg")),
    ("LeftFoot", Some("LeftLeg")),
    ("LeftToeBase", Some("LeftFoot")),
    ("LeftToe_End", Some("LeftToeBase")),
    ("RightUpLeg", Some("Hips")),
    ("RightLeg", Some("RightUpLeg")),
    ("RightFoot", Some("RightLeg")),
    ("RightToeBase", Some("RightFoot")),
    ("RightToe_End", Some("RightToeBase")),
];

/// The leaf bones Mixamo appends that carry no skin weights.
pub const END_BONES: [&str; 3] = ["HeadTop_End", "LeftToe_End", "RightToe_End"];

/// Strip any Mixamo namespace prefix: `mixamorig:`, `mixamorigN:` and their
/// colon-less sanitized forms (`mixamorigHips`, `mixamorig1Hips`). Names
/// without the prefix are returned unchanged.
pub fn canonical_name(raw: &str) -> &str {
    if let Some(rest) = raw.strip_prefix("mixamorig") {
        let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        let rest = rest.strip_prefix(':').unwrap_or(rest);
        if !rest.is_empty() {
            return rest;
        }
    }
    raw
}

/// The canonical parent of a canonical bone (`None` for `Hips`), or `None`
/// for names that are not Mixamo bones (check with [`is_bone`]).
pub fn parent_of(canonical: &str) -> Option<&'static str> {
    BONES.iter().find(|(n, _)| *n == canonical).and_then(|(_, p)| *p)
}

/// Whether `canonical` is one of the 65 Mixamo bones.
pub fn is_bone(canonical: &str) -> bool {
    BONES.iter().any(|(n, _)| *n == canonical)
}

/// Which accepted rig layout a skeleton matched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// 62 bones: every bone except the three end bones.
    NoEnds,
    /// All 65 bones.
    Full,
}

/// A bone whose parent differs from the Mixamo hierarchy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Misparent {
    pub bone: String,
    pub expected: Option<&'static str>,
    pub actual: Option<String>,
}

/// The outcome of [`validate`]. All names are canonical.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Report {
    /// The matched layout, `None` when bones are missing.
    pub form: Option<Form>,
    pub missing: Vec<&'static str>,
    pub extra: Vec<String>,
    /// Canonical names that occur more than once (e.g. `mixamorig:Hips` and
    /// `Hips` in the same skeleton).
    pub duplicates: Vec<String>,
    pub misparented: Vec<Misparent>,
}

impl Report {
    pub fn is_ok(&self) -> bool {
        self.form.is_some() && self.missing.is_empty() && self.extra.is_empty() && self.duplicates.is_empty() && self.misparented.is_empty()
    }
}

/// Validate a skeleton given as `(bone name, parent bone name)` pairs, raw
/// or canonical (`None` parent = no parent inside the skeleton). Missing end
/// bones are only reported when some but not all of them are present, so
/// both the 62- and 65-bone forms validate cleanly.
pub fn validate<'a, I>(bones: I) -> Report
where
    I: IntoIterator<Item = (&'a str, Option<&'a str>)>,
{
    let mut report = Report::default();
    let mut seen: Vec<(&str, Option<&str>)> = Vec::new();
    for (raw, parent) in bones {
        let name = canonical_name(raw);
        let parent = parent.map(canonical_name);
        if seen.iter().any(|(n, _)| *n == name) {
            if !report.duplicates.iter().any(|d| d == name) {
                report.duplicates.push(name.to_owned());
            }
            continue;
        }
        seen.push((name, parent));
        if !is_bone(name) {
            report.extra.push(name.to_owned());
        }
    }
    let ends = END_BONES.iter().filter(|e| seen.iter().any(|(n, _)| n == *e)).count();
    for (bone, _) in BONES.iter() {
        let is_end = END_BONES.contains(bone);
        if (!is_end || ends > 0) && !seen.iter().any(|(n, _)| n == bone) {
            report.missing.push(bone);
        }
    }
    for (name, parent) in &seen {
        if !is_bone(name) {
            continue;
        }
        let expected = parent_of(name);
        if expected != *parent {
            report.misparented.push(Misparent { bone: (*name).to_owned(), expected, actual: parent.map(str::to_owned) });
        }
    }
    if report.missing.is_empty() {
        report.form = Some(if ends == END_BONES.len() { Form::Full } else { Form::NoEnds });
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The full skeleton with a name decoration applied to every bone.
    fn skeleton(decorate: impl Fn(&str) -> String, ends: bool) -> Vec<(String, Option<String>)> {
        BONES
            .iter()
            .filter(|(n, _)| ends || !END_BONES.contains(n))
            .map(|(n, p)| (decorate(n), p.map(|p| decorate(p))))
            .collect()
    }

    fn check(bones: &[(String, Option<String>)]) -> Report {
        validate(bones.iter().map(|(n, p)| (n.as_str(), p.as_deref())))
    }

    #[test]
    fn table_is_a_tree_rooted_at_hips() {
        assert_eq!(BONES.len(), 65);
        assert_eq!(BONES.iter().filter(|(_, p)| p.is_none()).count(), 1);
        for (i, (n, p)) in BONES.iter().enumerate() {
            assert!(!BONES[..i].iter().any(|(m, _)| m == n), "duplicate {n}");
            if let Some(p) = p {
                assert!(BONES[..i].iter().any(|(m, _)| m == p), "{n}: parent {p} not listed before it");
            }
        }
        for e in END_BONES {
            assert!(!BONES.iter().any(|(_, p)| *p == Some(e)), "{e} must be a leaf");
        }
    }

    #[test]
    fn canonical_names() {
        for raw in ["Hips", "mixamorig:Hips", "mixamorig1:Hips", "mixamorig12:Hips", "mixamorigHips", "mixamorig1Hips"] {
            assert_eq!(canonical_name(raw), "Hips", "{raw}");
        }
        assert_eq!(canonical_name("mixamorig:LeftHandThumb1"), "LeftHandThumb1");
        assert_eq!(canonical_name("mixamorigHeadTop_End"), "HeadTop_End");
        // Not a prefix: left alone.
        assert_eq!(canonical_name("mixamorig"), "mixamorig");
        assert_eq!(canonical_name("mixamorig:"), "mixamorig:");
        assert_eq!(canonical_name("Armature"), "Armature");
        assert_eq!(canonical_name("Hips_mixamorig"), "Hips_mixamorig");
        assert_eq!(parent_of("LeftToe_End"), Some("LeftToeBase"));
        assert_eq!(parent_of("Hips"), None);
        assert!(is_bone("RightHandPinky4") && !is_bone("mixamorig:Hips"));
    }

    #[test]
    fn accepts_62_and_65_forms_in_every_naming() {
        let namings: [fn(&str) -> String; 5] = [
            |n| n.to_owned(),
            |n| format!("mixamorig:{n}"),
            |n| format!("mixamorig1:{n}"),
            |n| format!("mixamorig{n}"),
            |n| format!("mixamorig7{n}"),
        ];
        for decorate in namings {
            let full = check(&skeleton(decorate, true));
            assert!(full.is_ok(), "{full:?}");
            assert_eq!(full.form, Some(Form::Full));
            let no_ends = check(&skeleton(decorate, false));
            assert!(no_ends.is_ok(), "{no_ends:?}");
            assert_eq!(no_ends.form, Some(Form::NoEnds));
        }
    }

    #[test]
    fn reports_missing_extra_duplicate_and_misparented() {
        // Missing a deforming bone, one end bone of three, an extra bone that
        // also re-parents its child, and a duplicate under another prefix.
        let mut bones = skeleton(|n| format!("mixamorig:{n}"), true);
        bones.retain(|(n, _)| n != "mixamorig:LeftHandPinky4" && n != "mixamorig:HeadTop_End");
        bones.push(("mixamorig:Spine3".into(), Some("mixamorig:Spine2".into())));
        for (n, p) in bones.iter_mut() {
            if n == "mixamorig:Neck" {
                *p = Some("mixamorig:Spine3".into());
            }
        }
        bones.push(("Hips".into(), None));
        let r = check(&bones);
        assert!(!r.is_ok());
        assert_eq!(r.form, None);
        assert_eq!(r.missing, vec!["HeadTop_End", "LeftHandPinky4"]);
        assert_eq!(r.extra, vec!["Spine3".to_owned()]);
        assert_eq!(r.duplicates, vec!["Hips".to_owned()]);
        assert_eq!(
            r.misparented,
            vec![Misparent { bone: "Neck".into(), expected: Some("Spine2"), actual: Some("Spine3".into()) }]
        );
    }

    #[test]
    fn a_rootless_or_empty_skeleton_is_rejected() {
        let r = validate(std::iter::empty());
        assert_eq!(r.missing.len(), 62, "end bones are optional, the other 62 are not");
        let mut bones = skeleton(|n| n.to_owned(), false);
        bones[0].1 = Some("Armature".into());
        let r = check(&bones);
        assert_eq!(r.form, Some(Form::NoEnds), "all bones present");
        assert!(!r.is_ok(), "but Hips under a non-bone parent named in the skeleton is misparented");
    }
}
