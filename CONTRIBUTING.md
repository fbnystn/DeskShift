# Contributing to DeskShift

Bug reports, ideas and pull requests are welcome, in English or German.

## Bugs and ideas
Open an [issue](https://github.com/fbnystn/DeskShift/issues/new/choose); the form asks for what is needed. Please report security problems [privately](SECURITY.md) instead.

Statistics, sounds and calendar integration are left out on purpose, see the [design](docs/design.md).

## Pull requests
1. For anything bigger, open an issue first, so we can agree on the approach.
2. Fork the repository and make the change on a branch. [Build it yourself](README.md#build-it-yourself) explains the setup.
3. Run `cargo test --manifest-path src-tauri/Cargo.toml`.
4. Open a pull request against `main`. The tests and builds for macOS, Windows and Linux have to pass; for a fork they start once the maintainer has approved them.

Good to know:

- New logic needs a test in the same file. Decisions that need no hardware belong in `src-tauri/src/logic.rs`, where they are easy to test.
- Texts in the app go into `src-tauri/src/i18n.rs`, in English and German.
- Changes to `README.md` also go into `README.de.md`. If you do not speak one of the languages, say so and we will add it.
- Say whether you tried the change with a real desk, and on which system. The app moves furniture: keep the path clear while testing.

Contributions are published under the [MIT license](LICENSE).

## Publish a new version
For the maintainer. Set `version` in `src-tauri/Cargo.toml` with a pull request. **Merging it publishes the version:** once the tests and builds on `main` have passed, `.github/workflows/ci.yml` creates the matching tag, such as `v2.1.0`, and starts the release. Version tags cannot be moved or deleted afterwards. If the tag exists but the release did not start, run the workflow “Release” by hand on GitHub and choose the tag. Pushing a tag yourself still works too.

The workflow `.github/workflows/release.yml` builds all three systems, signs and notarizes the macOS app and creates a release. It needs these repository secrets: `DEVELOPER_ID_P12` (certificate as Base64), `DEVELOPER_ID_P12_PASSWORD`, `NOTARY_KEY_P8` (App Store Connect API key), `NOTARY_KEY_ID`, `NOTARY_ISSUER_ID`.
