"""Synthetic palette checks for the static pilot stance."""
import unittest
import struct
from unittest.mock import patch

import numpy as np
import pose
from outfits import skin_paths
from pilot import triangles


class PoseTests(unittest.TestCase):
    def test_head_skin_skips_covered_hair_and_other_rigs(self):
        prefix = "Objects/Characters/Human/"
        entries = [
            ("main.path", prefix + "heads/shared/hair/male/m_hair.skin"),
            ("main.SubGeometry[0].path", prefix + "heads/shared/hair/male/m_mask.skin"),
            ("main.path", prefix + "heads/shared/hair/female/f_hair.skin"),
            ("main.path", prefix + "male_v7/helmet.skin"),
        ]
        self.assertEqual(skin_paths(entries, head=True),
                         {"data/objects/characters/human/heads/shared/hair/male/m_hair.skinm"})
        self.assertEqual(skin_paths(entries), {"data/objects/characters/human/male_v7/helmet.skinm"})

    def test_skin_directory_rejects_bad_offsets(self):
        header = struct.pack("<4sIII", b"#ivo", 0x900, 2, 16)
        for offset, end in [(32, 96), (48, 66), (48, 9999)]:
            data = header + struct.pack("<IIQIIQ", 0xB8757777, 0x900, offset, 1, 0, end)
            with self.assertRaises(ValueError):
                triangles(data + bytes(180), b"", {})

    def test_blending_inherits_joints_and_keeps_body_fixed(self):
        points = np.ones((3, 3))
        joints = [("body", -1, None), ("arm", 0, None), ("sleeve", 1, None)]
        move = np.zeros((3, 4))
        move[2, 3] = -1
        for width in (4, 8):
            stream = np.zeros((3, 3 * width), np.uint8)
            stream[:, 0] = [0, 1, 2]
            stream[:, 2 * width] = [255, 255, 100]
            stream[2, 2 * width + 1] = 155
            result = pose.skin_points(points, stream, joints, {"arm": move})
            np.testing.assert_allclose(result[:, 2], [1, 0, 155/255])
            np.testing.assert_allclose(result[:, :2], 1)
            stream[2, 0] = 3
            with self.assertRaises(ValueError):
                pose.skin_points(points, stream, joints, {"arm": move})

    def test_joints_meet_and_limb_lengths_are_preserved(self):
        bind = {}
        for side, sign in (("Left", -1), ("Right", 1)):
            for name, pos in (("Arm", [1, 0, 9]), ("ForeArm", [3, 0, 8]),
                              ("Hand", [4, 1, 7]), ("HandMiddle1", [5, 2, 6]),
                              ("HandIndex1", [5, 3, 6]), ("HandPinky1", [5, 1, 6])):
                bind[side + name] = np.array(pos, dtype=float) * [sign, 1, 1]
        joints = [(name, -1, pt) for name, pt in bind.items()]
        with patch.object(pose, "skeleton", return_value=joints):
            result = pose.relaxed_pose(b"")
        for key, transform in result.items():
            rotation = transform[:, :3] + np.eye(3)
            np.testing.assert_allclose(rotation.T @ rotation, np.eye(3), atol=1e-8)
            self.assertAlmostEqual(np.linalg.det(rotation), 1)
        for side in ("Left", "Right"):
            for part, child in (("Arm", "ForeArm"), ("ForeArm", "Hand")):
                joint = np.append(bind[side+child], 1)
                a, b = result[side+part] @ joint, result[side+child] @ joint
                np.testing.assert_allclose(a, b, atol=1e-8)
                self.assertLess(a[2], 0)
