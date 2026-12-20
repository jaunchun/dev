# Bump types

dev uses semantic versioning, `MAJOR.MINOR.PATCH`.

| Type | Result from 1.2.3 | Meaning |
|---|---|---|
| `small` | 1.2.4 | A tiny change. Works even with no new commits. |
| `patch` | 1.2.4 | Bug fixes. |
| `minor` | 1.3.0 | New backwards-compatible features. |
| `major` | 2.0.0 | Breaking changes. |

Any pre-release or build suffix is dropped. The recommendation shown in the popup comes from commits since the last `v*` tag ([[Conventional Commits]]): a breaking change means major, any `feat` means minor, anything else means patch, no commits means no recommendation. The arithmetic is in [[bump]]; the popup is in [[dev ship]].

`small` and `patch` are arithmetically identical. They exist because the original spec had both, and `small` is the one that deliberately ignores history. Say if you want them merged ([[NEXT-PHASE]]).
