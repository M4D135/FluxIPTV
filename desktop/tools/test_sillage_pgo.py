from pathlib import Path
import runpy
import unittest

flags = runpy.run_path(str(Path(__file__).with_name("sillage-pgo.py")))["flags"]
WIN = "x86_64-pc-windows-gnu"
LINUX = "x86_64-unknown-linux-gnu"


def args(name, target):
    return ["--crate-name", name, "--target", target, "--crate-type", "lib", "-C", "metadata=0123"]


class Profile(unittest.TestCase):
    def test_selects_target_codecs(self):
        for target, name in [(WIN, "rust_h264"), (WIN, "rust_h265"), (LINUX, "rust_h265")]:
            original = args(name, target)
            result = flags(original, target, "p.profdata")
            self.assertIn("metadata=sillage-profil-" + name + "-lib", result)
            self.assertIn("-Cprofile-use=p.profdata", result)
            self.assertIn("metadata=0123", original)

    def test_generic_linux_preserves_the_cpu_target_and_rejects_host_tools(self):
        opts = flags(args("rust_h265", LINUX), LINUX, "training.profdata")
        self.assertIn("-Cprofile-use=training.profdata", opts)
        self.assertIn("-Cllvm-args=-pgo-warn-missing-function", opts)
        self.assertFalse(any("target-cpu" in opt for opt in opts))
        for kind in ["bin", "proc-macro"]:
            other = args("rust_h265", LINUX)
            other[other.index("lib")] = kind
            self.assertEqual(flags(other, LINUX, "training.profdata"), other)

    def test_passthrough(self):
        for argv in [[], ["-vV"], args("sillage", LINUX), args("rust_h264", LINUX),
                     args("rust_h265", WIN)]:
            self.assertEqual(flags(argv, LINUX, "p.profdata"), argv)

    def test_refuses_ambiguous_metadata(self):
        for suffix in [[], ["-C", "metadata=a", "-C", "metadata=b"]]:
            with self.assertRaises(SystemExit):
                flags(args("rust_h264", WIN)[:-2] + suffix, WIN, "p.profdata")


if __name__ == "__main__":
    unittest.main()
