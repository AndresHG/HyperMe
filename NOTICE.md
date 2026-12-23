# Notice

HyperMe is licensed under MIT OR Apache-2.0 ([LICENSE-MIT](LICENSE-MIT),
[LICENSE-APACHE](LICENSE-APACHE)).

## Code borrowed from other projects

Each entry names the source repository, the commit, the licence, and the files it went into.
Dependencies pulled in through Cargo are not listed here: their licences are checked by
`cargo deny` against `deny.toml`.

| Source | Commit | Licence | Used in |
| --- | --- | --- | --- |
| [simple-icons/simple-icons](https://github.com/simple-icons/simple-icons) (the GitHub and Linear icon paths) | f2d2ed1f1615f6a07958b923cad9454c6961e352 | CC0-1.0 | `app/web/src/home/Icon.svelte` |
| [shhgit](https://github.com/eth0izzle/shhgit), `config.yaml` | `bac0c7d` | MIT | `crates/hyperme-core/src/deep/policy.rs`: some of the file names in `SECRET_FILES` |

## Trademarks

GitHub and the Invertocat are trademarks of GitHub, Inc.; Linear and its logomark are
trademarks of Linear. HyperMe shows each mark, unaltered and in one colour, only on a to-do
mirrored from that service, to say where it came from; neither company endorses HyperMe. Their
guidelines: [GitHub](https://brand.github.com/foundations/logo), [Linear](https://linear.app/brand)
(#1167).

## Fonts

The wordmark in `docs/brand/hyperme-logo-*.png` and `docs/brand/social-preview.png` is set in
[Inter](https://github.com/rsms/inter) by Rasmus Andersson, under the SIL Open Font License 1.1.
Only rendered images are in the repository; the font itself is not.

Never copy code from GPL or AGPL projects (for example VoiceInk and FluidVoice). Reading them for
ideas is fine. See [CONTRIBUTING.md](CONTRIBUTING.md).
