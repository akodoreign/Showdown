"""Name lookup only: skin indices, exported labels and GLB bytes stay untouched."""

# Keep the existing bake prerequisites; optional unsampled joints inherit their parent.
REQUIRED = ('Hips', 'Head', *(side + part for side in ('Left', 'Right')
                             for part in ('UpLeg', 'Leg', 'Foot', 'ToeBase')))


def canonical_name(label):
    """Match rust/crates/scene/src/mixamo.rs; do not trim arbitrary namespaces."""
    if label.startswith('mixamorig'):
        suffix = label[len('mixamorig'):].lstrip('0123456789').removeprefix(':')
        if suffix:
            return suffix
    return label


def extraction_joints(bones, aliases):
    """Resolve imported FBX names before sampling, keeping the original pose bones."""
    result = {}
    for bone in bones:
        # The FBX importer can retain a DCC hierarchy path / namespace.
        leaf = bone.name.rsplit('|', 1)[-1].rsplit(':', 1)[-1]
        key = canonical_name(aliases.get(bone.name, leaf))
        if key in result:
            raise ValueError(f'Ambiguous FBX joint {key!r}: {result[key].name!r} and {bone.name!r}')
        result[key] = bone
    return result


def joint_index(labels, side):
    index = {}
    for i, label in enumerate(labels):
        key = canonical_name(label)
        if key in index:
            old = index[key]
            raise ValueError(f'Ambiguous {side} joint {key!r}: [{old}] {labels[old]!r} and [{i}] {label!r}')
        index[key] = i
    missing = [key for key in REQUIRED if key not in index]
    if missing:
        raise ValueError(f'Missing required {side} joints: {", ".join(missing)}')
    return index


def resolve_joints(source_labels, target_labels):
    """Return canonical → original index maps in source and target storage order."""
    return joint_index(source_labels, 'source'), joint_index(target_labels, 'target')
