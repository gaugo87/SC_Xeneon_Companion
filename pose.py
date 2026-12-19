"""Static relaxed stance for the standard human rig, before orthographic projection."""
import struct

import numpy as np


def skeleton(skin):
    """Return joints in palette order. Each record ends with its absolute bind translation."""
    if skin[:4] != b"#ivo":
        raise ValueError("Unsupported skeleton")
    count = struct.unpack_from("<I", skin, 8)[0]
    if not 0 < count <= 256:
        raise ValueError("Invalid skin directory")
    for kind, version, offset in struct.iter_unpack("<IIQ", skin[16:16 + count * 16]):
        if (kind, version) != (0xC2011111, 0x900):
            continue
        n = struct.unpack_from("<I", skin, offset)[0]
        offset += 4
        if not 0 < n <= 8192 or offset + 68 * n >= len(skin):
            raise ValueError("Incomplete skeleton")
        names = skin[offset + 68 * n:].split(b"\0", n)
        joints = []
        for i in range(n):
            pos = offset + 68 * i
            parent = struct.unpack_from("<i", skin, pos + 8)[0]
            pivot = np.frombuffer(skin, "<f4", 3, pos + 56).astype(float)
            if not names[i] or parent >= i or not np.isfinite(pivot).all():
                raise ValueError("Invalid joint")
            joints.append((names[i].decode("ascii"), parent, pivot))
        return joints
    raise ValueError("Missing skeleton")


def unit(vector):
    length = np.linalg.norm(vector)
    if length < 1e-6:
        raise ValueError("Invalid joint axis")
    return vector / length


def frame(axis, forward):
    along = unit(axis)
    normal = unit(np.cross(along, forward))
    return np.column_stack((along, np.cross(normal, along), normal))


def relaxed_pose(reference):
    """Derive a single set of rigid transforms from the base suit for every armour layer."""
    bind = {key: pos for key, _, pos in skeleton(reference)}
    pose = {}
    for side, sign in (("Left", -1), ("Right", 1)):
        arm, elbow, hand, knuckle, index, pinky = (
            bind[side + key] for key in ("Arm", "ForeArm", "Hand", "HandMiddle1",
                                         "HandIndex1", "HandPinky1"))
        upper, lower = elbow - arm, hand - elbow
        # The elbow folds towards the front. Keep a little space for hip and chest plates.
        upper_axis = unit(np.array([sign * 0.34, -0.10, -1.0]))
        lower_axis = unit(np.array([sign * 0.075, 0.26 + sign * 0.035, -1.0]))
        palm_axis = unit(np.array([-sign * 0.12, 0.12 + sign * 0.035, -1.0]))
        front = np.array([-sign * 0.20, 1.0, 0.0])
        bent = arm + np.linalg.norm(upper) * upper_axis
        wrist = bent + np.linalg.norm(lower) * lower_axis
        for key, origin, target, rotation in (
            ("Arm", arm, arm, frame(upper_axis, front) @ frame(upper, lower).T),
            ("ForeArm", elbow, bent, frame(lower_axis, front) @ frame(lower, -upper).T),
            ("Hand", hand, wrist, frame(palm_axis, front) @ frame(knuckle - hand, index - pinky).T)
        ):
            pose[side + key] = np.column_stack((rotation - np.eye(3), target - rotation @ origin))
    return pose


def skin_points(points, stream, joints, pose):
    """Blend vertex displacements with the file's four or eight original joint weights."""
    width = stream.shape[1] // 3
    if width not in (4, 8) or stream.shape != (len(points), width * 3):
        raise ValueError("Unsupported joint weights")
    indices = stream[:, :width * 2].copy().view("<u2")
    weights = stream[:, width * 2:]
    palette = np.zeros((len(joints), 3, 4))
    for i, (name, parent, _) in enumerate(joints):
        if name in pose:
            palette[i] = pose[name]
        elif parent >= 0:
            palette[i] = palette[parent]
    if not palette.any():
        return points
    totals = weights.sum(axis=1)
    out = points.copy()
    for slot in range(width):
        active = weights[:, slot] > 0
        if not active.any():
            continue
        ids = indices[active, slot]
        if ids.max() >= len(joints):
            raise ValueError("Unknown weighted joint")
        transform = palette[ids]
        displacement = np.einsum("ijk,ik->ij", transform[:, :, :3], points[active])
        blend = weights[active, slot] / totals[active]
        out[active] += (displacement + transform[:, :, 3]) * blend[:, None]
    return out
