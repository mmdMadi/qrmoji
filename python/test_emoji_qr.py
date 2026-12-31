import unittest
import xml.etree.ElementTree as ET

import emoji_qr as qr

CAPACITIES = [
    7, 14, 24, 34, 44, 58, 64, 84, 98, 119, 137, 155, 177, 194, 220, 250,
    280, 310, 338, 382, 403, 439, 461, 511, 535, 593, 625, 658, 698, 742,
    790, 842, 898, 958, 983, 1051, 1093, 1139, 1219, 1273,
]
NS = "{http://www.w3.org/2000/svg}"


class EncoderTests(unittest.TestCase):
    def test_field_and_parity(self):
        self.assertEqual(qr.gf_mul(128, 2), 0x1D)
        self.assertEqual(qr.gf_mul(0x53, 0xCA), 0x8F)
        data = [32, 91, 11, 120, 209, 114, 220, 77, 67, 64, 236, 17, 236, 17, 236, 17]
        self.assertEqual(list(qr.parity(data, 10)), [196, 35, 39, 119, 235, 215, 231, 226, 93, 23])

    def test_byte_mode(self):
        self.assertEqual(qr.encode("A"), (1, bytes.fromhex("401410ec11ec11ec11")))
        self.assertEqual(qr.encode("سلام"), (2, bytes.fromhex("408d8b3d984d8a7d9850ec11ec11ec11")))
        self.assertEqual(qr.encode("a" * 119)[1][:3], bytes.fromhex("400776"))

    def test_versions_and_functions(self):
        for version, limit in enumerate(CAPACITIES, 1):
            with self.subTest(version=version):
                code = qr.generate("x" * limit)
                self.assertEqual(code.version, version)
                n = 17 + 4 * version
                self.assertEqual(len(code.matrix), n)
                self.assertTrue(all(len(row) == n for row in code.matrix))
                for x, y in ((0, 0), (n-7, 0), (0, n-7)):
                    for j in range(7):
                        for i in range(7):
                            self.assertTrue(code.function[y+j][x+i])
                            self.assertEqual(code.matrix[y+j][x+i], max(abs(i-3), abs(j-3)) != 2)
                self.assertEqual(code.matrix[7][:8], [0]*8)
                self.assertEqual(code.matrix[n-8][8], 1)
                if version < 40:
                    self.assertEqual(qr.encode("x" * (limit+1))[0], version + 1)
        with self.assertRaisesRegex(ValueError, "1273"):
            qr.encode("🚀" * 319)

    def test_label_windows(self):
        # Map every interleaved codeword back to its block. Treat every
        # codeword touched by the label as a full error, even for a white bit.
        for v, (size, blocks, degree, _) in enumerate(qr.SPECS, 1):
            grid = qr.patterns(v)
            n = len(grid)
            short, extra = divmod(size, blocks)
            owners = [b for k in range(short + 1) for b in range(blocks)
                      if k < short + (b >= blocks - extra)]
            owners += list(range(blocks)) * degree
            left, top, width, height = qr.WINDOWS[v - 1]
            self.assertTrue(all(grid[y][x] is None for x in range(left, left+width)
                                for y in range(top, top+height)), v)
            hits = [set() for _ in range(blocks)]
            bit = 0
            for stripe, right in enumerate(range(n-1, 0, -2)):
                if right <= 6:
                    right -= 1
                for j in range(n):
                    y = j if stripe % 2 else n-1-j
                    for x in (right, right-1):
                        if grid[y][x] is not None:
                            continue
                        word = bit // 8
                        if left <= x < left+width and top <= y < top+height and word < len(owners):
                            hits[owners[word]].add(word)
                        bit += 1
            self.assertEqual(bit // 8, len(owners))
            self.assertLessEqual(max(map(len, hits)), degree//2 - 2, v)

    def test_bch_and_masks(self):
        self.assertEqual(qr.bch(16, 0x537) ^ 0x5412, 0x1689)
        self.assertEqual(qr.bch(7, 0x1F25), 0x7C94)
        code = qr.generate("hello")
        scores = []
        for m in range(8):
            matrix = [row[:] for row in code.matrix]
            for y, row in enumerate(matrix):
                for x in range(len(row)):
                    if not code.function[y][x]:
                        row[x] ^= qr.mask_at(code.mask, x, y) ^ qr.mask_at(m, x, y)
            qr.format_info(matrix, m)
            scores.append(qr.penalty(matrix))
        self.assertEqual(code.mask, scores.index(min(scores)))


class RendererTests(unittest.TestCase):
    def test_seed(self):
        code = qr.generate("سلام")
        self.assertEqual(qr.render_svg(code), qr.render_svg(code, seed=42))
        self.assertNotEqual(qr.render_svg(code), qr.render_svg(code, seed=43))

    def test_text_margin(self):
        rows = qr.render_text(qr.generate("abc")).splitlines()
        self.assertEqual(len(rows), 29)
        self.assertEqual(rows[:4] + rows[-4:], ["⬜"*29]*8)
        for row in rows:
            self.assertEqual(row[:4] + row[-4:], "⬜"*8)

    def test_svg_structure(self):
        code = qr.generate("x"*99)
        special = "<&>\"'"
        root = ET.fromstring(qr.render_svg(code, custom_emojis=special))
        self.assertEqual(root.tag, NS + "svg")
        self.assertEqual(root.get("viewBox"), "0 0 65 65")
        group = root.find(NS + "g")
        expected = {(x+4, y+4) for y, row in enumerate(code.matrix)
                    for x, bit in enumerate(row) if bit}
        decorated = {(x, y) for x, y in expected if not code.function[y-4][x-4]}

        def coords(node):
            return int(node.get("x")), int(node.get("y"))

        tiles = group.findall(NS + "rect")
        self.assertEqual(set(map(coords, tiles)), expected)
        self.assertEqual({coords(t) for t in tiles if "rx" in t.attrib}, decorated)
        icons = group.findall(NS + "svg")
        self.assertEqual(set(map(coords, icons)), decorated)
        self.assertTrue(all(icon.find(NS + "text").text == special for icon in icons))

    def test_invalid_style(self):
        code = qr.generate("")
        for options in [dict(radius=0.51), dict(bg='"><'), dict(emoji_scale=-1),
                        dict(custom_emojis="\x00"), dict(custom_emojis=",,")]:
            with self.assertRaises(ValueError):
                qr.render_svg(code, **options)


if __name__ == "__main__":
    unittest.main()
