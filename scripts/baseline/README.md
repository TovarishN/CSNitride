# The baseline program

`fixtures/baseline/trees.json` records the trees Nitride built for C# at commit
`8682abf`, the last one with the C# parser inside it. This program printed them.
It is not part of the workspace; build it only to record or check them again:

```sh
cargo build --release --manifest-path scripts/baseline/Cargo.toml
python3 scripts/compare_baseline.py check --csnitrogen ../CSNitrogen \
  --program scripts/baseline/target/release/csnitride-baseline
```
