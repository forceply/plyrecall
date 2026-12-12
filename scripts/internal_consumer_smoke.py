"""Private Git dependency semantics using the checked-out repository, no external upload."""
import pathlib
import subprocess
import tempfile

root = pathlib.Path(__file__).resolve().parents[1]
revision = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip()
for git in (False, True):
    with tempfile.TemporaryDirectory(prefix="plyrecall-consumer-") as tmp:
        folder = pathlib.Path(tmp)
        (folder / "src").mkdir()
        dep = (f'git = "{root.as_uri()}", rev = "{revision}"' if git else
               f'path = "{(root / "crates/plyrecall").as_posix()}"')
        (folder / "Cargo.toml").write_text(
            '[package]\nname = "internal-consumer"\nversion = "0.0.0"\nedition = "2024"\npublish = false\n'
            '[features]\nadapter = ["plyrecall/chessdb"]\n[dependencies]\n'
            'plyrecall = { '+dep+' }\n', encoding="utf-8")
        (folder / "src/main.rs").write_text(
            'use plyrecall::{reference::GraphGreedy, research::Policy};\n'
            'fn main() { assert_eq!(GraphGreedy(false).identity().version, "1.1.0"); }\n',
            encoding="utf-8")
        subprocess.run(["cargo", "run", "--quiet"], cwd=folder, check=True)
        subprocess.run(["cargo", "check", "--features", "adapter"], cwd=folder, check=True)
print("Local path and immutable local-Git consumer smoke passed; remote authentication is separate.")
