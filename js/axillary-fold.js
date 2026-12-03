import { MathUtils, Vector3 } from 'three';

// Each target is sculpted for this body's elevated humerus. Measure abduction
// in the rib cage's frame so turning the fighter or leaning has no effect.
export function bindAxillaryFolds(mesh) {
  const poses = [];
  const direction = new Vector3();
  for (const [side, sign] of [['Left', 1], ['Right', -1]]) {
    const index = mesh.morphTargetDictionary?.['AxillaryFold_' + side];
    if (index === undefined) continue;
    const arm = mesh.skeleton.getBoneByName(side + 'Arm');
    const elbow = mesh.skeleton.getBoneByName(side + 'ForeArm');
    const restAngle = Math.atan2(sign * elbow.position.x, -elbow.position.y);
    poses.push({ index, sign, arm, elbow, restAngle });
  }
  if (!poses.length) return;
  const update = () => {
    for (const { index, sign, arm, elbow, restAngle } of poses) {
      direction.copy(elbow.position).applyQuaternion(arm.quaternion).applyQuaternion(arm.parent.quaternion);
      const lateral = sign * direction.x;
      const angle = Math.atan2(lateral, -direction.y) - restAngle;
      const sideFraction = Math.max(0, lateral) / Math.max(1e-8, Math.hypot(lateral, direction.z));
      mesh.morphTargetInfluences[index] = MathUtils.smoothstep(angle, .08, 1.34)
        * MathUtils.smoothstep(sideFraction, .30, .85);
    }
  };
  mesh.onBeforeRender = update;
  return update;
}
