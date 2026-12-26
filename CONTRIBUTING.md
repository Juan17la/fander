# Contributing to Fander

Thanks for helping. Bug reports, ideas, code, docs and cover drawings are all welcome.

- **Found a bug or have an idea?** [Open an issue](https://github.com/Juan17la/fander/issues/new/choose).
- **Found a security problem?** Don't open an issue; see [SECURITY.md](SECURITY.md).
- **Want to draw a cover for your fandom?** No code needed: see [covers/README.md](covers/README.md).
- **Planning a large change?** Open an issue first, so we can agree on it before you spend time on it.
  Issues labelled [good first issue](https://github.com/Juan17la/fander/labels/good%20first%20issue) are a good start.

Be kind and assume good intent. Harassment, insults and personal attacks are removed, and people who keep at it are blocked.

## Making a change

1. Fork the repository and clone your fork.
2. Create a branch from `develop`, not `main`:

   ```bash
   git switch develop
   git switch -c feature/<name>   # or fix/<name>
   ```

3. Build and run it: [docs/development.md](docs/development.md) has the packages and commands for each system.
4. Run the tests for what you changed:

   ```bash
   cargo test -p fander-core -p fander-desktop            # Rust
   cd apps/mobile && flutter analyze && flutter test      # Android app
   ```

5. Open a pull request **into `develop`**. GitHub suggests `main`, so change the base branch.

`main` holds released code only and changes only through a pull request from `develop`.

## What makes a pull request easy to merge

- One change per pull request, with a short explanation of why.
- A test for new logic or a fixed bug, and a screenshot for anything visible.
- Don't run `cargo fmt` over existing files: the code isn't rustfmt-formatted, and it would bury your change.
  Match the code around yours.
- Commit messages like the existing ones: `feat(mobile): ...`, `fix(core): ...`, `docs: ...`.
- Leave the version number and `CHANGELOG.md` alone; they are updated at release time.
- In tests and screenshots, use invented stories, not a real author's text.

By contributing, you agree that your work is released under the project's [MIT license](LICENSE).
