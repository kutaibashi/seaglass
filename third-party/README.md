# The work of others that is built in

| Folder | What it is | From |
|---|---|---|
| `tinyasr` | Writes down speech on this computer. Apache-2.0. | [dkaraush/tinyasr](https://github.com/dkaraush/tinyasr), commit `c2e03f2` |
| `miniaudio` | Listens to the microphone. MIT-0 or public domain. | [mackron/miniaudio](https://github.com/mackron/miniaudio) 0.11.26 |
| `voices` | What TinyASR has learned of English and Arabic. Not in git: `tools/get-voices.cmake` fetches it. | the same commit of TinyASR |

`tinyasr` has two changes: the correction of
[pull request 169](https://github.com/dkaraush/tinyasr/pull/169), without which a
word or two can come back empty, and its `Cargo.toml` says that the parts for its
C interface may be unused. Both can go when a later state brings them. Its
`rustfmt.toml` is ours and keeps our formatting away from its text.
