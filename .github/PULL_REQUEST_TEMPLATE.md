<!-- PR title must follow Conventional Commits, e.g. `feat(charts): add SVG export`. -->

## Summary

<!-- What does this pull request change? -->

## Motivation

<!-- Why is the change needed? Link the issue, e.g. "Closes #123". -->

## Changes

<!-- Important implementation details, new dependencies, affected pages or commands. -->

## Validation

<!-- List the checks you ran and their results. Do not tick a box you did not run. -->

- [ ] `bun run lint`
- [ ] `bun run typecheck`
- [ ] `bun run test`
- [ ] `bun run build`
- [ ] `cargo fmt --check`, `cargo clippy -- -D warnings` and `cargo test` (if Rust changed)
- [ ] Checked at 375 px and at tablet width (if UI changed)
- [ ] Android build or emulator run: <!-- e.g. x86_64 debug APK on the emulator in Docker -->
- [ ] Windows or Linux build or run (if desktop behaviour or packaging changed)

## Risks and compatibility

<!-- Breaking changes, migrations, platform-specific behaviour, permissions or capabilities added. -->

## Checklist

- [ ] The title follows Conventional Commits; a breaking change uses `type!:` or a `BREAKING CHANGE:` footer.
- [ ] Release PR only (`chore(release): vX.Y.Z`): the bump comes from `bun run version:auto` and
      matches the commits since the last tag. Merging tags `vX.Y.Z` and starts the release; do
      not push the tag by hand.
- [ ] Tests were added or updated for changed behaviour.
- [ ] README, `CHANGELOG.md` (`[Unreleased]`) and affected `docs/` files are updated.
- [ ] The website guide (`website/src/content/docs/guide/`) matches any change users can see.
- [ ] Only Bun was used for JavaScript tooling; no other lockfiles were added.
- [ ] No secrets, keystores or credentials are included.
- [ ] Native features degrade gracefully in the browser preview.
