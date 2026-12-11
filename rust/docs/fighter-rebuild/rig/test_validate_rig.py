import io
import struct
import unittest
from pathlib import Path

import validate_rig as rig

FIXTURE = Path(__file__).resolve().parents[3] / 'crates/scene/tests/synthetic-mixamo65.glb'


class ContainerTests(unittest.TestCase):
    def test_existing_scene_fixture_is_embedded_glb(self):
        with FIXTURE.open('rb') as f:
            doc, offset = rig.container(f)
            self.assertEqual(len(doc['skins'][0]['joints']), 65)
            self.assertGreater(offset, 20)

    def test_truncated_container(self):
        with self.assertRaisesRegex(ValueError, 'length'):
            rig.container(io.BytesIO(struct.pack('<4sII', b'glTF', 2, 28)))


class BindTests(unittest.TestCase):
    def setUp(self):
        self.f = io.BytesIO(FIXTURE.read_bytes())  # small tracked fixture only
        self.g, self.offset = rig.container(self.f)
        self.skin = self.g['skins'][0]

    def inspect(self, strict=True):
        return rig.inspect(self.f, self.g, self.offset, strict)

    def test_reference_worlds_include_nonjoint_ancestor_and_reverse_palette(self):
        r = self.inspect()
        self.assertEqual(r['skins'][0]['form'], 'Full')
        self.assertLess(r['skins'][0]['max_bind_error'], 1e-5)
        self.assertEqual(r['issues']['weight_sum']['count'], 66)
        self.assertIn('vertex 1', r['issues']['weight_sum']['examples'][0])

    def test_wrong_actual_parent_named(self):
        nodes = self.g['nodes']
        head = next(i for i,n in enumerate(nodes) if n.get('name') == 'mixamorig:Head')
        parent = next(n for n in nodes if head in n.get('children', []))
        parent['children'].remove(head)
        nodes[self.skin['skeleton']]['children'].append(head)
        self.assertIn('Head: expected Neck, got Hips', str(self.inspect()['issues']['parent']))

    def test_checked_bind_slot(self):
        a = self.g['accessors'][self.skin['inverseBindMatrices']]
        self.f.seek(self.offset + self.g['bufferViews'][a['bufferView']]['byteOffset'])
        self.f.write(struct.pack('<16f', *([0]*16)))
        self.assertIn('palette 0', str(self.inspect()['issues']['inverse_bind']))

    def test_partial_ends_not_accepted_even_in_runtime_mode(self):
        self.skin['joints'].remove(next(i for i,n in enumerate(self.g['nodes']) if n.get('name') == 'mixamorig:HeadTop_End'))
        r = self.inspect(False)
        self.assertIn('HeadTop_End', str(r['issues']['missing']))


    def test_unbound_weighted_mesh_not_hidden_by_second_actor(self):
        self.g['nodes'].append({'mesh': 0})
        self.g['scenes'][0]['nodes'].append(len(self.g['nodes'])-1)
        self.assertIn('unbound_weights', self.inspect()['issues'])

    def test_62_bare_names_and_chunk_boundaries(self):
        # Small legacy palette; force many chunks when reading each attribute.
        from unittest.mock import patch
        with patch.object(rig, 'BLOCK', 128):
            nodes = self.g['nodes']
            old = self.skin['joints']
            slots = [i for i,j in enumerate(old) if not nodes[j]['name'].endswith('_End')]
            self.skin['joints'] = [old[i] for i in slots]
            for j in self.skin['joints']:
                nodes[j]['name'] = nodes[j]['name'].removeprefix('mixamorig:')
            ib = self.g['accessors'][6]
            mats = list(rig.Access(self.g,6,'MAT4',(5126,)).rows(self.f,self.offset))
            ib['count'] = len(slots)
            for acc, data in [(6, b''.join(struct.pack('<16f',*mats[i]) for i in slots)),
                              (4, bytes(self.g['accessors'][4]['count'] * 8)),
                              (5, struct.pack('<4f',1,0,0,0)*self.g['accessors'][5]['count'])]:
                self.f.seek(self.offset + self.g['bufferViews'][self.g['accessors'][acc]['bufferView']]['byteOffset'])
                self.f.write(data)
            legacy = self.inspect(False)
            self.assertEqual(legacy['skins'][0]['form'],'NoEnds')
            self.assertEqual(legacy['issues'],{})
            self.assertEqual(set(self.inspect(True)['issues']),{'release_name','release_form'})

    def test_inactive_scene_cannot_pass(self):
        self.g['scenes'][0]['nodes'] = [1]
        self.assertIn('default_scene', self.inspect()['issues'])

    def test_cli_row_keeps_hash_and_names_receipt_mismatch(self):
        row = rig.audit_file(FIXTURE, 'test', '0'*64, True)
        self.assertEqual(len(row['sha256']), 64)
        self.assertIn('receipt_hash', row['issues'])
        self.assertFalse(row['passed'])

    def test_float_nan_negative_and_invalid_joint(self):
        def write_at(i, fmt, values):
            v = self.g['bufferViews'][self.g['accessors'][i]['bufferView']]
            self.f.seek(self.offset + v['byteOffset'])
            self.f.write(struct.pack(fmt, *values))
        write_at(5, '<4f', [float('nan'), -.2, .5, .7])
        write_at(4, '<4H', [66, 1, 2, 3])
        issues = self.inspect()['issues']
        for key in ['weight_range','joint_index','weight_sum']:
            self.assertIn('vertex 0', str(issues[key]))

    def test_quantized_interleaved_weights_with_offset(self):
        a = self.g['accessors'][5]
        a.update(componentType=5121, normalized=True, byteOffset=4)
        view = self.g['bufferViews'][a['bufferView']]
        view['byteStride'] = 16
        self.f.seek(self.offset + view['byteOffset'])
        self.f.write((b'pad!' + bytes([255,0,0,0]) + bytes(8)) * a['count'])
        self.assertNotIn('weight_sum', self.inspect()['issues'])
        a['normalized'] = False
        with self.assertRaisesRegex(ValueError, 'normalized'): self.inspect()

    def test_duplicate_cycle_second_set_and_bad_bounds(self):
        self.g['meshes'][0]['primitives'][0]['attributes']['WEIGHTS_1'] = 5
        self.g['nodes'][self.skin['joints'][0]]['name'] = 'mixamorig12:Hips'
        issues = self.inspect()['issues']
        for key in ['extra_set','duplicate','release_name']: self.assertIn(key, issues)
        self.g['accessors'][5]['count'] += 1
        with self.assertRaisesRegex(ValueError, 'bounds'): self.inspect()
        self.g['nodes'][4]['children'].append(1)
        with self.assertRaisesRegex(ValueError, 'cycle'): self.inspect()


if __name__ == '__main__':
    unittest.main()
