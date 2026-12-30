# Changelog

All notable changes to this project are documented here. The format is based on
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres
to [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [1.0.0] - 2026-12-29

First release.

### Added

- `all` and `Check`, which test a property with every case, among several threads.
- `Gen`, which gives the values of each case, and `Value`, for other types.
- `Report`, with what was tried and what the test left out.
- `Error`, also when not every case was tried, and `Counterexample`, with the smallest
  one.
- `replay`, to repeat a counterexample.
- `Check::sample`, for when there are too many cases.

[Unreleased]: https://github.com/fernandodilland/smallcheck/compare/v1.0.0...HEAD
[1.0.0]: https://github.com/fernandodilland/smallcheck/releases/tag/v1.0.0
