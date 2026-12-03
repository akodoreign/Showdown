"""Set Shizue's SDXL reference negatives on a fresh ComfyUI API graph.

Import apply_negative(graph, view) after building the graph from approved 2D
inputs. This module only edits text. It never loads assets or submits a job.
The installed Hunyuan shape and multiview paint nodes have no negative text
input; do not add unsupported fields to those nodes.
"""
from copy import deepcopy

SHARED = (
    "shortcut, bulging eyeballs, exposed spherical eyes, raised bands across eyes, "
    "missing pupils, glowing eyes, oversized irises, carved temple grooves, pinched skull, "
    "long nose, raised trapezius, shrugging shoulders, webbed armpits, fused fingers, "
    "extra digits, extra limbs, cropped hands, cropped feet, duplicate figure, "
    "multiple views, distorted proportions, chibi, waxy skin, orange skin, "
    "hair, headband, eyeliner, mask, weapon, armor, shoes, clothing logos, watermark"
)
VIEW = {
    "front": "profile, three-quarter view, rear view, head turned, uneven arm height",
    "three-quarter": "straight-on front view, strict side profile, straight rear view",
    "profile": "front view, three-quarter view, rear view, two visible eyes, front-facing shoulders",
    "rear": "front view, profile, three-quarter view, visible face, mirrored face on back of head",
}


def apply_negative(graph, view):
    """Replace the actual negative conditioning of each reference sampler.

    Fails closed on unfamiliar conditioning wiring and on shared positive and
    negative encoders. The returned graph is independent of the input graph.
    """
    if view not in VIEW:
        raise ValueError(f"Unknown Shizue reference view: {view!r}")
    result = deepcopy(graph)

    def encoder(link):
        seen = set()
        while isinstance(link, list) and len(link) == 2:
            node_id, slot = link
            if node_id in seen or node_id not in result:
                break
            seen.add(node_id)
            node = result[node_id]
            inputs = node['inputs']
            if node['class_type'] == 'CLIPTextEncode' and slot == 0 and isinstance(inputs.get('text'), str):
                return node_id
            if node['class_type'] == 'ControlNetApplyAdvanced' and slot in (0, 1):
                link = inputs.get(('positive', 'negative')[slot])
            else:
                break
        raise ValueError(f"Cannot trace conditioning to CLIP text: {link!r}")

    positive, negative = set(), set()
    for node in result.values():
        if node['class_type'] in ('KSampler', 'KSamplerAdvanced'):
            inputs = node['inputs']
            if inputs.get('cfg', 0) <= 1:
                raise ValueError('Reference sampler must have CFG > 1 to use the negative prompt')
            positive.add(encoder(inputs.get('positive')))
            negative.add(encoder(inputs.get('negative')))
    if not negative or (positive & negative):
        raise ValueError('Expected separate positive and negative SDXL conditioning')
    for node_id in negative:
        result[node_id]['inputs']['text'] = f"{SHARED}, {VIEW[view]}"
    return result
