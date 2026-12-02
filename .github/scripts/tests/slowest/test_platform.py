"""`slowest_tests.gpu_rule` reads the one GPU group's cap and filter, as nextest
picks the group: the first override putting tests in a `gpu*` group (#2363)."""

from __future__ import annotations

import unittest

import slowest_tests

FILTER = "(kind(test) & test(/^gpu::/)) | test(/(^|::)gpu_[^:]*$/)"
ONE = """[test-groups]
gpu = {{ max-threads = 2 }}
[[profile.default.overrides]]
{key}filter = '{filter}'
test-group = "gpu"
"""


def config(key: str = "", filter: str = FILTER) -> str:
    return ONE.format(key=key, filter=filter)


try:
    import tomllib  # 3.11+, which `gpu_rule` needs
except ModuleNotFoundError:
    tomllib = None


@unittest.skipUnless(tomllib, "tomllib needs Python 3.11+")
class OneGroup(unittest.TestCase):
    def test_reads_the_groups_cap_and_tests(self):
        is_gpu, cap = slowest_tests.gpu_rule(config())
        self.assertEqual(cap, 2)
        self.assertTrue(is_gpu(slowest_tests.Case("rusty::main", "gpu::frame::draws", 1)))

    def test_two_filters_are_named_not_split_two_ways(self):
        two = config() + config(filter="test(/(^|::)gpu_[^:]*$/)").split("\n", 2)[2]
        with self.assertRaisesRegex(ValueError, "2 filters"):
            slowest_tests.gpu_rule(two)

    def test_a_platform_keyed_override_is_refused(self):
        for key in ("platform = 'cfg(target_os = \"linux\")'\n", "platform = { host = 'x' }\n"):
            with self.subTest(key=key), self.assertRaisesRegex(ValueError, "no platform key"):
                slowest_tests.gpu_rule(config(key))

    def test_no_gpu_group_is_named(self):
        with self.assertRaisesRegex(ValueError, "no override"):
            slowest_tests.gpu_rule("[test-groups]\n")


if __name__ == "__main__":
    unittest.main()
