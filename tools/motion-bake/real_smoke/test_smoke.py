"""Light checks: two three-frame synthetic writer outputs, no Blender or queue."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))


class CoverageTests(unittest.TestCase):
    def test_eye_pair_required_only_for_pinned_source(self):
        import smoke
        labels = [*smoke.CANON, 'LeftEye', 'RightEye']
        smoke.labels_map(labels, 'extraction', smoke.SOURCE_JOINTS)
        with self.assertRaisesRegex(ValueError, 'RightEye'):
            smoke.labels_map(labels[:-1], 'extraction', smoke.SOURCE_JOINTS)
        with self.assertRaisesRegex(ValueError, 'LeftEye'):
            smoke.labels_map(labels, 'target')

    def test_missing_finger_is_not_an_optional_unsampled_end(self):
        import smoke
        names = sorted(smoke.CANON - {'LeftHandPinky4'})
        with self.assertRaisesRegex(ValueError, 'LeftHandPinky4'):
            smoke.labels_map(names, 'source')

    def test_substitution_same_count_and_ambiguous_alias_rejected(self):
        import smoke
        names = list(smoke.CANON - {'Spine2'}) + ['Other']
        with self.assertRaisesRegex(ValueError, 'Spine2'):
            smoke.labels_map(names, 'target')
        with self.assertRaisesRegex(ValueError, 'duplicate.*Hips'):
            smoke.labels_map([*smoke.CANON, 'mixamorig7:Hips'], 'source')


class HierarchyTests(unittest.TestCase):
    def test_rewired_or_multiply_parented_joint_with_all_labels_present(self):
        import copy, json, struct, smoke
        row = smoke.read(smoke.ART/'roster-receipt.json')['fighters'][0]
        raw = (smoke.ART/row['file']).read_bytes()
        doc = json.loads(raw[20:20+struct.unpack_from('<I', raw, 12)[0]])
        joints = doc['skins'][0]['joints'][::-1]  # topology is not palette order
        labels = smoke.skin_labels(doc['nodes'], joints, 'fixture')
        ix = dict(zip(smoke.labels_map(labels, 'fixture'), joints))
        for remove_original in (True, False):
            nodes = copy.deepcopy(doc['nodes'])
            tip = ix['LeftHandIndex4']
            if remove_original:
                nodes[ix['LeftHandIndex3']]['children'].remove(tip)
            nodes[ix['RightHandIndex3']]['children'].append(tip)
            with self.subTest(remove_original=remove_original), self.assertRaisesRegex(ValueError, 'LeftHandIndex4.*LeftHandIndex3'):
                smoke.skin_labels(nodes, joints, 'fixture')


class GuardTests(unittest.TestCase):
    def test_importer_never_receives_catalog_as_its_working_source(self):
        import smoke
        work=smoke.SCRATCH/'not-created-by-test'
        cmds=list(smoke.commands({'targets':[]},work)); source=Path(cmds[0][cmds[0].index('--')+1])
        self.assertEqual(source, work/smoke.FBX.name)

    def test_queue_timeout_does_not_launch_or_release(self):
        import smoke, subprocess
        from unittest.mock import patch
        timeout=subprocess.CalledProcessError(3,'heavyq acquire')
        with patch.object(smoke.subprocess,'run',side_effect=timeout) as call:
            with self.assertRaises(subprocess.CalledProcessError), smoke.admission('test',{}):
                self.fail('admitted without a lock')
            self.assertEqual(call.call_count,1)
            self.assertIn('acquire',call.call_args.args[0])


class RecordTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        import verify, smoke, json, tempfile, subprocess
        import numpy as np
        from scipy.spatial.transform import Rotation as R
        cls.v = verify
        cls.t = smoke.target(smoke.read(smoke.ART/'roster-receipt.json')['fighters'][0])
        names, _, matrices = verify.bind(cls.t)
        p = matrices[:, :3, 3]; hip = p[names.index('Hips')]
        fs = []
        for angle in (0, 0.2, 0.4):
            q = R.from_rotvec([0,angle,0]); pos = hip + q.apply(p-hip) + [angle*.1,angle*.2,0]
            fs.append(np.column_stack([pos,np.tile(q.as_quat(), (len(p),1))]).ravel().tolist())
        cls.src = dict(names=names, rest=p.tolist(), frames=fs, times=[0,.1,.2], action='tiny fixture', sourceName='synthetic-not-fbx',sourceSha256=None,nativeFPS=10,sourceFrames=[0,2])
        cls.outputs = []
        with tempfile.TemporaryDirectory(dir=smoke.SCRATCH) as tmp:
            inp=Path(tmp)/'fixture.json'; inp.write_text(json.dumps(cls.src))
            for script in smoke.WRITERS:
                out=Path(tmp)/(script+'.json')
                subprocess.run([sys.executable,'-B',str(smoke.BAKE/script),str(inp),cls.t['path'],str(out)],check=True,cwd=tmp)
                cls.outputs.append(smoke.read(out))

    def test_actual_writers_on_tiny_fixture(self):
        for row in self.outputs: self.v.record(self.src,self.t,row)
        self.v.compare(*self.outputs)

    def test_bad_channels_rejected_even_with_correct_target_hash(self):
        import copy
        for fault in ('missing','bare','rotation','position','travel','nan','clock','old_hash','source_hash'):
            r=copy.deepcopy(self.outputs[0]); tracks=r['clip']['tracks']
            if fault=='missing': tracks.pop(10)
            if fault=='bare': tracks[0]['name']='Hips.quaternion'
            if fault=='rotation': tracks[0]['values']=[0,0,0,1]*3
            if fault=='position': tracks[-1]['values'][0]+=.02
            if fault=='travel': r['rootTravel'][1][1]+=.02
            if fault=='nan': tracks[1]['values'][0]=float('nan')
            if fault=='clock': tracks[1]['times'][1]*=2
            if fault=='old_hash': r['targetSha256']='a'*64
            if fault=='source_hash': r['source']['sha256']='a'*64
            with self.subTest(fault=fault), self.assertRaises(ValueError): self.v.record(self.src,self.t,r)

    def test_quaternion_parity_sign_invariant_but_real_drift_fails(self):
        import copy
        a=copy.deepcopy(self.outputs[0]); b=copy.deepcopy(a)
        b['clip']['tracks'][0]['values']=[-v for v in b['clip']['tracks'][0]['values']]
        self.v.compare(a,b)
        b['clip']['tracks'][-1]['values'][1]+=.01
        with self.assertRaises(ValueError): self.v.compare(a,b)


if __name__ == '__main__':
    unittest.main()
