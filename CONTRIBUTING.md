# Contributing to Trellis

Thanks for helping out. A few ground rules keep reviews fast.

1. **Pick an issue** and comment that you're working on it. One contributor per issue.
2. **Keep PRs small and focused.** One issue, one PR.
3. **Add tests** for any contract change. A PR that changes behavior without tests will be sent back.
4. **Run the checks** before pushing:
   ```bash
   cargo fmt --all
   cargo clippy --all-targets -- -D warnings
   cargo test --all
   ```
5. **Explain your change** in the PR description: what it does and why.

## Security

These contracts are unaudited. If you find a vulnerability, open a private security advisory on GitHub instead of a public issue.
